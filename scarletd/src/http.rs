//! A small HTTP/1.1 server for this TV only: loopback address, a limited number of connections, no TLS.
use serde_json::Value;
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    sync::atomic::{AtomicUsize, Ordering},
    time::Duration,
};

pub struct Request {
    pub method: String,
    pub path: String,
    pub body: Value,
}
impl Request {
    pub fn get(path: &str) -> Self {
        Self {
            method: "GET".into(),
            path: path.into(),
            body: Value::Null,
        }
    }
}
const MAX_BODY: usize = 1 << 20;

/// The next request on a connection and whether to keep it open. None at the end, or when it makes no sense.
fn read(stream: &mut BufReader<TcpStream>) -> Option<(Request, bool)> {
    let mut line = String::new();
    if stream.by_ref().take(8192).read_line(&mut line).ok()? == 0 {
        return None;
    }
    let mut parts = line.split_whitespace();
    let (method, path) = (parts.next()?.to_owned(), parts.next()?.to_owned());
    let (mut length, mut keep) = (0, parts.next() != Some("HTTP/1.0"));
    for _ in 0..64 {
        line.clear();
        stream.by_ref().take(8192).read_line(&mut line).ok()?;
        let Some((name, value)) = line.trim_end().split_once(':') else {
            break;
        };
        match name.to_ascii_lowercase().as_str() {
            "content-length" => length = value.trim().parse().ok()?,
            "connection" => keep = !value.trim().eq_ignore_ascii_case("close"),
            _ => {}
        }
    }
    if length > MAX_BODY {
        return None;
    }
    let mut body = vec![0; length];
    stream.read_exact(&mut body).ok()?;
    let body = serde_json::from_slice(&body).unwrap_or(Value::Null);
    Some((Request { method, path, body }, keep))
}
fn answer(stream: &mut TcpStream, status: u16, body: &Value) -> std::io::Result<()> {
    let body = body.to_string();
    let reason = match status {
        200 => "OK",
        404 => "Not Found",
        405 => "Method Not Allowed",
        _ => "Error",
    };
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json; charset=utf-8\r\nCache-Control: no-store\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    stream.write_all((head + &body).as_bytes())
}
/// Browsers and the launcher keep several connections open without using them, so each has its own small thread.
const MAX_OPEN: usize = 48;
static OPEN: AtomicUsize = AtomicUsize::new(0);
struct Slot;
impl Drop for Slot {
    fn drop(&mut self) {
        OPEN.fetch_sub(1, Ordering::Relaxed);
    }
}
fn converse(mut out: TcpStream, handle: fn(&Request) -> (u16, Value)) {
    let _ = out.set_nodelay(true);
    let _ = out.set_read_timeout(Some(Duration::from_secs(15)));
    let _ = out.set_write_timeout(Some(Duration::from_secs(15)));
    let Ok(copy) = out.try_clone() else { return };
    let mut input = BufReader::new(copy);
    while let Some((request, keep)) = read(&mut input) {
        let (status, body) = handle(&request);
        if answer(&mut out, status, &body).is_err() || !keep {
            break;
        }
    }
}
pub fn serve(port: u16, handle: fn(&Request) -> (u16, Value)) -> std::io::Result<()> {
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
            .stack_size(256 << 10)
            .spawn(move || {
                let _slot = slot;
                converse(stream, handle)
            });
    }
}
/// GET from a server on this TV (used to compare with aurorad).
pub fn get(port: u16, path: &str) -> std::io::Result<Value> {
    let mut stream = TcpStream::connect(("127.0.0.1", port))?;
    stream.set_read_timeout(Some(Duration::from_secs(30)))?;
    write!(
        stream,
        "GET {path} HTTP/1.0\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n"
    )?;
    let mut text = Vec::new();
    stream.read_to_end(&mut text)?;
    let start = text.iter().position(|b| *b == b'{').unwrap_or(text.len());
    let end = text
        .iter()
        .rposition(|b| *b == b'}')
        .map_or(start, |e| (e + 1).max(start));
    Ok(serde_json::from_slice(&text[start..end]).unwrap_or(Value::Null))
}
