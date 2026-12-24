//! A small client for WebAppMgr's own debug port, for the two web pages that need a hand: YouTube's menus and the hosted players.
use crate::{base::{lock, spawn}, net};
use serde_json::{json, Value};
use std::{collections::HashMap, io::{Read, Write}, net::{Shutdown, TcpStream}, sync::{mpsc, Arc, Mutex}, time::Duration};

const PORT: u16 = 9998;
/// The open pages.
pub fn pages() -> Vec<Value> {
    let url = net::Url::parse(&format!("http://127.0.0.1:{PORT}/json/list")).unwrap();
    let all = net::fetch(net::Ask { ms: 2000, limit: 2_000_000, ..net::Ask::get(url) }).ok().and_then(|r| r.json()).unwrap_or_default();
    all.as_array().cloned().unwrap_or_default().into_iter().filter(|p| p["type"] == "page" && p["webSocketDebuggerUrl"].is_string()).collect()
}
type Waiting = Arc<Mutex<Option<HashMap<u64, mpsc::Sender<Result<Value, String>>>>>>;
/// One page. The connection ends with it.
pub struct Page {
    socket: TcpStream,
    write: Mutex<u64>,
    waiting: Waiting,
}
impl Drop for Page {
    fn drop(&mut self) {
        let _ = self.socket.shutdown(Shutdown::Both);
    }
}
fn frame(kind: u8, body: &[u8]) -> Vec<u8> {
    let mut f = vec![0x80 | kind];
    match body.len() {
        n if n < 126 => f.push(0x80 | n as u8),
        n if n < 65536 => {
            f.push(0xfe);
            f.extend_from_slice(&(n as u16).to_be_bytes())
        }
        n => {
            f.push(0xff);
            f.extend_from_slice(&(n as u64).to_be_bytes())
        }
    }
    // The mask only matters for proxies: this connection never leaves the TV.
    f.extend_from_slice(&[0; 4]);
    f.extend_from_slice(body);
    f
}
/// The next frame: whether it is the last of its message, its kind, and what it holds.
fn read_frame(s: &mut impl Read) -> Option<(bool, u8, Vec<u8>)> {
    let mut h = [0; 2];
    s.read_exact(&mut h).ok()?;
    let n = match h[1] & 127 {
        126 => {
            let mut b = [0; 2];
            s.read_exact(&mut b).ok()?;
            u64::from(u16::from_be_bytes(b))
        }
        127 => {
            let mut b = [0; 8];
            s.read_exact(&mut b).ok()?;
            u64::from_be_bytes(b)
        }
        n => u64::from(n),
    };
    if n > 16_000_000 {
        return None;
    }
    let mut body = vec![0; n as usize];
    s.read_exact(&mut body).ok()?;
    Some((h[0] & 0x80 != 0, h[0] & 15, body))
}
impl Page {
    pub fn open(url: &str, event: impl Fn(Value) + Send + 'static, end: impl FnOnce() + Send + 'static) -> Result<Arc<Self>, String> {
        let path = net::Url::parse(&url.replacen("ws://", "http://", 1)).ok_or("bad address")?.path;
        let fail = |e: std::io::Error| e.to_string();
        let mut s = TcpStream::connect_timeout(&([127, 0, 0, 1], PORT).into(), Duration::from_secs(5)).map_err(fail)?;
        let _ = s.set_nodelay(true);
        let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
        let _ = s.set_write_timeout(Some(Duration::from_secs(5)));
        write!(s, "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{PORT}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: c2NhcmxldGQgLSBzY2FybA==\r\nSec-WebSocket-Version: 13\r\n\r\n").map_err(fail)?;
        let mut head = vec![];
        let mut b = [0];
        while !head.ends_with(b"\r\n\r\n") {
            s.read_exact(&mut b).map_err(fail)?;
            head.push(b[0]);
            if head.len() > 8192 {
                return Err("no answer".into());
            }
        }
        if !head.starts_with(b"HTTP/1.1 101") {
            return Err("Upgrade refused".into());
        }
        let _ = s.set_read_timeout(None);
        let mut from = std::io::BufReader::new(s.try_clone().map_err(fail)?);
        let mut back = s.try_clone().map_err(fail)?;
        let page = Arc::new(Self { socket: s, write: Mutex::new(0), waiting: Arc::new(Mutex::new(Some(HashMap::new()))) });
        let waiting = Arc::clone(&page.waiting);
        spawn(move || {
            let mut text = vec![];
            while let Some((last, kind, body)) = read_frame(&mut from) {
                match kind {
                    8 => break,
                    9 => {
                        if back.write_all(&frame(10, &body)).is_err() {
                            break;
                        }
                        continue;
                    }
                    0 | 1 => text.extend_from_slice(&body),
                    _ => continue,
                }
                if !last {
                    continue;
                }
                let v: Value = serde_json::from_slice(&std::mem::take(&mut text)).unwrap_or_default();
                if let Some(id) = v["id"].as_u64() {
                    if let Some(w) = lock(&waiting).as_mut().and_then(|w| w.remove(&id)) {
                        let _ = w.send(v["error"]["message"].as_str().map_or_else(|| Ok(v["result"].clone()), |e| Err(e.into())));
                    }
                } else if v["method"].is_string() {
                    event(v)
                }
            }
            // Who still waits hears that it is over.
            *lock(&waiting) = None;
            end()
        });
        Ok(page)
    }
    /// Whether it still listens. Asked under the lock that `end` takes, nothing is missed.
    pub fn alive(&self) -> bool {
        lock(&self.waiting).is_some()
    }
    pub fn send(&self, method: &str, params: Value, ms: u64) -> Result<Value, String> {
        let (tx, rx) = mpsc::channel();
        let id = {
            let mut n = lock(&self.write);
            *n += 1;
            lock(&self.waiting).as_mut().ok_or("DevTools closed")?.insert(*n, tx);
            (&self.socket).write_all(&frame(1, json!({"id":*n,"method":method,"params":params}).to_string().as_bytes())).map_err(|e| e.to_string())?;
            *n
        };
        rx.recv_timeout(Duration::from_millis(ms)).unwrap_or_else(|e| {
            if let Some(w) = lock(&self.waiting).as_mut() {
                w.remove(&id);
            }
            Err(if e == mpsc::RecvTimeoutError::Timeout { format!("{method} timed out") } else { "DevTools closed".into() })
        })
    }
    /// The value of an expression in the page.
    pub fn run(&self, expression: &str, ms: u64) -> Result<Value, String> {
        let mut r = self.send("Runtime.evaluate", json!({"expression":expression,"returnByValue":true}), ms)?;
        if r["exceptionDetails"].is_object() { Err("page script refused".into()) } else { Ok(r["result"]["value"].take()) }
    }
}
#[cfg(test)]
#[test]
fn frames() {
    for n in [3usize, 200, 70_000] {
        let body = vec![b'x'; n];
        let mut f = frame(1, &body);
        // A server sends without a mask.
        let mask = if n < 126 { 2 } else if n < 65536 { 4 } else { 10 };
        f.drain(mask..mask + 4);
        f[1] &= 127;
        assert_eq!(read_frame(&mut &f[..]), Some((true, 1, body)));
    }
    assert_eq!(read_frame(&mut &[0x81u8, 5, b'a'][..]), None);
}
