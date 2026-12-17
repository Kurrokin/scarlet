//! Never perform I/O or decode images on the render thread.
use crate::{
    decode::{Pixels, MAX_SOURCE},
    pipeline::Pipeline,
};
use serde_json::Value;
use std::{
    ffi::{c_char, c_long, c_void, CString},
    sync::mpsc::{self, Receiver, Sender, SyncSender},
    thread,
};
extern "C" {
    fn curl_global_init(flags: c_long) -> i32;
    fn curl_easy_init() -> *mut c_void;
    fn curl_easy_cleanup(handle: *mut c_void);
    fn curl_easy_setopt(handle: *mut c_void, option: i32, ...) -> i32;
    fn curl_easy_perform(handle: *mut c_void) -> i32;
    fn curl_easy_getinfo(handle: *mut c_void, info: i32, ...) -> i32;
}
struct Client(*mut c_void);
impl Drop for Client {
    fn drop(&mut self) {
        unsafe { curl_easy_cleanup(self.0) }
    }
}
extern "C" fn append(p: *mut u8, n: usize, k: usize, ctx: *mut c_void) -> usize {
    let out = unsafe { &mut *(ctx as *mut Vec<u8>) };
    let count = n.saturating_mul(k);
    if count > MAX_SOURCE - out.len() {
        return 0;
    }
    out.extend_from_slice(unsafe { std::slice::from_raw_parts(p, count) });
    count
}
impl Client {
    fn new() -> Self {
        Self(unsafe { curl_easy_init() })
    }
    fn fetch(&mut self, path: &str, body: Option<&Value>) -> Result<Vec<u8>, String> {
        let local = path.starts_with('/') && !path.starts_with("//");
        if self.0.is_null() || (!local && (!path.starts_with("https://") || body.is_some())) {
            return Err("Invalid service address".into());
        }
        let url = CString::new(if local {
            format!("http://127.0.0.1:7777{path}")
        } else {
            path.to_owned()
        })
        .map_err(|_| "Invalid address")?;
        let payload = body.map(|b| b.to_string()).unwrap_or_default();
        let mut out: Vec<u8> = vec![];
        let h = self.0;
        unsafe {
            macro_rules! opt {
                ($i:expr,$v:expr) => {
                    if curl_easy_setopt(h, $i, $v) != 0 {
                        return Err(format!("Unsupported network option {}", $i));
                    }
                };
            }
            opt!(10002, url.as_ptr());
            opt!(10001, &mut out as *mut _ as *mut c_void);
            opt!(
                20011,
                append as extern "C" fn(*mut u8, usize, usize, *mut c_void) -> usize
            );
            opt!(99, 1 as c_long);
            opt!(156, 3500 as c_long);
            opt!(
                155,
                if path.starts_with("/catalog/") {
                    65000 as c_long
                } else {
                    12000 as c_long
                }
            );
            opt!(52, (!local) as c_long);
            opt!(68, 3 as c_long);
            opt!(182, 2 as c_long);
            if local {
                opt!(10004, b"\0".as_ptr() as *const c_char);
            }
            if body.is_some() {
                opt!(60, payload.len() as c_long);
                opt!(10015, payload.as_ptr());
            } else {
                opt!(80, 1 as c_long);
            }
            let code = curl_easy_perform(h);
            let mut http = 0 as c_long;
            curl_easy_getinfo(h, 0x200002, &mut http);
            if code != 0 || !(200..300).contains(&http) {
                return Err(format!("Service unavailable ({http}/{code})"));
            }
        }
        Ok(out)
    }
}
#[derive(Debug)]
pub struct Job {
    pub key: String,
    pub url: String,
    pub body: Option<Value>,
}
pub enum Reply {
    Data(String, Result<Value, String>),
    Image(String, Option<Pixels>),
}
pub struct Service {
    cmd: SyncSender<Job>,
    catalog: SyncSender<Job>,
    events: SyncSender<Job>,
    controls: SyncSender<Job>,
    launch: SyncSender<Job>,
    images: SyncSender<(String, u32, u32)>,
    pub rx: Receiver<Reply>,
}
fn requests(tx: Sender<Reply>, size: usize) -> SyncSender<Job> {
    let (sender, rx) = mpsc::sync_channel::<Job>(size);
    thread::spawn(move || {
        let mut c = Client::new();
        while let Ok(j) = rx.recv() {
            let res = c
                .fetch(&j.url, j.body.as_ref())
                .and_then(|b| {
                    serde_json::from_slice::<Value>(&b).map_err(|_| "Invalid reply".to_string())
                })
                .and_then(|v| {
                    if v["returnValue"] == false || v["ok"] == false || v["error"].is_string() {
                        Err(v["error"]
                            .as_str()
                            .or(v["errorText"].as_str())
                            .unwrap_or("Change rejected")
                            .chars()
                            .take(96)
                            .collect())
                    } else {
                        Ok(v)
                    }
                });
            if tx.send(Reply::Data(j.key, res)).is_err() {
                break;
            }
            crate::wake();
        }
    });
    sender
}
impl Service {
    pub fn start() -> Self {
        unsafe {
            curl_global_init(3);
        }
        let (tx, rx) = mpsc::channel();
        let cmd = requests(tx.clone(), 48);
        let catalog = requests(tx.clone(), 3);
        let events = requests(tx.clone(), 1);
        let controls = requests(tx.clone(), 8);
        let launch = requests(tx.clone(), 2);
        let (images, queue) = mpsc::sync_channel::<(String, u32, u32)>(10);
        thread::spawn(move || {
            let mut pipe = Pipeline::new();
            let mut c = Client::new();
            while let Ok((path, w, h)) = queue.recv() {
                let data = if path == "@youtube" {
                    Some(include_bytes!("../../app/youtube.webp").to_vec())
                } else {
                    c.fetch(&path, None).ok()
                };
                let pic = data.and_then(|b| pipe.load(&b, w, h));
                if tx.send(Reply::Image(path, pic)).is_err() {
                    break;
                }
                crate::wake();
            }
        });
        Self {
            cmd,
            events,
            controls,
            launch,
            catalog,
            images,
            rx,
        }
    }
    pub fn request(&self, key: &str, url: &str, body: Option<Value>) -> bool {
        let tx = if url == "/scarlet/keys" {
            &self.events
        } else if url == "/launch" {
            &self.launch
        } else if matches!(url, "/picture" | "/sleep" | "/volume") {
            &self.controls
        } else if url.starts_with("/catalog/") {
            &self.catalog
        } else {
            &self.cmd
        };
        tx.try_send(Job {
            key: key.into(),
            url: url.into(),
            body,
        })
        .is_ok()
    }
    pub fn image(&self, url: &str, w: u32, h: u32) -> bool {
        if !(url == "@youtube"
            || url.starts_with("https://")
            || url.starts_with("/icon?p=")
            || url.starts_with("/wallpaper.jpg?"))
        {
            return false;
        }
        self.images.try_send((url.to_owned(), w, h)).is_ok()
    }
}
