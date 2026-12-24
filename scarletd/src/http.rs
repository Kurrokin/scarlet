//! The HTTP/1.1 server for this TV only: loopback address, a limited number of connections, no TLS.
use serde_json::Value;
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    os::fd::AsRawFd,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
    time::Duration,
};

#[derive(Default)]
pub struct Request {
    pub method: String,
    /// Without the question mark and what follows.
    pub path: String,
    pub query: Vec<(String, String)>,
    pub headers: Vec<(String, String)>,
    /// None: there was no body, or it was no JSON.
    pub body: Option<Value>,
}
impl Request {
    #[cfg(test)]
    pub fn get(path: &str) -> Self {
        let mut r = Self { method: "GET".into(), ..Self::default() };
        r.address(path);
        r
    }
    fn address(&mut self, target: &str) {
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        self.path = decode(path, false);
        self.query = pairs(query);
    }
    pub fn param(&self, name: &str) -> &str {
        self.query.iter().find(|q| q.0 == name).map_or("", |q| &q.1)
    }
    pub fn header(&self, name: &str) -> &str {
        self.headers.iter().find(|h| h.0 == name).map_or("", |h| &h.1)
    }
    pub fn post(&self) -> bool {
        self.method == "POST"
    }
    /// The body, null when there is none.
    pub fn json(&self) -> &Value {
        self.body.as_ref().unwrap_or(&Value::Null)
    }
}
/// %20 and, in a query, + as a space.
pub fn decode(text: &str, plus: bool) -> String {
    let b = text.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        match b[i] {
            b'%' if i + 2 < b.len() + 0 && hex(b[i + 1]).is_some() && hex(b[i + 2]).is_some() => {
                out.push((hex(b[i + 1]).unwrap() * 16 + hex(b[i + 2]).unwrap()) as u8);
                i += 2
            }
            b'+' if plus => out.push(b' '),
            c => out.push(c),
        }
        i += 1
    }
    String::from_utf8_lossy(&out).into_owned()
}
pub fn pairs(query: &str) -> Vec<(String, String)> {
    query.split('&').filter(|p| !p.is_empty()).map(|p| {
        let (k, v) = p.split_once('=').unwrap_or((p, ""));
        (decode(k, true), decode(v, true))
    }).collect()
}
/// As encodeURIComponent writes it.
pub fn encode(text: &str) -> String {
    text.bytes().map(|b| match b {
        b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')' => (b as char).to_string(),
        b => format!("%{b:02X}"),
    }).collect()
}
pub enum Answer {
    Json(u16, Value),
    Bytes(u16, &'static str, Vec<u8>),
    /// A file, and whether it may be kept by who asked.
    File(PathBuf, bool),
    Empty(u16),
    /// The handler wrote to the connection itself and it ends here.
    Taken,
}
impl From<Value> for Answer {
    fn from(v: Value) -> Self {
        Self::Json(200, v)
    }
}
pub fn refuse(status: u16, why: &str) -> Answer {
    Answer::Json(status, serde_json::json!({ "error": why }))
}
const MAX_BODY: usize = 1_000_000;

/// The next request on a connection and whether to keep it open. None at the end, or when it makes no sense.
fn read(stream: &mut BufReader<TcpStream>) -> Option<(Request, bool)> {
    let mut line = String::new();
    if stream.by_ref().take(16384).read_line(&mut line).ok()? == 0 {
        return None;
    }
    let mut parts = line.split_whitespace();
    let mut r = Request { method: parts.next()?.to_owned(), ..Request::default() };
    r.address(parts.next()?);
    let (mut length, mut keep) = (0usize, parts.next()? != "HTTP/1.0");
    for _ in 0..64 {
        line.clear();
        stream.by_ref().take(16384).read_line(&mut line).ok()?;
        let Some((name, value)) = line.trim_end().split_once(':') else {
            break;
        };
        let (name, value) = (name.to_ascii_lowercase(), value.trim().to_owned());
        match name.as_str() {
            "content-length" => length = value.parse().ok()?,
            "connection" => keep = !value.eq_ignore_ascii_case("close"),
            // Nobody on this TV sends a body in pieces.
            "transfer-encoding" => return None,
            _ => {}
        }
        r.headers.push((name, value))
    }
    if length > MAX_BODY {
        return None;
    }
    // curl asks before it sends a long body, and waits a second for the answer.
    if length > 0 && r.header("expect").eq_ignore_ascii_case("100-continue") {
        stream.get_mut().write_all(b"HTTP/1.1 100 Continue\r\n\r\n").ok()?
    }
    let mut body = vec![0; length];
    stream.read_exact(&mut body).ok()?;
    r.body = if length == 0 { r.post().then(|| serde_json::json!({})) } else { serde_json::from_slice(&body).ok() };
    Some((r, keep))
}
pub fn mime(path: &std::path::Path) -> Option<&'static str> {
    Some(match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        _ => return None,
    })
}
fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        202 => "Accepted",
        204 => "No Content",
        206 => "Partial Content",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        416 => "Range Not Satisfiable",
        500 => "Internal Server Error",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        504 => "Gateway Timeout",
        _ => "Error",
    }
}
pub fn head(status: u16, headers: &[(&str, &str)]) -> String {
    let mut text = format!("HTTP/1.1 {status} {}\r\n", reason(status));
    for (k, v) in headers {
        text += &format!("{k}: {v}\r\n")
    }
    text + "\r\n"
}
fn answer(out: &mut TcpStream, answer: Answer) -> std::io::Result<()> {
    let begin = |status, kind: &str, length: u64, keep: bool| {
        head(status, &[("Content-Type", kind), ("Access-Control-Allow-Origin", "*"), ("Access-Control-Allow-Headers", "Content-Type"),
            ("Cache-Control", if keep { "max-age=86400" } else { "no-store" }), ("Content-Length", &length.to_string())])
    };
    let whole = |out: &mut TcpStream, status, kind: &str, body: &[u8]| {
        let mut all = begin(status, kind, body.len() as u64, kind.starts_with("image")).into_bytes();
        all.extend_from_slice(body);
        out.write_all(&all)
    };
    match answer {
        Answer::Json(status, v) => whole(out, status, "application/json", v.to_string().as_bytes()),
        Answer::Bytes(status, kind, body) => whole(out, status, kind, &body),
        Answer::Empty(status) => out.write_all(begin(status, "application/json", 0, false).as_bytes()),
        Answer::File(path, keep) => {
            let opened = std::fs::File::open(&path).and_then(|f| Ok((f.metadata()?, f)));
            let Ok((meta, file)) = opened.and_then(|(m, f)| if m.is_file() { Ok((m, f)) } else { Err(std::io::ErrorKind::NotFound.into()) }) else {
                return whole(out, 404, "application/json", b"{\"error\":\"not found\"}");
            };
            let kind = mime(&path).unwrap_or("application/octet-stream");
            out.write_all(begin(200, kind, meta.len(), keep && kind.starts_with("image")).as_bytes())?;
            // The length was promised: a file that became shorter ends the connection.
            if std::io::copy(&mut file.take(meta.len()), out)? < meta.len() { Err(std::io::ErrorKind::UnexpectedEof.into()) } else { Ok(()) }
        }
        Answer::Taken => Err(std::io::ErrorKind::ConnectionAborted.into()),
    }
}
/// Whether who asked has hung up.
pub fn gone(stream: &TcpStream) -> bool {
    let mut p = libc::pollfd { fd: stream.as_raw_fd(), events: libc::POLLRDHUP, revents: 0 };
    unsafe { libc::poll(&mut p, 1, 0) > 0 && p.revents != 0 }
}
/// Waits for a word from another thread, and ends early when who asked has hung up. None: nothing came.
pub struct Waiter {
    ring: std::os::unix::net::UnixStream,
    word: std::sync::Arc<std::sync::Mutex<Option<Value>>>,
}
#[derive(Clone)]
pub struct Bell {
    ring: std::sync::Arc<std::os::unix::net::UnixStream>,
    word: std::sync::Arc<std::sync::Mutex<Option<Value>>>,
}
impl Bell {
    pub fn pair() -> Option<(Self, Waiter)> {
        let (a, b) = std::os::unix::net::UnixStream::pair().ok()?;
        let word = std::sync::Arc::default();
        Some((Self { ring: a.into(), word: std::sync::Arc::clone(&word) }, Waiter { ring: b, word }))
    }
    /// False when somebody answered before.
    pub fn say(&self, v: Value) -> bool {
        let mut word = crate::base::lock(&self.word);
        if word.is_some() {
            return false;
        }
        *word = Some(v);
        let _ = (&*self.ring).write_all(b"!");
        true
    }
    pub fn same(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.word, &other.word)
    }
}
impl Waiter {
    /// The word, or None after the time or once the other side hung up (`true` then).
    pub fn wait(&self, stream: &TcpStream, ms: i32) -> (Option<Value>, bool) {
        let mut p = [
            libc::pollfd { fd: self.ring.as_raw_fd(), events: libc::POLLIN, revents: 0 },
            libc::pollfd { fd: stream.as_raw_fd(), events: libc::POLLRDHUP, revents: 0 },
        ];
        let end = crate::base::now() + f64::from(ms);
        loop {
            let left = (end - crate::base::now()).ceil().max(0.) as i32;
            let n = unsafe { libc::poll(p.as_mut_ptr(), 2, left) };
            if n > 0 || left == 0 {
                break;
            }
        }
        // Nothing said later may be lost silently: from here on Bell::say answers false.
        let mut word = crate::base::lock(&self.word);
        let said = word.take();
        *word = Some(Value::Null);
        let left = said.is_none() && p[1].revents != 0;
        (said, left)
    }
}
/// Browsers and the launcher keep several connections open without using them, so each has its own small thread.
const MAX_OPEN: usize = 64;
static OPEN: AtomicUsize = AtomicUsize::new(0);
struct Slot;
impl Drop for Slot {
    fn drop(&mut self) {
        OPEN.fetch_sub(1, Ordering::Relaxed);
    }
}
pub type Handler = fn(&Request, &mut TcpStream) -> Answer;
fn converse(mut out: TcpStream, handle: Handler) {
    let _ = out.set_nodelay(true);
    let _ = out.set_read_timeout(Some(Duration::from_secs(15)));
    let _ = out.set_write_timeout(Some(Duration::from_secs(15)));
    let Ok(copy) = out.try_clone() else { return };
    let mut input = BufReader::new(copy);
    while let Some((request, keep)) = read(&mut input) {
        let reply = handle(&request, &mut out);
        if answer(&mut out, reply).is_err() || !keep {
            break;
        }
    }
}
pub fn serve(port: u16, handle: Handler) -> std::io::Result<()> {
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    loop {
        let Ok((stream, _)) = listener.accept() else {
            // Out of file descriptors, for example: do not spin.
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };
        let busy = OPEN.fetch_add(1, Ordering::Relaxed) >= MAX_OPEN;
        let slot = Slot;
        if busy {
            continue;
        }
        let _ = std::thread::Builder::new()
            .stack_size(512 << 10)
            .spawn(move || {
                let _slot = slot;
                converse(stream, handle)
            });
    }
}
