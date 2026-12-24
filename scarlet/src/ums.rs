//! A single webOS URI pipeline. GL and the exported rectangle belong to SDL's
//! event thread. Only the media thread owns a Luna handle and pumps callbacks.
use serde_json::{json, Value};
use std::{
    ffi::{c_char, c_void, CStr, CString},
    ptr,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender},
        Arc,
    },
    time::{Duration, Instant},
};
pub type Raw = *mut c_void;
type Callback = extern "C" fn(Raw, Raw, Raw) -> bool;
#[repr(C)]
#[derive(Default)]
pub struct Error {
    code: i32,
    message: *mut c_char,
    file: *const c_char,
    line: i32,
    func: *const c_char,
    padding: Raw,
    magic: libc::c_ulong,
}
extern "C" {
    pub fn LSRegister(name: *const c_char, out: *mut Raw, err: *mut Error) -> bool;
    pub fn LSGmainContextAttach(bus: Raw, ctx: Raw, err: *mut Error) -> bool;
    fn LSUnregister(bus: Raw, err: *mut Error) -> bool;
    pub fn LSCallCancel(bus: Raw, token: libc::c_ulong, err: *mut Error) -> bool;
    pub fn LSCall(
        bus: Raw,
        uri: *const c_char,
        payload: *const c_char,
        cb: Callback,
        user: Raw,
        token: *mut libc::c_ulong,
        err: *mut Error,
    ) -> bool;
    fn LSCallOneReply(
        bus: Raw,
        uri: *const c_char,
        payload: *const c_char,
        cb: Callback,
        user: Raw,
        token: *mut libc::c_ulong,
        err: *mut Error,
    ) -> bool;
    pub fn LSMessageGetPayload(msg: Raw) -> *const c_char;
    fn LSErrorInit(err: *mut Error) -> bool;
    fn LSErrorFree(err: *mut Error);
    pub fn g_main_context_new() -> Raw;
    pub fn g_main_context_iteration(ctx: Raw, block: i32) -> i32;
    fn g_main_context_unref(ctx: Raw);
    fn SDL_webOSCreateExportedWindow(kind: i32) -> *const c_char;
    fn SDL_webOSSetExportedWindow(id: *const c_char, src: *mut i32, dst: *mut i32) -> i32;
    fn SDL_webOSDestroyExportedWindow(id: *const c_char);
}
pub fn checked(f: impl FnOnce(*mut Error) -> bool) -> bool {
    let mut err = Error::default();
    unsafe {
        LSErrorInit(&mut err);
    }
    let ok = f(&mut err);
    unsafe {
        LSErrorFree(&mut err);
    }
    ok
}
struct Window(CString);
impl Window {
    fn new() -> Option<Self> {
        let id = unsafe { SDL_webOSCreateExportedWindow(0) };
        if id.is_null() {
            return None;
        }
        let w = Self(unsafe { CStr::from_ptr(id) }.to_owned());
        if w.0.as_bytes().is_empty() {
            return None;
        }
        w.place(1920, 1080).then_some(w)
    }
    fn place(&self, w: i32, h: i32) -> bool {
        let scale = (1920. / w as f32).min(1080. / h as f32);
        let (width, height) = ((w as f32 * scale) as i32, (h as f32 * scale) as i32);
        let mut src = [0, 0, w, h];
        let mut dst = [(1920 - width) / 2, (1080 - height) / 2, width, height];
        unsafe {
            SDL_webOSSetExportedWindow(self.0.as_ptr(), src.as_mut_ptr(), dst.as_mut_ptr()) != 0
        }
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        unsafe { SDL_webOSDestroyExportedWindow(self.0.as_ptr()) }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Control {
    Pause,
    Play,
    Seek(u64),
    Stop,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Ready,
    Playing(bool),
    Clock(u64),
    Length(u64),
    Size(i32, i32),
    End,
    Error,
}
fn millis(v: &Value) -> Option<u64> {
    v.as_f64()
        .filter(|x| (0.0..=604800000.).contains(x))
        .map(|x| x as u64)
}
fn events(v: &Value, id: &str, mut emit: impl FnMut(Event)) {
    if v["mediaId"].as_str().is_some_and(|s| s != id) {
        return;
    }
    if v["returnValue"] == false || !v["error"].is_null() {
        emit(Event::Error);
        return;
    }
    for (k, e) in [
        ("loadCompleted", Event::Ready),
        ("playing", Event::Playing(true)),
        ("paused", Event::Playing(false)),
    ] {
        if (v[k] == true || v[k].is_object()) && v[k]["mediaId"].as_str().is_none_or(|s| s == id) {
            emit(e)
        }
    }
    let clock = &v["currentTime"];
    if clock["mediaId"].as_str().is_none_or(|s| s == id) {
        if let Some(t) = millis(clock).or_else(|| millis(&clock["currentTime"])) {
            emit(Event::Clock(t))
        }
    }
    let source = &v["sourceInfo"];
    if source["mediaId"].as_str().is_none_or(|s| s == id) {
        if let Some(t) = millis(&source["duration"])
            .or_else(|| millis(&source["programs"][0]["duration"]))
            .filter(|t| *t > 0)
        {
            emit(Event::Length(t))
        }
    }
    // The final clock, duration and end flag can arrive in one media notification.
    let end = &v["endOfStream"];
    if (end == true || end.is_object()) && end["mediaId"].as_str().is_none_or(|other| other == id) {
        emit(Event::End);
        return;
    }
    let size = &v["videoInfo"];
    if size["mediaId"].as_str().is_some_and(|s| s != id) {
        return;
    }
    if let (Some(w), Some(h)) = (size["width"].as_u64(), size["height"].as_u64()) {
        if (1..=8192).contains(&w) && (1..=8192).contains(&h) {
            emit(Event::Size(w as i32, h as i32))
        }
    }
}
// LS2 invokes the callback synchronously while iterating this private context.
// Keep the channel allocated until the handle is fully unregistered.
extern "C" fn message(_: Raw, msg: Raw, user: Raw) -> bool {
    let text = unsafe { LSMessageGetPayload(msg) };
    if text.is_null() {
        return true;
    }
    let bytes = unsafe { CStr::from_ptr(text) }.to_bytes();
    if bytes.len() <= 262144 {
        if let Ok(v) = serde_json::from_slice::<Value>(bytes) {
            let tx = unsafe { &*user.cast::<SyncSender<Value>>() };
            let _ = tx.try_send(v);
        }
    }
    true
}
static QUARANTINED: AtomicBool = AtomicBool::new(false);
static IN_USE: AtomicBool = AtomicBool::new(false);
struct Bus {
    handle: Raw,
    context: Raw,
    tx: *mut SyncSender<Value>,
    rx: Receiver<Value>,
}
impl Bus {
    fn open() -> Option<Self> {
        let (tx, rx) = mpsc::sync_channel(64);
        let context = unsafe { g_main_context_new() };
        if context.is_null() {
            IN_USE.store(false, Ordering::Release);
            return None;
        }
        let mut bus = Self {
            handle: ptr::null_mut(),
            context,
            tx: Box::into_raw(Box::new(tx)),
            rx,
        };
        if !checked(|err| unsafe { LSRegister(ptr::null(), &mut bus.handle, err) })
            || bus.handle.is_null()
            || !checked(|err| unsafe { LSGmainContextAttach(bus.handle, context, err) })
        {
            return None;
        }
        Some(bus)
    }
    fn call(&self, method: &str, payload: Value) -> bool {
        self.ask(&format!("com.webos.media/{method}"), payload, method == "subscribe")
    }
    fn ask(&self, method: &str, payload: Value, subscribe: bool) -> bool {
        let uri = CString::new(format!("luna://{method}")).unwrap();
        // JSON writes a zero byte as \u0000: there is none in the text.
        let body = CString::new(payload.to_string()).unwrap();
        let call = if subscribe { LSCall } else { LSCallOneReply };
        let mut token = 0;
        checked(|err| unsafe {
            call(
                self.handle,
                uri.as_ptr(),
                body.as_ptr(),
                message,
                self.tx.cast(),
                &mut token,
                err,
            )
        })
    }
    fn pump(&self) {
        for _ in 0..32 {
            if unsafe { g_main_context_iteration(self.context, 0) } == 0 {
                break;
            }
        }
    }
}
impl Drop for Bus {
    fn drop(&mut self) {
        if !self.handle.is_null() && !checked(|err| unsafe { LSUnregister(self.handle, err) }) {
            QUARANTINED.store(true, Ordering::Release);
            IN_USE.store(false, Ordering::Release);
            return;
        }
        unsafe {
            drop(Box::from_raw(self.tx));
            g_main_context_unref(self.context)
        }
        IN_USE.store(false, Ordering::Release)
    }
}
fn run(
    url: String,
    window: String,
    from: u64,
    paused: bool,
    rx: Receiver<Control>,
    tx: &SyncSender<Event>,
    cancel: &AtomicBool,
) {
    let Some(bus) = Bus::open() else { return };
    if cancel.load(Ordering::Acquire)||!bus.call("load",json!({"uri":url,"type":"media","payload":{"option":{"appId":"com.aurora.scarlet","windowId":window}}})){return}
    let mut id = String::new();
    let mut started = false;
    let start = Instant::now();
    'main: loop {
        let cmd = match rx.recv_timeout(Duration::from_millis(if started { 40 } else { 12 })) {
            Err(mpsc::RecvTimeoutError::Disconnected) | Ok(Control::Stop) => break,
            Ok(c) => Some(c),
            _ => None,
        };
        if cancel.load(Ordering::Acquire) {
            break;
        }
        if !started && start.elapsed() > Duration::from_secs(18) {
            break;
        }
        if let Some(c) = cmd.filter(|_| started) {
            let mut body = json!({"mediaId":id});
            let op = match c {
                Control::Play => "play",
                Control::Pause => "pause",
                Control::Seek(t) => {
                    body["position"] = json!(t);
                    "seek"
                }
                Control::Stop => break,
            };
            if !bus.call(op, body) {
                break;
            }
        }
        bus.pump();
        for data in bus.rx.try_iter().take(64) {
            if id.is_empty() {
                let Some(received) = data["mediaId"]
                    .as_str()
                    .filter(|s| !s.is_empty() && s.len() < 512)
                else {
                    break 'main;
                };
                id = received.into();
                if cancel.load(Ordering::Acquire)
                    || !bus.call("subscribe", json!({"mediaId":id,"subscribe":true}))
                {
                    break 'main;
                }
                if !bus.call("notifyForeground", json!({"connectionId":id})) {
                    break 'main;
                }
            }
            let mut stop = false;
            events(&data, &id, |event| {
                if event == Event::Ready && !started {
                    started = true;
                    if from > 0 && !bus.call("seek", json!({"mediaId":id,"position":from})) {
                        stop = true;
                        return;
                    }
                    if cancel.load(Ordering::Acquire)
                        || (!paused && !bus.call("play", json!({"mediaId":id})))
                    {
                        stop = true;
                        return;
                    }
                }
                stop |= matches!(event, Event::End | Event::Error);
                if tx.try_send(event).is_ok() {
                    crate::wake()
                }
            });
            if stop {
                break 'main;
            }
        }
    }
    if !id.is_empty() {
        bus.call("unload", json!({"mediaId":id}));
        for _ in 0..15 {
            bus.pump();
            std::thread::sleep(Duration::from_millis(10))
        }
    }
}
/// Opens an app through webOS itself: after a cold start Scarlet is there about 15 s before its service.
/// Not on the display thread: the TV takes seconds to answer while it is starting.
pub fn open_app(app: Value) -> Result<Value, String> {
    const FAILED: &str = "The TV did not open it";
    if cfg!(feature = "diagnostics") || QUARANTINED.load(Ordering::Acquire) || IN_USE.swap(true, Ordering::AcqRel) {
        return Err(FAILED.into());
    }
    // From here on Bus gives IN_USE back.
    let bus = Bus::open().ok_or(FAILED)?;
    if !bus.ask("com.webos.applicationManager/launch", app, false) {
        return Err(FAILED.into());
    }
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(12) {
        bus.pump();
        if let Ok(v) = bus.rx.recv_timeout(Duration::from_millis(20)) {
            return Ok(v);
        }
    }
    Err(FAILED.into())
}
pub fn busy() -> bool {
    IN_USE.load(Ordering::Acquire)
}
pub struct Session {
    window: Window,
    cancel: Arc<AtomicBool>,
    tx: SyncSender<Control>,
    rx: Receiver<Event>,
}
impl Session {
    pub fn start(url: String, from: u64, paused: bool) -> Option<Self> {
        if cfg!(feature = "diagnostics")
            || QUARANTINED.load(Ordering::Acquire)
            || IN_USE.swap(true, Ordering::AcqRel)
        {
            return None;
        }
        let Some(window) = Window::new() else {
            IN_USE.store(false, Ordering::Release);
            return None;
        };
        let name = window.0.to_str().unwrap_or_default().to_owned();
        let (tx, commands) = mpsc::sync_channel(12);
        let (output, rx) = mpsc::sync_channel(32);
        let cancel = Arc::new(AtomicBool::new(false));
        let cancelled = cancel.clone();
        if std::thread::Builder::new()
            .name("scarlet-media".into())
            .spawn(move || {
                run(url, name, from, paused, commands, &output, &cancelled);
                let _ = output.try_send(Event::Error);
                crate::wake()
            })
            .is_err()
        {
            IN_USE.store(false, Ordering::Release);
            return None;
        }
        Some(Self {
            window,
            tx,
            rx,
            cancel,
        })
    }
    pub fn send(&self, c: Control) {
        let _ = self.tx.try_send(c);
    }
    pub fn poll(&self) -> Option<Event> {
        match self.rx.try_recv() {
            Ok(Event::Size(w, h)) if !self.window.place(w, h) => Some(Event::Error),
            Ok(e) => Some(e),
            Err(mpsc::TryRecvError::Disconnected) => Some(Event::Error),
            _ => None,
        }
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release);
        self.send(Control::Stop)
    }
}
#[cfg(feature = "diagnostics")]
pub fn check() {
    let mut got = vec![];
    for v in [
        json!({"mediaId":"other","endOfStream":true}),
        json!({"currentTime":{"currentTime":400,"mediaId":"other"}}),
        json!({"sourceInfo":{"mediaId":"other","duration":54000},"videoInfo":{"mediaId":"other","width":1280,"height":720}}),
        json!({"loadCompleted":true,"currentTime":30}),
        json!({"currentTime":{"currentTime":4234}}),
        json!({"sourceInfo":{"duration":99500}}),
        json!({"paused":true}),
        json!({"endOfStream":true,"currentTime":99498,"sourceInfo":{"duration":99500}}),
    ] {
        events(&v, "sample", |e| got.push(e))
    }
    assert_eq!(
        got,
        vec![
            Event::Ready,
            Event::Clock(30),
            Event::Clock(4234),
            Event::Length(99500),
            Event::Playing(false),
            Event::Clock(99498),
            Event::Length(99500),
            Event::End
        ]
    );
}
