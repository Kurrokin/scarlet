//! Never perform I/O or decode images on the render thread.
use crate::{
    decode::{Pixels, MAX_SOURCE},
    pipeline::Pipeline,
};
use serde_json::Value;
use std::{
    cell::RefCell,
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};
extern "C" fn cancelled(ctx: *const AtomicBool, _: f64, _: f64, _: f64, _: f64) -> i32 {
    i32::from(unsafe { &*ctx }.load(Ordering::Acquire))
}
use std::{
    ffi::{c_long, c_void, CString},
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
pub struct Client(*mut c_void);
impl Drop for Client {
    fn drop(&mut self) {
        unsafe { curl_easy_cleanup(self.0) }
    }
}
struct Download {
    bytes: Vec<u8>,
    limit: usize,
}
extern "C" fn append(p: *mut u8, n: usize, k: usize, ctx: *mut c_void) -> usize {
    let out = unsafe { &mut *ctx.cast::<Download>() };
    let count = n.saturating_mul(k);
    if count > out.limit - out.bytes.len() {
        return 0;
    }
    out.bytes
        .extend_from_slice(unsafe { std::slice::from_raw_parts(p, count) });
    count
}
impl Client {
    pub fn new() -> Self {
        Self(unsafe { curl_easy_init() })
    }
    pub fn fetch(
        &mut self,
        path: &str,
        body: Option<&Value>,
        cancel: Option<&AtomicBool>,
    ) -> Result<Vec<u8>, String> {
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
        let mut out = Download {
            bytes: vec![],
            limit: if path.starts_with("/scarlet/caption/") {
                2 * 1024 * 1024
            } else {
                MAX_SOURCE
            },
        };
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
                if path.starts_with("/plex/") {
                    25000 as c_long
                } else if path.starts_with("/catalog/") {
                    65000 as c_long
                } else if path == "/connection-features" {
                    // While the TV starts, systemctl alone can take 12 s.
                    45000 as c_long
                } else if path == "/privacy" {
                    26000 as c_long
                } else if path == "/wifi/connect" {
                    // The TV answers when it is connected, or has given up.
                    60000 as c_long
                } else if path == "/wifi/power" {
                    // Switching on joins the saved network, a refused switch tries a second way: up to 95 s in aurorad.
                    100000 as c_long
                } else if path == "/apps/uninstall" {
                    45000 as c_long
                } else if path == "/update" {
                    30000 as c_long
                } else if path == "/scarlet/home" {
                    30000 as c_long
                } else if path == "/report" {
                    40000 as c_long
                } else if path == "/tv-settings" {
                    // Undo puts every changed setting back, one after another.
                    60000 as c_long
                } else if path == "/recent/close-all" {
                    17000 as c_long
                } else {
                    12000 as c_long
                }
            );
            opt!(52, (!local) as c_long);
            opt!(68, 3 as c_long);
            opt!(182, 2 as c_long);
            if local {
                opt!(10004, c"".as_ptr());
            }
            if body.is_some() {
                opt!(60, payload.len() as c_long);
                opt!(10015, payload.as_ptr());
            } else {
                opt!(80, 1 as c_long);
            }
            // Only the dedicated stream worker supplies a token. Its Arc
            // outlives curl_easy_perform, including all progress callbacks.
            if let Some(flag) = cancel {
                if flag.load(Ordering::Acquire) {
                    return Err("Cancelled".into());
                }
                opt!(
                    20056,
                    cancelled as extern "C" fn(*const AtomicBool, f64, f64, f64, f64) -> i32
                );
                opt!(10057, flag as *const AtomicBool);
                opt!(43, 0 as c_long);
            }
            let code = curl_easy_perform(h);
            if cancel.is_some() {
                opt!(43, 1 as c_long);
                opt!(10057, std::ptr::null::<c_void>());
            }
            let mut http = 0 as c_long;
            curl_easy_getinfo(h, 0x200002, &mut http);
            if code == 0 && http == 409 && (path.starts_with("/tv-settings") || path.starts_with("/wifi/")) {
                // Refused, and the service says why: that is what the viewer reads.
                if let Some(why) = serde_json::from_slice::<Value>(&out.bytes).ok().and_then(|v| v["error"].as_str().map(str::to_owned)) {
                    return Err(why);
                }
            }
            if code != 0 || !(200..300).contains(&http) {
                return Err(format!("Service unavailable ({http}/{code})"));
            }
        }
        Ok(out.bytes)
    }
}
/// Requests that can keep the TV busy for long. Each kind has a lane of its own, so none waits behind another and the dock, the
/// inputs and the settings wait behind none. Reads and changes of one kind share it and keep their order.
const SLOW: [&str; 8] = ["/connections", "/wifi", "/privacy", "/tv-settings", "/update", "/apps/uninstall", "/recent", "/bluetooth"];
/// A launch that goes to webOS itself, in the seconds before the service is there.
pub const DIRECT: &str = "@launch";
/// Answers in which `ok: false` or an `error` is part of what was asked for: how the last update went, which apps stayed open,
/// how many settings came back. Everywhere else it means that the request failed.
fn content(url: &str, v: &Value) -> bool {
    match url {
        "/update" => v["current"].is_string(),
        "/recent/close-all" => v["recent"].is_array(),
        "/tv-settings" => v["done"].is_u64(),
        "/wallpapers" => v["list"].is_array(),
        "/privacy" => v["steps"].is_array(),
        _ => false,
    }
}
#[derive(Debug)]
pub struct Job {
    cancel: Option<Arc<AtomicBool>>,
    pub key: String,
    pub url: String,
    pub body: Option<Value>,
}
pub enum Reply {
    Captions(String, Option<crate::captions::Track>),
    Data(String, Result<Value, String>),
    Image(String, Option<Pixels>),
    /// The HDMI inputs' states, from the TV (ports.rs), and when it told them.
    Ports(Value, std::time::Instant),
    /// A button of the remote, from the TV itself (early.rs).
    Button(String),
}
// Extract only Aurora's profile pictures from the installed TV font. The large
// system font is released before the first PNG is handed to the image worker.
pub use crate::decode::FACES;
struct Artwork {
    path: String,
    w: u32,
    h: u32,
    // Only HTTPS downloads have a payload. Local assets are read on the
    // decoder thread and never wait behind a slow poster host.
    downloaded: Option<Vec<u8>>,
}

pub struct Service {
    stream: SyncSender<Job>,
    cancel: RefCell<Option<Arc<AtomicBool>>>,
    detail: SyncSender<Job>,
    detail_cancel: RefCell<Option<Arc<AtomicBool>>>,
    browse_cancel: RefCell<Option<Arc<AtomicBool>>>,
    signal_cancel: RefCell<Option<Arc<AtomicBool>>>,
    pc_cancel: RefCell<Option<Arc<AtomicBool>>>,
    cmd: SyncSender<Job>,
    catalog: SyncSender<Job>,
    browse: SyncSender<Job>,
    stills: SyncSender<Job>,
    events: SyncSender<Job>,
    controls: SyncSender<Job>,
    background: SyncSender<Job>,
    launch: SyncSender<Job>,
    /// The lanes of SLOW, each started when it is first needed.
    slow: RefCell<HashMap<&'static str, SyncSender<Job>>>,
    replies: Sender<Reply>,
    images: SyncSender<Artwork>,
    remote: SyncSender<Artwork>,
    pub rx: Receiver<Reply>,
}
fn requests(tx: Sender<Reply>, size: usize) -> SyncSender<Job> {
    let (sender, rx) = mpsc::sync_channel::<Job>(size);
    thread::spawn(move || {
        let mut c = Client::new();
        while let Ok(j) = rx.recv() {
            if j.key.starts_with("captions-") {
                let result = c
                    .fetch(&j.url, None, j.cancel.as_deref())
                    .ok()
                    .and_then(|b| crate::captions::decode(&b));
                if tx.send(Reply::Captions(j.key, result)).is_err() {
                    break;
                }
                crate::wake();
                continue;
            }
            let said = if j.url == DIRECT {
                crate::ums::open_app(j.body.unwrap_or_default())
            } else {
                c.fetch(&j.url, j.body.as_ref(), j.cancel.as_deref()).and_then(|b| {
                    serde_json::from_slice::<Value>(&b).map_err(|_| "Invalid reply".to_string())
                })
            };
            let res = said.and_then(|v| {
                    if content(&j.url, &v) {
                        return Ok(v);
                    }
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
    // Offscreen navigation can exercise write paths without a live transport.
    #[cfg(feature = "diagnostics")]
    pub fn isolated() -> (Self, Receiver<Job>, Sender<Reply>) {
        let (tx, jobs) = mpsc::sync_channel(128);
        let (replies, rx) = mpsc::channel();
        let (images, _) = mpsc::sync_channel(1);
        (
            Self {
                cmd: tx.clone(),
                stream: tx.clone(),
                cancel: RefCell::default(),
                detail: tx.clone(),
                detail_cancel: RefCell::default(),
                browse_cancel: RefCell::default(),
                signal_cancel: RefCell::default(),
                pc_cancel: RefCell::default(),
                catalog: tx.clone(),
                browse: tx.clone(),
                stills: tx.clone(),
                events: tx.clone(),
                controls: tx.clone(),
                background: tx.clone(),
                slow: RefCell::new(SLOW.into_iter().chain(["libraries", "shelves", "signal", "pc", "anime", "close"]).map(|k| (k, tx.clone())).collect()),
                replies: replies.clone(),
                launch: tx,
                remote: images.clone(),
                images,
                rx,
            },
            jobs,
            replies,
        )
    }
    /// Which answers carry what was asked for, and that a slow request holds up nothing but its own kind.
    #[cfg(feature = "diagnostics")]
    pub fn check_lanes() {
        use serde_json::json;
        for (url, v, told) in [
            ("/update", json!({"current":"2.7.2","phase":"error","error":"GitHub release request failed (503)"}), true),
            ("/update", json!({"error":"Method not allowed"}), false),
            ("/recent/close-all", json!({"ok":false,"failed":1,"recent":["a"]}), true),
            ("/tv-settings", json!({"ok":false,"done":3,"left":1}), true),
            ("/wallpapers", json!({"ok":false,"list":[]}), true),
            ("/privacy", json!({"ok":false,"steps":[]}), true),
            ("/privacy", json!({"ok":false,"error":"unknown setting"}), false),
            ("/catalog/tv", json!({"error":"No catalog"}), false),
            ("/launch", json!({"returnValue":false}), false),
        ] {
            assert_eq!(content(url, &v), told, "{url} {v}")
        }
        let (svc, others, _) = Self::isolated();
        let mut lanes = HashMap::new();
        let kinds = SLOW.map(|kind| {
            let (lane, jobs) = mpsc::sync_channel(4);
            lanes.insert(kind, lane);
            (kind, jobs)
        });
        svc.slow.replace(lanes);
        for (key, url, slow) in [
            ("wifi-set", "/wifi/power", "/wifi"),
            ("networks", "/wifi", "/wifi"),
            ("privacy-act", "/privacy", "/privacy"),
            ("tvset-write", "/tv-settings", "/tv-settings"),
            ("update-set", "/update", "/update"),
            ("app-remove", "/apps/uninstall", "/apps/uninstall"),
            ("recent", "/recent/close-all", "/recent"),
            ("bluetooth", "/bluetooth", "/bluetooth"),
            ("inputs", "/inputs", ""),
            ("dock", "/dock", ""),
            ("settings", "/settings", ""),
            ("apps", "/apps?home=1", ""),
            ("volume", "/volume", ""),
        ] {
            assert!(svc.request(key, url, None));
            let got = kinds.iter().find(|k| k.0 == slow).map_or_else(|| others.try_recv(), |k| k.1.try_recv());
            assert_eq!(got.unwrap().url, url)
        }
        println!("Answers with content, and lanes of their own for slow requests OK");
    }
    #[cfg(feature = "diagnostics")]
    pub fn check_artwork() {
        let (mut svc, _, _) = Self::isolated();
        let (remote, slow) = mpsc::sync_channel(1);
        let (local, ready) = mpsc::sync_channel(1);
        svc.remote = remote;
        svc.images = local;
        assert!(svc.image("https://example.invalid/first", 240, 360));
        assert!(!svc.image("https://example.invalid/next", 240, 360));
        assert!(!svc.image("/launch", 42, 42));
        assert!(svc.image("@youtube", 180, 90));
        assert_eq!(ready.try_recv().unwrap().path, "@youtube");
        assert_eq!(
            slow.try_recv().unwrap().path,
            "https://example.invalid/first"
        );
    }
    /// Home's dots do not wait for the service.
    pub fn follow_ports(&self) {
        let to = self.replies.clone();
        crate::ports::listen(move |ports| {
            if to.send(Reply::Ports(ports, std::time::Instant::now())).is_ok() {
                crate::wake()
            }
        })
    }
    /// Nor do the remote's buttons.
    pub fn follow_buttons(&self) {
        let to = self.replies.clone();
        crate::early::start(move |word| {
            if to.send(Reply::Button(word)).is_ok() {
                crate::wake()
            }
        })
    }
    pub fn start() -> Self {
        unsafe {
            curl_global_init(3);
        }
        let (tx, rx) = mpsc::channel();
        let replies = tx.clone();
        let cmd = requests(tx.clone(), 48);
        // A track that was passed over costs nothing here, but a held arrow brings many of them.
        let stream = requests(tx.clone(), 24);
        let catalog = requests(tx.clone(), 3);
        let detail = requests(tx.clone(), 4);
        let browse = requests(tx.clone(), 1);
        let stills = requests(tx.clone(), 1);
        let events = requests(tx.clone(), 1);
        let controls = requests(tx.clone(), 8);
        let background = requests(tx.clone(), 8);
        let launch = requests(tx.clone(), 2);
        let (images, queue) = mpsc::sync_channel::<Artwork>(10);
        let (remote, downloads) = mpsc::sync_channel::<Artwork>(1);
        let downloads = Arc::new(std::sync::Mutex::new(downloads));
        for _ in 0..3 {
        let (downloads, decode, errors) = (downloads.clone(), images.clone(), tx.clone());
        thread::spawn(move || {
            let mut c = Client::new();
            loop {
                let next = downloads.lock().unwrap().recv();
                let Ok(mut art) = next else { break };
                match c.fetch(&art.path, None, None) {
                    Ok(bytes) => {
                        art.downloaded = Some(bytes);
                        if decode.send(art).is_err() {
                            break;
                        }
                    }
                    Err(_) => {
                        if errors.send(Reply::Image(art.path, None)).is_err() {
                            break;
                        }
                        crate::wake();
                    }
                }
            }
        });
        }
        thread::spawn(move || {
            let mut pipe = Pipeline::new();
            let folder = crate::first::folder();

            let mut c = Client::new();
            while let Ok(Artwork {
                path,
                w,
                h,
                downloaded,
            }) = queue.recv()
            {
                let pic = if let Some(face) = path.strip_prefix("@face:") {
                    face.chars().next().and_then(|c| pipe.avatar(c))
                } else if path == "@youtube" {
                    pipe.load(include_bytes!("../../app/youtube.webp"), w, h)
                } else {
                    downloaded
                        .or_else(|| c.fetch(&path, None, None).ok())
                        // The service starts after Scarlet: until then the pictures of the last time.
                        .or_else(|| crate::first::picture(&folder, &path))
                        .and_then(|b| pipe.load(&b, w, h))
                };
                let pic = pic.map(|mut p| {
                    if path.ends_with("#wash") {
                        p.wash()
                    }
                    if path.starts_with("/glass-shot.jpg") {
                        p.expose()
                    }
                    p
                });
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
            background,
            launch,
            slow: RefCell::default(),
            replies,
            catalog,
            stream,
            cancel: RefCell::default(),
            detail,
            detail_cancel: RefCell::default(),
            browse_cancel: RefCell::default(),
            signal_cancel: RefCell::default(),
            pc_cancel: RefCell::default(),
            browse,
            stills,
            remote,
            images,
            rx,
        }
    }
    pub fn cancel_browse(&self) {
        if let Some(old) = self.browse_cancel.take() {
            old.store(true, Ordering::Release)
        }
    }
    /// Nobody looks at the picture's line any more: the open question ends, and with it the service's listening.
    pub fn cancel_signal(&self) {
        if let Some(old) = self.signal_cancel.take() {
            old.store(true, Ordering::Release)
        }
    }
    pub fn cancel_stream(&self) {
        if let Some(old) = self.cancel.take() {
            old.store(true, Ordering::Release)
        }
    }
    pub fn request(&self, key: &str, url: &str, body: Option<Value>) -> bool {
        let mut cancel = None;
        let mut slow = self.slow.borrow_mut();
        let tx = if key.starts_with("stream-") || key.starts_with("captions-") {
            self.cancel_stream();
            cancel = Some(Arc::new(AtomicBool::new(false)));
            self.cancel.replace(cancel.clone());
            &self.stream
        } else if matches!(key, "keys" | "panel" | "panel-idle") {
            &self.events
        } else if key == "panel-close" {
            // Behind nothing: not the reads, and not a launch that takes seconds.
            slow.entry("close").or_insert_with(|| requests(self.replies.clone(), 4))
        } else if matches!(url, "/launch" | DIRECT | "/screensaver") {
            &self.launch
        } else if matches!(url, "/picture" | "/sleep" | "/volume") {
            &self.controls
        } else if let Some(kind) = SLOW.into_iter().find(|k| url.starts_with(k)) {
            slow.entry(kind).or_insert_with(|| requests(self.replies.clone(), 16))
        } else if key == "libraries" {
            // Home asks ahead for the PC page: with the PC off that takes long, and nothing else may wait behind it.
            slow.entry("libraries").or_insert_with(|| requests(self.replies.clone(), 1))
        } else if matches!(key, "weather" | "place" | "saved-index")
            || matches!(url, "/connection-features" | "/pixel-cleaning" | "/status" | "/plex/refresh")
        {
            &self.background
        } else if key.starts_with("detail-") {
            // The viewer has moved on: stop the previous title's lookup instead of waiting behind it.
            cancel = Some(Arc::new(AtomicBool::new(false)));
            if let Some(old) = self.detail_cancel.replace(cancel.clone()) {
                old.store(true, Ordering::Release)
            }
            &self.detail
        } else if key.starts_with("stills-") || key.starts_with("hero-") || key == "report" || url == "/scarlet/home" {
            &self.stills
        } else if key.starts_with("browse-") {
            cancel = Some(Arc::new(AtomicBool::new(false)));
            self.browse_cancel.replace(cancel.clone());
            &self.browse
        } else if key == "signal" {
            // It stays open for seconds: a line of its own.
            cancel = Some(Arc::new(AtomicBool::new(false)));
            self.signal_cancel.replace(cancel.clone());
            slow.entry("signal").or_insert_with(|| requests(self.replies.clone(), 1))
        } else if key.starts_with("shelf-") {
            // Rows by genre or studio take seconds: PC and TV must not wait behind them.
            slow.entry("shelves").or_insert_with(|| requests(self.replies.clone(), 5))
        } else if key.starts_with("pc-") {
            // With the PC off an answer takes long: TV does not wait behind it, nor the next library behind the last one, whose answer
            // nobody takes any more (pc_get).
            cancel = body.is_none().then(|| Arc::new(AtomicBool::new(false)));
            if let Some(old) = self.pc_cancel.replace(cancel.clone()) {
                old.store(true, Ordering::Release)
            }
            slow.entry("pc").or_insert_with(|| requests(self.replies.clone(), 8))
        } else if url.starts_with("/catalog/anime") {
            slow.entry("anime").or_insert_with(|| requests(self.replies.clone(), 3))
        } else if url.starts_with("/catalog/") {
            &self.catalog
        } else {
            &self.cmd
        };
        tx.try_send(Job {
            cancel,
            key: key.into(),
            url: url.into(),
            body,
        })
        .is_ok()
    }
    pub fn image(&self, url: &str, w: u32, h: u32) -> bool {
        if !(url == "@youtube"
            || url.starts_with("@face:")
            || url.starts_with("https://")
            || url.starts_with("/plex/img?src=")
            || url.starts_with("/icon?p=")
            || url.starts_with("/glass-shot.jpg?panel=")
            || url.starts_with("/wallpaper.jpg?"))
        {
            return false;
        }
        // The picture of the screen can take the TV two seconds: logos do not wait behind it.
        let queue = if url.starts_with("https://") || url.starts_with("/plex/img?") || url.starts_with("/glass-shot.jpg") && !url.contains("panel=ahead-") {
            &self.remote
        } else {
            &self.images
        };
        queue
            .try_send(Artwork {
                path: url.to_owned(),
                w,
                h,
                downloaded: None,
            })
            .is_ok()
    }
}
