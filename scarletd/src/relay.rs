//! The stream relay (tv/stream-relay.js). Some video servers answer an open range with only a part of the file; the TV takes the end of that
//! part for the end of the film. The relay asks again, piece after piece, and gives the player one whole answer. Only https, only public
//! computers, and only with the token of this start.
use crate::{base::{lock, now, random, same_secret, sleep}, http::{self, Answer, Request}, log, net::{self, Ask, Reply, Url}};
use std::{io::{Read, Write}, net::TcpStream, sync::{Mutex, OnceLock}};

fn token() -> &'static str {
    static TOKEN: OnceLock<String> = OnceLock::new();
    TOKEN.get_or_init(|| random(18))
}
/// The address the players put before a stream's own.
pub fn base() -> String {
    format!("http://127.0.0.1:7777/relay/{}/", token())
}
const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
fn encode(b: &[u8]) -> String {
    let mut out = String::new();
    for c in b.chunks(3) {
        let n = u32::from(c[0]) << 16 | u32::from(*c.get(1).unwrap_or(&0)) << 8 | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..=c.len() {
            out.push(LETTERS[(n >> (18 - 6 * i) & 63) as usize] as char)
        }
    }
    out
}
fn decode(t: &str) -> Option<String> {
    let (mut out, mut n, mut bits) = (vec![], 0u32, 0);
    for b in t.trim_end_matches('=').bytes() {
        let b = match b { b'+' => b'-', b'/' => b'_', b => b };
        n = n << 6 | LETTERS.iter().position(|l| *l == b)? as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((n >> bits) as u8);
            n &= (1 << bits) - 1
        }
    }
    String::from_utf8(out).ok()
}
/// The address of a stream through the relay. It ends in .mp4: the TV did not even open one without.
pub fn address(url: &str) -> String {
    format!("{}{}/video.mp4", base(), encode(url.as_bytes()))
}
fn target(raw: &str) -> Option<Url> {
    let u = Url::parse(raw)?;
    let name = u.host.rsplit_once('.').is_some_and(|(a, tld)| !a.is_empty() && tld.len() >= 2 && tld.bytes().all(|b| b.is_ascii_alphabetic()));
    let plain = u.host.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'));
    (u.https && !u.login && u.port == 443 && name && plain && raw.len() <= 4096).then_some(u)
}
#[derive(Debug, PartialEq)]
struct Range {
    start: u64,
    end: Option<u64>,
    /// No range was asked for: the whole file.
    whole: bool,
}
fn range(header: &str) -> Option<Range> {
    let h = header.trim();
    if h.is_empty() {
        return Some(Range { start: 0, end: None, whole: true });
    }
    let (a, b) = h.strip_prefix("bytes=")?.split_once('-')?;
    let number = |t: &str| (t.len() <= 15 && t.bytes().all(|b| b.is_ascii_digit())).then(|| t.parse().ok()).flatten();
    let (start, end) = (number(a)?, if b.is_empty() { None } else { Some(number(b)?) });
    end.is_none_or(|e| e >= start).then_some(Range { start, end, whole: false })
}
/// "bytes 5-9/100"
fn part(header: &str) -> Option<(u64, u64, u64)> {
    let (range, total) = header.strip_prefix("bytes ")?.split_once('/')?;
    let (a, b) = range.split_once('-')?;
    Some((a.parse().ok()?, b.parse().ok()?, total.parse().ok()?))
}
fn ask(u: &Url, from: u64, to: Option<u64>, agent: &str) -> Result<Reply, String> {
    let agent = if agent.is_empty() { "Mozilla/5.0 (Web0S; Linux/SmartTV)" } else { agent };
    let mut r = net::open(Ask { ms: 15_000, public: true, headers: vec![("User-Agent", agent.into()), ("Accept", "*/*".into()), ("Referer", "https://watched.cx/".into()),
        ("Range", format!("bytes={from}-{}", to.map_or(String::new(), |t| t.to_string())))], ..Ask::get(u.clone()) })?;
    r.no_deadline();
    Ok(r)
}
/// What came of a piece, in bytes. None: the player hung up. A paused player may wait as long as it likes.
fn copy(from: &mut Reply, to: &mut TcpStream, most: u64) -> Option<u64> {
    let mut buf = vec![0; 64 << 10];
    let mut done = 0;
    while done < most {
        let want = buf.len().min((most - done).min(1 << 20) as usize);
        match from.read(&mut buf[..want]) {
            Ok(n) if n > 0 => {
                to.write_all(&buf[..n]).ok()?;
                done += n as u64
            }
            _ => break,
        }
    }
    Some(done)
}
fn fail(out: &mut TcpStream, status: u16, why: &str) {
    let _ = out.write_all((http::head(status, &[("Content-Type", "text/plain"), ("Content-Length", &why.len().to_string()), ("Connection", "close")]) + why).as_bytes());
}
const VIDEO: [(&str, &str); 4] = [("Content-Type", "video/mp4"), ("Access-Control-Allow-Origin", "*"), ("Cache-Control", "no-store"), ("Connection", "close")];
/// Serves the request on its own connection, which ends with it.
pub fn handle(r: &Request, out: &mut TcpStream) -> Answer {
    if r.method == "OPTIONS" {
        // The question a page from the internet has to ask before it may use an address on this TV.
        let origin = Some(r.header("origin")).filter(|o| !o.is_empty()).unwrap_or("*");
        let _ = out.write_all(http::head(204, &[("Access-Control-Allow-Origin", origin), ("Access-Control-Allow-Private-Network", "true"), ("Access-Control-Allow-Headers", "range"),
            ("Access-Control-Allow-Methods", "GET"), ("Connection", "close")]).as_bytes());
        return Answer::Taken;
    }
    let mut parts = r.path.trim_start_matches("/relay/").split('/');
    let (given, raw, name, rest) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""), parts.next(), parts.next());
    if r.method != "GET" || !same_secret(given, token()) {
        fail(out, 403, "forbidden");
        return Answer::Taken;
    }
    let url = decode(raw).filter(|_| name == Some("video.mp4") && rest.is_none()).and_then(|u| target(&u));
    let (Some(url), Some(range)) = (url, range(r.header("range"))) else {
        fail(out, 400, "bad request");
        return Answer::Taken;
    };
    let _ = out.set_write_timeout(None);
    if let Err((status, why, begun)) = stream(url, &range, r.header("user-agent"), out) {
        if !why.is_empty() {
            log!("stream relay: {why}")
        }
        if !begun {
            fail(out, status, "relay failed")
        }
    }
    Answer::Taken
}
fn stream(mut url: Url, range: &Range, agent: &str, out: &mut TcpStream) -> Result<(), (u16, String, bool)> {
    let (mut at, mut last, mut total) = (range.start, range.end, None);
    let (mut misses, mut hops) = (0u64, 0);
    for _ in 0..20_000 {
        let begun = total.is_some();
        let mut piece = match ask(&url, at, last, agent) {
            Ok(p) => p,
            Err(e) => {
                misses += 1;
                if !begun || misses > 3 || http::gone(out) {
                    return Err((502, e, begun));
                }
                // The connection dropped in the middle: asked again from where it broke off.
                sleep(400 * misses);
                continue;
            }
        };
        let status = piece.status;
        if matches!(status, 301..=303 | 307 | 308) && hops < 3 {
            url = piece.url.join(piece.header("location")).and_then(|u| target(&u.text())).ok_or((502, "redirect refused".to_owned(), begun))?;
            hops += 1;
            continue;
        }
        if status >= 500 && begun && misses < 3 {
            misses += 1;
            sleep(400 * misses);
            continue;
        }
        let mut got = part(piece.header("content-range")).filter(|_| status == 206);
        if status == 200 && at == 0 {
            match piece.header("content-length").parse::<u64>() {
                Ok(n) if n > 0 => got = Some((0, n - 1, n)),
                // The whole file, its length unknown: passed on as it comes.
                _ if range.whole && !begun => {
                    out.write_all(http::head(200, &VIDEO).as_bytes()).map_err(|_| (0, String::new(), true))?;
                    copy(&mut piece, out, u64::MAX);
                    return Ok(());
                }
                _ => {}
            }
        }
        let (_, _, size) = got.filter(|g| g.0 == at && g.1 >= at && total.is_none_or(|t| t == g.2)).ok_or_else(|| (if status == 416 { 416 } else { 502 }, format!("upstream {status}"), begun))?;
        if total.is_none() {
            total = Some(size);
            let end = last.unwrap_or(u64::MAX).min(size - 1);
            last = Some(end);
            if at > end {
                return Err((416, String::new(), false));
            }
            let (length, content) = ((end - at + 1).to_string(), format!("bytes {at}-{end}/{size}"));
            let mut h = VIDEO.to_vec();
            h.push(("Accept-Ranges", "bytes"));
            h.push(("Content-Length", &length));
            if !range.whole {
                h.push(("Content-Range", &content))
            }
            out.write_all(http::head(if range.whole { 200 } else { 206 }, &h).as_bytes()).map_err(|_| (0, String::new(), true))?
        }
        let end = last.unwrap();
        let Some(n) = copy(&mut piece, out, end - at + 1) else { return Ok(()) };
        at += n;
        if at > end {
            return Ok(());
        }
        // The server broke off. Nobody asks on for a player that left meanwhile.
        if http::gone(out) {
            return Ok(());
        }
        misses = if n > 0 { 0 } else { misses + 1 };
        if misses > 3 {
            return Err((502, "upstream stalled".into(), true));
        }
    }
    Err((502, "too many pieces".into(), true))
}

/* ---- subtitles: a short-lived handle for each track of a recent answer, so their addresses stay in here ---- */
static TRACKS: Mutex<Vec<(String, String, f64)>> = Mutex::new(vec![]);
pub fn caption_address(url: &str) -> Option<String> {
    target(url)?;
    let id = random(18);
    let mut t = lock(&TRACKS);
    if t.len() >= 80 {
        t.remove(0);
    }
    t.push((id.clone(), url.into(), now() + 6. * 3_600_000.));
    Some(format!("/scarlet/caption/{id}"))
}
pub fn caption(id: &str) -> Answer {
    let plain = |status, body: Vec<u8>| Answer::Bytes(status, "text/plain; charset=utf-8", body);
    let Some(mut url) = lock(&TRACKS).iter().find(|t| t.0 == id && now() < t.2).and_then(|t| target(&t.1)) else { return plain(404, vec![]) };
    let end = now() + 10_000.;
    for _ in 0..4 {
        let left = (end - now()).max(1.) as u64;
        let r = match net::open(Ask { ms: left, public: true, headers: vec![("Accept", "text/vtt,text/plain,*/*".into())], ..Ask::get(url.clone()) }) {
            Ok(r) => r,
            Err(e) => return plain(if e.contains("timed out") { 504 } else { 502 }, vec![]),
        };
        if matches!(r.status, 301..=303 | 307 | 308) {
            match r.url.join(r.header("location")).and_then(|u| target(&u.text())) {
                Some(u) => url = u,
                None => return plain(502, vec![]),
            }
            continue;
        }
        if r.status != 200 {
            return plain(502, vec![]);
        }
        return match r.bytes(2 << 20) {
            Ok(b) => plain(200, b),
            Err(e) => plain(if e.contains("large") { 413 } else if e.contains("timed out") { 504 } else { 502 }, vec![]),
        };
    }
    plain(502, vec![])
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn addresses_and_ranges() {
        for t in ["https://a.example/x?y=1", "https://b.example/ü", "a", "ab", "abc"] {
            assert_eq!(decode(&encode(t.as_bytes())).as_deref(), Some(t));
        }
        assert!(address("https://a.example/x").ends_with("/video.mp4"));
        assert!(target("https://cdn.example.com/v.mp4").is_some());
        for t in ["http://a.example/", "https://10.0.0.1/", "https://a.example:8443/", "https://u@a.example/", "https://localhost/"] {
            assert!(target(t).is_none(), "{t}");
        }
        assert_eq!(range("bytes=5-"), Some(Range { start: 5, end: None, whole: false }));
        assert_eq!(range("bytes=5-9").unwrap().end, Some(9));
        assert!(range("bytes=9-5").is_none() && range("bytes=-5").is_none() && range("lines=1-2").is_none() && range("").unwrap().whole);
        assert_eq!(part("bytes 5-9/100"), Some((5, 9, 100)));
    }
}
