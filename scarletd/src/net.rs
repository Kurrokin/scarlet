//! Requests to other computers: HTTP/1.1 with TLS written in Rust, connections kept for a while.
use crate::base::unix_ms;
use rustls::{pki_types::ServerName, ClientConfig, ClientConnection, StreamOwned};
use serde_json::Value;
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    net::{IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpStream, ToSocketAddrs},
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, Instant},
};

#[derive(Clone, Debug, PartialEq)]
pub struct Url {
    pub https: bool,
    pub host: String,
    pub port: u16,
    /// With the query, beginning with a slash.
    pub path: String,
    /// A name or a password stood before the host.
    pub login: bool,
}
impl Url {
    pub fn parse(text: &str) -> Option<Self> {
        let (scheme, rest) = text.trim().split_once("://")?;
        let https = match scheme.to_ascii_lowercase().as_str() {
            "https" => true,
            "http" => false,
            _ => return None,
        };
        let at = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (place, path) = rest.split_at(at);
        let (login, place) = place.rsplit_once('@').map_or((false, place), |p| (true, p.1));
        let (host, port) = match place.rsplit_once(':') {
            Some((h, p)) if !p.contains(']') => (h, if p.is_empty() { None } else { Some(p.parse().ok()?) }),
            _ => (place, None),
        };
        let fine = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b'[' | b']' | b':');
        if host.is_empty() || !host.bytes().all(fine) {
            return None;
        }
        let path = path.split('#').next().unwrap_or("");
        // What a header line cannot carry is written as %XX, as a browser does.
        let mut clean = String::from(if path.starts_with('/') { "" } else { "/" });
        for b in path.bytes() {
            match b {
                0x21..=0x7e if !matches!(b, b'"' | b'<' | b'>') => clean.push(b as char),
                _ => clean += &format!("%{b:02X}"),
            }
        }
        Some(Self { https, host: host.to_ascii_lowercase(), port: port.unwrap_or(if https { 443 } else { 80 }), path: clean, login })
    }
    /// An address in an answer, seen from this one.
    pub fn join(&self, to: &str) -> Option<Self> {
        // "/in?to=https://…" is a path.
        if to.split_once("://").is_some_and(|s| !s.0.is_empty() && s.0.bytes().all(|b| b.is_ascii_alphanumeric())) {
            return Self::parse(to);
        }
        if let Some(rest) = to.strip_prefix("//") {
            return Self::parse(&format!("{}://{rest}", if self.https { "https" } else { "http" }));
        }
        let path = if to.starts_with('/') {
            to.to_owned()
        } else {
            let here = self.path.split('?').next().unwrap_or("/");
            format!("{}{to}", &here[..=here.rfind('/').unwrap_or(0)])
        };
        Self::parse(&format!("{}{path}", self.origin()))
    }
    pub fn origin(&self) -> String {
        let usual = self.port == if self.https { 443 } else { 80 };
        format!("{}://{}{}", if self.https { "https" } else { "http" }, self.host, if usual { String::new() } else { format!(":{}", self.port) })
    }
    pub fn text(&self) -> String {
        self.origin() + &self.path
    }
}
/// Addresses at home or without a meaning on the internet.
pub fn private(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, c, _] = ip.octets();
            matches!(a, 0 | 10 | 127) || a >= 224 || (a, b) == (169, 254) || (a == 172 && (16..=31).contains(&b)) || (a, b) == (192, 168)
                || (a == 100 && (64..=127).contains(&b)) || (a == 198 && matches!(b, 18 | 19)) || (a, b) == (192, 0) && matches!(c, 0 | 2)
                || (a, b, c) == (198, 51, 100) || (a, b, c) == (203, 0, 113)
        }
        // Only IPv4 is asked for where this matters.
        IpAddr::V6(_) => true,
    }
}
pub struct Ask<'a> {
    pub method: &'a str,
    pub url: Url,
    pub headers: Vec<(&'a str, String)>,
    pub body: Option<Vec<u8>>,
    /// For the whole request; with `open` until the answer begins.
    pub ms: u64,
    pub limit: usize,
    /// Never a computer at home.
    pub public: bool,
    /// Where to connect instead of asking for the name's address.
    pub at: Option<Ipv4Addr>,
    /// How often another address may be followed.
    pub hops: u8,
}
impl Ask<'_> {
    pub fn get(url: Url) -> Self {
        Self { method: "GET", url, headers: vec![], body: None, ms: 20_000, limit: 32 << 20, public: false, at: None, hops: 0 }
    }
}
enum Line {
    Plain(TcpStream),
    Tls(Box<StreamOwned<ClientConnection, TcpStream>>),
}
impl Line {
    fn socket(&self) -> &TcpStream {
        match self {
            Self::Plain(s) => s,
            Self::Tls(s) => &s.sock,
        }
    }
}
struct Timed {
    line: Line,
    until: Option<Instant>,
}
impl Timed {
    fn arm(&self) -> io::Result<()> {
        let left = match self.until {
            Some(t) => t.checked_duration_since(Instant::now()).filter(|d| !d.is_zero()).ok_or(io::ErrorKind::TimedOut)?,
            None => Duration::from_secs(20),
        };
        self.line.socket().set_read_timeout(Some(left))?;
        self.line.socket().set_write_timeout(Some(left))
    }
}
impl Read for Timed {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        self.arm()?;
        match &mut self.line {
            Line::Plain(s) => s.read(b),
            // Many servers leave without saying goodbye. The length tells whether something is missing.
            Line::Tls(s) => s.read(b).or_else(|e| if e.kind() == io::ErrorKind::UnexpectedEof { Ok(0) } else { Err(e) }),
        }
    }
}
impl Write for Timed {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.arm()?;
        match &mut self.line {
            Line::Plain(s) => s.write(b),
            Line::Tls(s) => s.write(b),
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        match &mut self.line {
            Line::Plain(s) => s.flush(),
            Line::Tls(s) => s.flush(),
        }
    }
}
type Wire = BufReader<Timed>;
fn tls() -> Arc<ClientConfig> {
    static CONFIG: OnceLock<Arc<ClientConfig>> = OnceLock::new();
    Arc::clone(CONFIG.get_or_init(|| {
        let roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
        let mut c = ClientConfig::builder_with_provider(Arc::new(rustls_graviola::default_provider()))
            .with_safe_default_protocol_versions().expect("TLS versions").with_root_certificates(roots).with_no_client_auth();
        c.alpn_protocols = vec![b"http/1.1".to_vec()];
        Arc::new(c)
    }))
}
type Key = (bool, String, u16, bool, Option<Ipv4Addr>);
/// With the time of day: `Instant` stands still while the TV sleeps, and a connection from before that is dead without a word.
static IDLE: Mutex<Vec<(Key, i64, Wire)>> = Mutex::new(vec![]);
fn key(a: &Ask) -> Key {
    (a.url.https, a.url.host.clone(), a.url.port, a.public, a.at)
}
/// A kept connection that is still open and has nothing unread.
fn kept(key: &Key) -> Option<Wire> {
    let mut idle = crate::base::lock(&IDLE);
    idle.retain(|i| (unix_ms() - i.1).abs() < 25_000);
    while let Some(at) = idle.iter().rposition(|i| i.0 == *key) {
        let wire = idle.remove(at).2;
        let s = wire.get_ref().line.socket();
        let quiet = s.set_nonblocking(true).is_ok() && matches!(s.peek(&mut [0]), Err(e) if e.kind() == io::ErrorKind::WouldBlock);
        if s.set_nonblocking(false).is_ok() && quiet {
            return Some(wire);
        }
    }
    None
}
fn connect(a: &Ask, until: Instant) -> Result<Wire, String> {
    let (host, port) = (a.url.host.as_str(), a.url.port);
    let mut to: Vec<SocketAddr> = match a.at {
        Some(ip) => vec![(ip, port).into()],
        None => (host.trim_matches(['[', ']']), port).to_socket_addrs().map_err(|e| format!("{host}: {e}"))?.collect(),
    };
    // The TV has no IPv6 way out at home; a name that has nothing else is still tried.
    to.sort_by_key(|a| !a.is_ipv4());
    if a.public {
        to.retain(|a| !private(a.ip()));
        if to.is_empty() {
            return Err("Private address refused".into());
        }
    }
    let mut why = "no address".to_owned();
    for addr in to.into_iter().take(4) {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err("Connection timed out".into());
        }
        match TcpStream::connect_timeout(&addr, left.min(Duration::from_secs(8))) {
            Err(e) => why = e.to_string(),
            Ok(s) => {
                let _ = s.set_nodelay(true);
                let line = if a.url.https {
                    let name = ServerName::try_from(host.to_owned()).map_err(|e| e.to_string())?;
                    Line::Tls(Box::new(StreamOwned::new(ClientConnection::new(tls(), name).map_err(|e| e.to_string())?, s)))
                } else {
                    Line::Plain(s)
                };
                return Ok(BufReader::with_capacity(16 << 10, Timed { line, until: Some(until) }));
            }
        }
    }
    Err(why)
}
enum Left {
    Bytes(u64),
    /// In this piece of a body sent in pieces.
    Chunk(u64),
    ToEnd,
    Nothing,
}
/// An answer whose body is still on its way.
pub struct Reply {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    /// Where it came from, after what was followed.
    pub url: Url,
    left: Left,
    wire: Option<Wire>,
    keep: Option<Key>,
}
impl Reply {
    pub fn header(&self, name: &str) -> &str {
        self.headers.iter().find(|h| h.0 == name).map_or("", |h| &h.1)
    }
    /// From here on each wait for more data has its own time.
    pub fn no_deadline(&mut self) {
        if let Some(w) = &mut self.wire {
            w.get_mut().until = None
        }
    }
    fn finished(&mut self) {
        self.left = Left::Nothing;
        // More than was announced: the rest would be read as the next answer.
        if let (Some(k), Some(w)) = (self.keep.take(), self.wire.take().filter(|w| w.buffer().is_empty())) {
            let mut idle = crate::base::lock(&IDLE);
            if idle.len() >= 12 {
                idle.remove(0);
            }
            idle.push((k, unix_ms(), w))
        }
    }
    fn chunk(&mut self) -> io::Result<u64> {
        let w = self.wire.as_mut().ok_or(io::ErrorKind::UnexpectedEof)?;
        let mut line = String::new();
        w.by_ref().take(256).read_line(&mut line)?;
        if line.trim().is_empty() {
            line.clear();
            w.by_ref().take(256).read_line(&mut line)?;
        }
        let n = u64::from_str_radix(line.trim().split(';').next().unwrap_or("").trim(), 16).map_err(|_| io::ErrorKind::InvalidData)?;
        if n == 0 {
            // What may follow the last piece, up to the empty line.
            while { line.clear(); w.by_ref().take(4096).read_line(&mut line)? > 0 && !line.trim().is_empty() } {}
        }
        Ok(n)
    }
    pub fn bytes(mut self, limit: usize) -> Result<Vec<u8>, String> {
        let mut out = vec![];
        self.by_ref().take(limit as u64 + 1).read_to_end(&mut out).map_err(|e| if matches!(e.kind(), io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock) { "Connection timed out".into() } else { e.to_string() })?;
        if out.len() > limit { Err("Answer too large".into()) } else { Ok(out) }
    }
}
impl Read for Reply {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        if b.is_empty() {
            return Ok(0);
        }
        if matches!(self.left, Left::Chunk(0)) {
            match self.chunk()? {
                0 => {
                    self.finished();
                    return Ok(0);
                }
                n => self.left = Left::Chunk(n),
            }
        }
        let most = match self.left {
            Left::Nothing => return Ok(0),
            Left::ToEnd => b.len() as u64,
            Left::Bytes(n) | Left::Chunk(n) => n.min(b.len() as u64),
        };
        let n = self.wire.as_mut().ok_or(io::ErrorKind::UnexpectedEof)?.read(&mut b[..most as usize])? as u64;
        match &mut self.left {
            Left::ToEnd if n == 0 => {
                self.keep = None;
                self.finished()
            }
            Left::ToEnd => {}
            _ if n == 0 => return Err(io::ErrorKind::UnexpectedEof.into()),
            Left::Bytes(left) => {
                *left -= n;
                if *left == 0 {
                    self.finished()
                }
            }
            Left::Chunk(left) => *left -= n,
            Left::Nothing => {}
        }
        Ok(n as usize)
    }
}
impl Drop for Reply {
    fn drop(&mut self) {
        // Half read: the rest of the answer must not become the beginning of the next.
        if let Some(w) = &self.wire {
            let _ = w.get_ref().line.socket().shutdown(Shutdown::Both);
        }
    }
}
fn talk(a: &Ask, mut wire: Wire, until: Instant) -> Result<Reply, String> {
    wire.get_mut().until = Some(until);
    let usual = a.url.port == if a.url.https { 443 } else { 80 };
    let mut text = format!("{} {} HTTP/1.1\r\nHost: {}{}\r\nAccept-Encoding: identity\r\n", a.method, a.url.path, a.url.host,
        if usual { String::new() } else { format!(":{}", a.url.port) });
    for (k, v) in &a.headers {
        // A line break in a value would become another header.
        text += &format!("{k}: {}\r\n", v.replace(['\r', '\n'], " "))
    }
    if a.body.is_some() || a.method != "GET" {
        text += &format!("Content-Length: {}\r\n", a.body.as_ref().map_or(0, Vec::len))
    }
    let mut all = (text + "\r\n").into_bytes();
    all.extend_from_slice(a.body.as_deref().unwrap_or_default());
    let slow = |e: io::Error| if matches!(e.kind(), io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock) { "Connection timed out".to_owned() } else { e.to_string() };
    wire.get_mut().write_all(&all).and_then(|()| wire.get_mut().flush()).map_err(slow)?;
    loop {
        let mut line = String::new();
        if wire.by_ref().take(16384).read_line(&mut line).map_err(slow)? == 0 {
            return Err("The connection was closed".into());
        }
        let mut parts = line.split_whitespace();
        let version = parts.next().unwrap_or("").to_owned();
        let status: u16 = parts.next().and_then(|s| s.parse().ok()).filter(|_| version.starts_with("HTTP/1.")).ok_or("No HTTP answer")?;
        let mut headers = vec![];
        loop {
            line.clear();
            if wire.by_ref().take(32768).read_line(&mut line).map_err(slow)? == 0 {
                return Err("The connection was closed".into());
            }
            if line.trim_end().is_empty() {
                break;
            }
            if headers.len() >= 200 {
                return Err("Too many headers".into());
            }
            if let Some((k, v)) = line.trim_end().split_once(':') {
                headers.push((k.to_ascii_lowercase(), v.trim().to_owned()))
            }
        }
        if (100..200).contains(&status) {
            continue;
        }
        let find = |name: &str| headers.iter().find(|h: &&(String, String)| h.0 == name).map(|h| h.1.as_str());
        let keep = version == "HTTP/1.1" && !find("connection").is_some_and(|c| c.eq_ignore_ascii_case("close"));
        let left = if a.method == "HEAD" || matches!(status, 204 | 304) {
            Left::Nothing
        } else if find("transfer-encoding").is_some_and(|t| t.to_ascii_lowercase().contains("chunked")) {
            Left::Chunk(0)
        } else if let Some(n) = find("content-length") {
            match n.parse().map_err(|_| "Bad length")? {
                0 => Left::Nothing,
                n => Left::Bytes(n),
            }
        } else {
            Left::ToEnd
        };
        let done = matches!(left, Left::Nothing);
        let mut r = Reply { status, headers, url: a.url.clone(), left, wire: Some(wire), keep: keep.then(|| key(a)) };
        if done {
            r.finished();
            r.wire = None
        }
        return Ok(r);
    }
}
/// Sends the request and reads the answer's beginning.
pub fn open(mut a: Ask) -> Result<Reply, String> {
    let until = Instant::now() + Duration::from_millis(a.ms);
    loop {
        // A kept connection can end at the same moment: then a question is asked once more. What changes something is never sent twice, so
        // it gets a new connection from the beginning.
        let old = if a.method == "GET" { kept(&key(&a)).map(|w| talk(&a, w, until)) } else { None };
        let r = match old {
            Some(Ok(r)) => r,
            Some(Err(e)) if Instant::now() >= until => return Err(e),
            _ => talk(&a, connect(&a, until)?, until)?,
        };
        if a.hops == 0 || !matches!(r.status, 301 | 302 | 303 | 307 | 308) || r.header("location").is_empty() {
            return Ok(r);
        }
        let next = a.url.join(r.header("location")).ok_or("Bad redirect")?;
        if a.url.https && !next.https {
            return Err("Redirect to an open connection refused".into());
        }
        if next.host != a.url.host {
            // What proves who we are is for the first server only.
            a.headers.retain(|h| !h.0.to_ascii_lowercase().contains("token") && !matches!(h.0.to_ascii_lowercase().as_str(), "authorization" | "cookie"))
        }
        a.url = next;
        a.hops -= 1
    }
}
pub struct Full {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}
impl Full {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
    pub fn json(&self) -> Option<Value> {
        serde_json::from_slice(&self.body).ok()
    }
}
pub fn fetch(a: Ask) -> Result<Full, String> {
    let limit = a.limit;
    let r = open(a)?;
    let (status, headers) = (r.status, r.headers.clone());
    Ok(Full { status, headers, body: r.bytes(limit)? })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn addresses() {
        let u = Url::parse("HTTPS://Example.com:8443/a b?q=\"x\"#part").unwrap();
        assert_eq!((u.https, u.host.as_str(), u.port, u.path.as_str()), (true, "example.com", 8443, "/a%20b?q=%22x%22"));
        assert_eq!(u.join("../c").unwrap().path, "/../c");
        assert_eq!(u.join("https://other.example/x").unwrap().host, "other.example");
        assert!(u.join("/in?to=https://other.example/x").unwrap().text().ends_with("/in?to=https://other.example/x"));
        assert_eq!(u.join("//cdn.example/x").unwrap().text(), "https://cdn.example/x");
        assert_eq!(Url::parse("http://h?x=1").unwrap().path, "/?x=1");
        assert!(Url::parse("https://a:b@c.example/").unwrap().login);
        assert!(Url::parse("file:///etc/passwd").is_none() && Url::parse("https://a\r\nb/").is_none() && Url::parse("https://").is_none());
        for ip in ["10.0.0.1", "192.168.1.1", "172.20.0.1", "127.0.0.1", "169.254.1.1", "100.64.0.1", "224.0.0.1", "0.0.0.0", "192.0.2.1"] {
            assert!(private(ip.parse().unwrap()), "{ip}")
        }
        assert!(!private("1.1.1.1".parse().unwrap()) && !private("172.32.0.1".parse().unwrap()) && private("::1".parse().unwrap()));
    }
    /// A server on this TV that answers each connection with the next text, and says how many connections there were.
    fn server(texts: Vec<&'static str>) -> (u16, std::sync::mpsc::Receiver<String>) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut texts = texts.into_iter();
            while let Ok((mut s, _)) = l.accept() {
                let mut asked = [0; 4096];
                while let Ok(n @ 1..) = s.read(&mut asked) {
                    let _ = tx.send(String::from_utf8_lossy(&asked[..n]).into_owned());
                    let Some(t) = texts.next() else { return };
                    let _ = s.write_all(t.as_bytes());
                    if t.contains("close") {
                        break;
                    }
                }
            }
        });
        (port, rx)
    }
    #[test]
    fn only_a_question_takes_a_kept_connection() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let (tx, came) = std::sync::mpsc::channel();
        std::thread::spawn(move || while let Ok((mut s, _)) = l.accept() {
            let _ = tx.send(());
            std::thread::spawn(move || {
                let mut b = [0; 4096];
                while let Ok(1..) = s.read(&mut b) {
                    let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok");
                }
            });
        });
        let mut connections = 0;
        for (method, all) in [("GET", 1), ("GET", 1), ("POST", 2)] {
            let url = Url::parse(&format!("http://127.0.0.1:{port}/")).unwrap();
            assert_eq!(fetch(Ask { method, ms: 2000, ..Ask::get(url) }).unwrap().text(), "ok");
            connections += came.try_iter().count();
            assert_eq!(connections, all, "{method}")
        }
    }
    #[test]
    fn too_much_is_not_the_next_answer() {
        let (port, _asked) = server(vec![
            "HTTP/1.1 200 OK\r\nstrange\r\nContent-Length: 2\r\n\r\nokHTTP/1.1 500 No\r\nContent-Length: 0\r\n\r\n",
            "HTTP/1.1 200 OK\r\nContent-Length: 3\r\nconnection: close\r\n\r\nyes",
        ]);
        let ask = || Ask { ms: 2000, ..Ask::get(Url::parse(&format!("http://127.0.0.1:{port}/")).unwrap()) };
        assert_eq!(fetch(ask()).unwrap().text(), "ok");
        assert_eq!(fetch(ask()).unwrap().text(), "yes");
    }
    #[test]
    fn bodies_and_kept_connections() {
        let (port, asked) = server(vec![
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n6;x=1\r\n world\r\n0\r\n\r\n",
            "HTTP/1.1 302 Found\r\nLocation: /next\r\nContent-Length: 0\r\n\r\n",
            "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nconnection: close\r\n\r\nok",
            "HTTP/1.1 200 OK\r\nContent-Length: 9\r\nconnection: close\r\n\r\nshort",
        ]);
        let ask = |path: &str| Ask { hops: 3, ms: 2000, ..Ask::get(Url::parse(&format!("http://127.0.0.1:{port}{path}")).unwrap()) };
        assert_eq!(fetch(ask("/a")).unwrap().text(), "hello world");
        let r = open(ask("/b")).unwrap();
        assert_eq!(r.url.path, "/next");
        assert_eq!(r.bytes(9).unwrap(), b"ok");
        assert!(fetch(ask("/c")).is_err());
        let lines: Vec<_> = asked.try_iter().map(|t| t.lines().next().unwrap().to_owned()).collect();
        assert_eq!(lines, ["GET /a HTTP/1.1", "GET /b HTTP/1.1", "GET /next HTTP/1.1", "GET /c HTTP/1.1"]);
        assert!(open(Ask { public: true, ..ask("/d") }).is_err_and(|e| e.contains("Private")));
    }
}
