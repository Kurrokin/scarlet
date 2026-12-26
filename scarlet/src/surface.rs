//! The panel's own window: over another application instead of in its place, and out of sight without ending the process.
//! SDL has no call for either, so this talks to the compositor through the objects SDL already made.
use super::Handle;
use std::{cell::Cell, ffi::{c_char, c_void, CStr}, time::{Duration, Instant}};
extern "C" {
    fn SDL_GetVersion(version: *mut u8);
    fn SDL_GetWindowWMInfo(window: Handle, info: *mut Info) -> i32;
}
#[repr(C)]
struct Info {
    version: [u8; 4],
    system: u32,
    display: Handle,
    surface: Handle,
    rest: [usize; 30],
}
type Send = unsafe extern "C" fn(Handle, u32, ...);
pub struct Surface {
    display: Handle,
    surface: Handle,
    send: Send,
    flush: unsafe extern "C" fn(Handle) -> i32,
    /// Since when it is out of sight, and how often it was taken away again.
    left: Cell<Option<(Instant, usize)>>,
}
/// The graphics driver hands the last picture to the compositor after the swap has returned, from a thread of its own. When the word to go
/// overtakes it, that picture brings the window back: clear, so nobody sees it, and over everything, so it takes every button of the remote
/// (2026-12-26 on the C4: 22 of 25 times when hidden at once, never 50 ms later). So the window is taken away again, in ms after the first time.
const AGAIN: [u64; 6] = [12, 30, 60, 120, 300, 900];
impl Surface {
    /// None when this TV's SDL or compositor is not the one this was made for; the caller then does without.
    pub unsafe fn overlay(window: Handle) -> Option<Self> {
        let mut version = [0u8; 4];
        SDL_GetVersion(version.as_mut_ptr());
        if version[..3] != [2, 0, 14] {
            return None;
        }
        let lib = libc::dlopen(c"libwayland-client.so.0".as_ptr().cast(), libc::RTLD_NOW);
        if lib.is_null() {
            return None;
        }
        let find = |name: &CStr| {
            let f = libc::dlsym(lib, name.as_ptr().cast());
            (!f.is_null()).then_some(f)
        };
        let send = std::mem::transmute::<*mut c_void, Send>(find(c"wl_proxy_marshal")?);
        let class = std::mem::transmute::<*mut c_void, unsafe extern "C" fn(Handle) -> *const c_char>(find(c"wl_proxy_get_class")?);
        let flush = std::mem::transmute::<*mut c_void, unsafe extern "C" fn(Handle) -> i32>(find(c"wl_display_flush")?);
        let mut info: Info = std::mem::zeroed();
        info.version = [2, 0, 14, 0];
        if SDL_GetWindowWMInfo(window, &mut info) == 0 || info.system != 6 || info.surface.is_null() {
            return None;
        }
        // SDL 2.0.14 keeps its Wayland data at 0x90 of the window: the surface at 8 and webOS's shell surface at 0x38.
        let own = *window.cast::<Handle>().add(0x90 / 4);
        if own.is_null() || *own.cast::<Handle>().add(2) != info.surface {
            return None;
        }
        let shell = *own.cast::<Handle>().add(0x38 / 4);
        if shell.is_null() || CStr::from_ptr(class(shell)) != c"wl_webos_shell_surface" {
            return None;
        }
        // wl_webos_shell_surface.set_property
        send(shell, 2, c"_WEBOS_WINDOW_TYPE".as_ptr(), c"_WEBOS_WINDOW_TYPE_OVERLAY".as_ptr());
        Some(Self { display: info.display, surface: info.surface, send, flush, left: Cell::new(None) })
    }
    /// Takes the picture away. The next swap brings the window back; `rest` belongs to the time until then.
    pub unsafe fn hide(&self) {
        self.left.set(Some((Instant::now(), 0)));
        self.send_away()
    }
    /// Out of sight: sees to it that it stays so. How long until it has to be asked again, None once that is over.
    pub unsafe fn rest(&self) -> Option<Duration> {
        let (since, mut done) = self.left.get()?;
        let gone = since.elapsed();
        let due = |n: usize| AGAIN.get(n).map(|ms| Duration::from_millis(*ms));
        if due(done).is_some_and(|at| gone >= at) {
            self.send_away();
            while due(done).is_some_and(|at| gone >= at) {
                done += 1
            }
        }
        self.left.set(due(done).map(|_| (since, done)));
        due(done).map(|at| at.saturating_sub(gone).max(Duration::from_millis(1)))
    }
    /// It is about to be drawn again.
    pub fn back(&self) {
        self.left.set(None)
    }
    unsafe fn send_away(&self) {
        (self.send)(self.surface, 1, std::ptr::null_mut::<c_void>(), 0i32, 0i32);
        (self.send)(self.surface, 6);
        (self.flush)(self.display);
    }
}
/// The backend starts the panel itself, because webOS ends every overlay application when another one comes forward. The
/// backend is root; the panel gives that up first: SCARLET_USER is "user group other,groups". It also ends with the backend.
pub unsafe fn drop_rights() -> Result<(), String> {
    if libc::geteuid() != 0 {
        return Ok(());
    }
    let text = std::env::var("SCARLET_USER").map_err(|_| "The panel does not run as root")?;
    let ids: Vec<u32> = text.split([' ', ',']).filter_map(|v| v.parse().ok()).collect();
    let [user, group, others @ ..] = &ids[..] else { return Err("No user for the panel".into()) };
    if *user == 0
        || *group == 0
        || libc::setgroups(others.len() as _, others.as_ptr().cast()) != 0
        || libc::setgid(*group) != 0
        || libc::setuid(*user) != 0
        || libc::geteuid() == 0
    {
        return Err("The panel could not give up root".into());
    }
    libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
    if libc::getppid() == 1 {
        return Err("The backend is gone".into());
    }
    Ok(())
}
