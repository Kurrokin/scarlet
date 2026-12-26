//! webOS native process. Only the display thread owns GL objects and SDL state.
#![cfg_attr(feature = "diagnostics", allow(dead_code))]
mod auxv;
mod captions;
#[cfg(feature = "diagnostics")]
mod check;
mod customize;
mod decode;
mod early;
mod faces;
mod filters;
mod first;
mod gl;
mod icons;
mod marks;
#[cfg(feature = "frame-meter")]
mod meter;
mod model;
#[cfg(feature = "diagnostics")]
mod offscreen;
mod picture;
mod pipeline;
mod ports;
mod service;
mod settings;
mod shell;
mod surface;
mod tints;
mod ums;
use shell::{Key, Shell};
use std::{
    ffi::{c_char, c_void, CStr},
    time::Instant,
};
type Handle = *mut c_void;
extern "C" {
    fn SDL_Init(bits: u32) -> i32;
    fn SDL_GetError() -> *const c_char;
    fn SDL_GL_SetAttribute(key: i32, value: i32) -> i32;
    fn SDL_CreateWindow(title: *const u8, x: i32, y: i32, w: i32, h: i32, flags: u32) -> Handle;
    fn SDL_GL_CreateContext(w: Handle) -> Handle;
    fn SDL_GL_SetSwapInterval(interval: i32) -> i32;
    fn SDL_GL_GetDrawableSize(w: Handle, x: *mut i32, y: *mut i32);
    fn SDL_GetWindowSize(w: Handle, x: *mut i32, y: *mut i32);
    fn SDL_GL_SwapWindow(w: Handle);
    fn SDL_GL_DeleteContext(c: Handle);
    fn SDL_DestroyWindow(w: Handle);
    fn SDL_Quit();
    fn SDL_WaitEventTimeout(evt: *mut Event, ms: i32) -> i32;
    fn SDL_PushEvent(evt: *mut Event) -> i32;
    fn SDL_PollEvent(evt: *mut Event) -> i32;
}
// SDL_Event is a 56-byte union on webOS. Keep extra space and pointer alignment.
#[repr(C, align(8))]
#[derive(Default)]
struct Event([i32; 16]);
// Wake the idle display loop as soon as a remote shortcut or worker reply arrives.
static EVENT_LOOP: std::sync::Mutex<bool> = std::sync::Mutex::new(false);
/// Rung with every wake: the hidden panel sleeps on it, because SDL 2.0.14 waits by looking every millisecond.
static BELL: (std::sync::Mutex<bool>, std::sync::Condvar) = (std::sync::Mutex::new(false), std::sync::Condvar::new());
fn wake() {
    *BELL.0.lock().unwrap() = true;
    BELL.1.notify_one();
    let alive = EVENT_LOOP.lock().unwrap();
    if *alive {
        let mut event = Event::default();
        event.0[0] = 0x8000;
        unsafe {
            SDL_PushEvent(&mut event);
        }
    }
}
// webOS SDL_KeyboardEvent adds inputSource after windowID. Word 4 holds
// state, repeat and two padding bytes. Mouse and window events are unchanged.
fn key(v: &[i32; 16]) -> Option<Key> {
    let (sc, sym) = (v[5], v[6]);
    use Key::*;
    Some(match sc {
        80 => Left,
        79 => Right,
        82 => Up,
        81 => Down,
        40 | 88 | 44 => Ok,
        41 | 42 | 270 | 482 => Back,
        101 | 118 | 62 => Quick,
        487 => Green,
        486 => Inputs,
        488 => Settings,
        489 => Full,
        30..=38 => Digit((sc - 29) as u8),
        39 | 98 => Digit(0),
        89..=97 => Digit((sc - 88) as u8),
        // SDL 2.0.14 on the C4: channel keys 480 and 481, media keys 450 to 452 beside SDL's own.
        75 | 480 => PageUp,
        78 | 481 => PageDown,
        450 => Play,
        72 => Pause,
        261 => Toggle,
        120 | 260 => Stop,
        285 | 452 => Rewind,
        286 | 451 => Forward,
        258 => Next,
        259 => Previous,
        490 => Info,
        498 => Captions,
        483 | 500 => Audio,
        _ => match sym {
            461 | 27 => Back,
            403 => Inputs,
            404 => Green,
            405 => Settings,
            406 => Full,
            13 => Ok,
            _ => return None,
        },
    })
}
/// Puts the pointer away or shows it; the next shake of the remote brings it back too. Not SDL_ShowCursor(0): on webOS that takes the
/// pointer's picture away for good, and every later shake shows it for 60 ms only (seen on the C4). The TV hides the pointer
/// by itself when an arrow is pressed, so keys need nothing here.
unsafe fn turn_pointer(show: bool) {
    static HIDE: std::sync::OnceLock<Option<unsafe extern "C" fn(i32)>> = std::sync::OnceLock::new();
    let hide = HIDE.get_or_init(|| {
        let f = libc::dlsym(libc::RTLD_DEFAULT, c"SDL_webOSCursorVisibility".as_ptr().cast());
        (!f.is_null()).then(|| std::mem::transmute::<*mut libc::c_void, unsafe extern "C" fn(i32)>(f))
    });
    if let Some(hide) = hide {
        hide(show.into())
    }
}
unsafe fn error() -> String {
    CStr::from_ptr(SDL_GetError())
        .to_string_lossy()
        .into_owned()
}
unsafe fn run(window: Handle, panel: bool, over: Option<surface::Surface>) -> Result<(), String> {
    let (mut dw, mut dh, mut ww, mut wh) = (0, 0, 0, 0);
    SDL_GL_GetDrawableSize(window, &mut dw, &mut dh);
    SDL_GetWindowSize(window, &mut ww, &mut wh);
    if dw <= 0 || dh <= 0 || ww <= 0 || wh <= 0 {
        return Err("Invalid display size".into());
    }
    let sync = SDL_GL_SetSwapInterval(1) == 0;
    let mut gpu = gl::Gpu::new([dw, dh])?;
    let mut app = Shell::new(panel);
    app.keep_panel(over.is_some());
    let mut visible = true;
    let mut draw = true;
    let mut motion = false;
    let mut shown = panel;
    let mut last = Instant::now();
    #[cfg(feature = "frame-meter")]
    let (mut meter, mut opening) = (meter::Meter::new(), meter::Opening::default());
    let mut ev = Event::default();
    let (mut warm, mut letters) = (false, 0);
    // The panel's window is out of sight while the chosen application opens.
    let mut away = false;
    let mut put_away: Option<Instant> = None;
    // Read once here, not inside the first settings or drawer animation.
    let _ = (settings::spec(), customize::spec());
    loop {
        #[cfg(feature = "frame-meter")]
        if visible && if panel { opening.running() } else { meter.report_pending() } {
            draw = true;
        }
        let parked = app.panel_parked();
        let wait = if parked || away {
            let again = over.as_ref().and_then(|o| o.rest());
            if warm || away {
                let rung = BELL.0.lock().unwrap();
                // The last step of the volume waits for its moment, not for half a second.
                let time = std::time::Duration::from_millis(if app.panel_leaving() { 30 } else { 500 });
                let time = again.map_or(time, |a| a.min(time));
                *BELL.1.wait_timeout_while(rung, time, |rung| !*rung).unwrap().0 = false
            }
            0
        } else if visible && (draw || motion) {
            0
        } else if !visible {
            // Behind an app or an input for hours: SDL's own waiting would wake the processor every millisecond.
            let rung = BELL.0.lock().unwrap();
            *BELL.1.wait_timeout_while(rung, std::time::Duration::from_millis(33), |rung| !*rung).unwrap().0 = false;
            0
        } else if app.drain_replies {
            0
        } else if !panel && !warm {
            // Its letters are made ready a few at a time, before anybody opens a page that needs them.
            8
        } else {
            250
        };
        // Out of sight nothing has a time of its own: nobody would act on it, and a time that is over would never let it rest.
        let wait = if visible { app.wait_ms(wait) } else { wait };
        let mut ready = SDL_WaitEventTimeout(&mut ev, wait) > 0;
        while ready {
            let v = &ev.0;
            if visible
                && (matches!(v[0], 0x401 | 0x403) || (v[0] == 0x300 && !matches!(v[5], 484 | 485)))
                && (app.wake() || app.dismiss_intro())
            {
                draw = true;
                ready = SDL_PollEvent(&mut ev) > 0;
                continue;
            }
            match v[0] {
                0x100 | 0x101 => {
                    app.finish_video();
                    return Ok(());
                }
                0x103 | 0x104 => {
                    if visible {
                        app.leave_note()
                    }
                    app.suspend();
                    app.dismiss_intro();
                    app.stop_saver();
                    visible = false
                }
                0x106 => {
                    visible = true;
                    draw = true;
                    app.resume()
                }
                0x200 => match v[3] & 255 {
                    2 | 7 => {
                        if visible {
                            app.leave_note()
                        }
                        app.suspend();
                        app.dismiss_intro();
                        app.stop_saver();
                        visible = false
                    }
                    13 => app.lose_focus(),
                    1 | 3 | 9 | 12 => {
                        if !visible {
                            app.resume()
                        }
                        visible = true;
                        draw = true
                    }
                    14 => {
                        app.finish_video();
                        return Ok(());
                    }
                    _ => {}
                },
                0x300 if visible => {
                    if let Some(k) = key(v) {
                        if v[4] & 0xff00 == 0 || k.repeats() {
                            // A coloured button is no arrow: red has to know whether the pointer shows.
                            if !matches!(v[5], 486..=489) {
                                app.keys_lead()
                            }
                            // The coloured buttons, when they come from the TV itself instead of the service.
                            let colour = match v[5] {
                                486 => "bar",
                                487 => "subs",
                                488 => "list",
                                489 => "settings",
                                _ => "",
                            };
                            if !colour.is_empty() {
                                app.player_button(colour)
                            } else if matches!(k, Key::Ok) {
                                app.begin_ok(false)
                            } else {
                                app.press(k)
                            }
                            draw = true
                        }
                    }
                }
                0x301 if visible && matches!(key(v), Some(Key::Ok)) => {
                    draw |= app.finish_ok(Some(false))
                }
                0x402 if visible => {
                    app.end_drag();
                    draw |= app.finish_ok(Some(true))
                }
                0x400 | 0x401 if visible && !app.sleeping() => {
                    let x = v[5] as f32 * 1920. / ww as f32;
                    let y = v[6] as f32 * 1080. / wh as f32;
                    if v[0] == 0x401 {
                        draw |= app.click(x, y)
                    } else if app.pointer_awake(x, y, false) {
                        draw |= app.pointer(x, y, false);
                    } else if app.pointer_locked() && put_away.is_none_or(|at| at.elapsed().as_millis() > 250) {
                        // The player's controls are away (GREEN, or nobody moved): the pointer does not stay over the film either.
                        put_away = Some(Instant::now());
                        turn_pointer(false)
                    }
                }
                0x403 if visible => draw |= app.wheel(v[4], v[5]),
                0x2000 | 0x2001 => return Err("Graphics device reset".into()),
                _ => {}
            }
            ready = SDL_PollEvent(&mut ev) > 0;
        }
        if panel && !visible {
            if over.is_none() {
                return Ok(());
            }
            // Another window took the screen: this one goes out of sight and waits for the next button.
            app.drop_panel();
            visible = true
        }
        if !visible {
            #[cfg(feature = "frame-meter")]
            meter.hidden();
            app.save_unseen();
            continue;
        }
        #[cfg(feature = "frame-meter")]
        {
            meter.frame();
            draw |= !panel && meter.drive(&mut app);
        }
        let sleeping = app.sleeping();
        draw |= app.update(&mut gpu)?;
        #[cfg(feature = "frame-meter")]
        meter.updated();
        if app.panel_finished() {
            // Told to end, or without a backend for a minute: this process is not needed any more.
            let Some(over) = over.as_ref().filter(|_| app.panel_stays()) else { return Ok(()) };
            if !std::mem::take(&mut away) {
                over.hide()
            }
            #[cfg(feature = "frame-meter")]
            opening.left();
            app.park(&mut gpu)?;
            (draw, motion) = (false, false);
            continue;
        }
        if app.panel_leaving() {
            // The last answers need no window: it would keep the remote from what lies under it.
            if let Some(over) = over.as_ref().filter(|_| !away) {
                over.hide();
                away = true
            }
            (draw, motion) = (false, false);
            continue;
        }
        if app.panel_parked() {
            if !warm {
                warm = gpu.warm(&mut letters)
            }
            draw = false;
            continue;
        }
        if app.panel_launching() {
            // webOS ends an overlay that is on screen when another application comes forward, so this one leaves first. It
            // comes back only to say that the launch failed.
            if let (Some(over), false) = (&over, away) {
                over.hide();
                away = true
            }
            draw = false;
            motion = false;
            continue;
        }
        let parked = parked || std::mem::take(&mut away);
        if parked {
            if let Some(over) = &over {
                over.back()
            }
            // Out of sight the compositor may never have confirmed the last picture: the first one does not wait for that.
            SDL_GL_SetSwapInterval(0);
            draw = true;
            #[cfg(feature = "frame-meter")]
            opening.begin()
        }
        if !sleeping && app.sleeping() {
            turn_pointer(false)
        }
        if let Some(show) = app.pointer_turn.take() {
            turn_pointer(show)
        }
        draw |= app.finish_ok(None);
        if draw || motion {
            let now = Instant::now();
            // After idling the clock has run on: a new move starts with one ordinary frame, not with half the distance.
            let dt = if motion {
                (now - last).as_secs_f32().min(0.034)
            } else {
                1. / 60.
            };
            let moved = motion.then(|| (now - last).as_secs_f32() * 1000.);
            last = now;
            motion = app.present(&mut gpu, dt, draw);
            #[cfg(feature = "frame-meter")]
            meter.overlay(&mut gpu);
            gpu.flush();
            if let Some(gap) = moved {
                app.note_frame(now, now.elapsed().as_secs_f32() * 1000., gap)
            }
            #[cfg(feature = "frame-meter")]
            meter.drawn();
            SDL_GL_SwapWindow(window);
            if parked {
                SDL_GL_SetSwapInterval(1);
            }
            if !std::mem::replace(&mut shown, true) {
                first::shown()
            }
            app.panel_swapped();
            motion |= app.panel_arriving();
            #[cfg(feature = "frame-meter")]
            if panel {
                opening.swapped(meter.work());
                if !app.panel_arriving() {
                    opening.entered()
                }
            } else {
                meter.swapped(&gpu)
            }
            draw = false;
            if !sync {
                let period = std::time::Duration::from_micros(16667);
                std::thread::sleep(period.saturating_sub(now.elapsed()))
            }
        } else if !panel && !warm {
            warm = gpu.warm(&mut letters)
        }
    }
}
unsafe fn startup() -> Result<(), String> {
    libc::signal(libc::SIGPIPE, libc::SIG_IGN);
    std::env::set_var("SDL_WEBOS_ACCESS_POLICY_KEYS_BACK", "true");
    let panel = std::env::current_exe().is_ok_and(|p| p.ends_with("scarlet-panel"));
    if panel {
        surface::drop_rights()?;
        std::env::set_var("SDL_WEBOS_CURSOR_SLEEP_TIME", "5");
    }
    if SDL_Init(0x20) != 0 {
        return Err(error());
    }
    for (attr, v) in [
        (21, 4),
        (17, 2),
        (18, 0),
        (5, 1),
        (0, 8),
        (1, 8),
        (2, 8),
        (3, 8),
        (6, 0),
    ] {
        SDL_GL_SetAttribute(attr, v);
    }
    let w = SDL_CreateWindow(c"Scarlet".as_ptr().cast(), 0, 0, 1920, 1080, 7);
    if w.is_null() {
        return Err(error());
    }
    let over = if panel { surface::Surface::overlay(w) } else { None };
    if panel && over.is_none() {
        // As an ordinary window it would replace the picture it should lie over.
        return Err("No overlay window on this TV".into());
    }
    let c = SDL_GL_CreateContext(w);
    if c.is_null() {
        return Err(error());
    }
    *EVENT_LOOP.lock().unwrap() = true;
    let result = run(w, panel, over);
    *EVENT_LOOP.lock().unwrap() = false;
    SDL_GL_DeleteContext(c);
    SDL_DestroyWindow(w);
    result
}
/// Shows an empty, clear window and takes it away as a closing panel does. With WAYLAND_DEBUG=client the TV's own library writes down in which
/// order the pictures and the word to go really leave: a picture after that word brings the window back, unseen, and it takes every button.
#[cfg(all(not(test), feature = "diagnostics"))]
unsafe fn hide_trial(times: u32) -> Result<(), String> {
    surface::drop_rights()?;
    if SDL_Init(0x20) != 0 {
        return Err(error());
    }
    for (attr, v) in [(21, 4), (17, 2), (18, 0), (5, 1), (0, 8), (1, 8), (2, 8), (3, 8), (6, 0)] {
        SDL_GL_SetAttribute(attr, v);
    }
    let w = SDL_CreateWindow(c"Scarlet".as_ptr().cast(), 0, 0, 1920, 1080, 7);
    if w.is_null() {
        return Err(error());
    }
    let over = surface::Surface::overlay(w).ok_or("No overlay window on this TV")?;
    if SDL_GL_CreateContext(w).is_null() {
        return Err(error());
    }
    let _gpu = gl::Gpu::new([1920, 1080])?;
    let wait: u64 = std::env::var("SCARLET_HIDE_WAIT").ok().and_then(|n| n.parse().ok()).unwrap_or(0);
    // Without it: as it was up to 0.11.0.
    let again = std::env::var("SCARLET_HIDE_ONCE").is_err();
    let mut ev = Event::default();
    for n in 0..times {
        SDL_GL_SetSwapInterval(0);
        for frame in 0..5 {
            gl::empty();
            SDL_GL_SwapWindow(w);
            if frame == 0 {
                SDL_GL_SetSwapInterval(1);
            }
            while SDL_PollEvent(&mut ev) > 0 {}
        }
        std::thread::sleep(std::time::Duration::from_millis(wait));
        eprintln!("HIDE {n}");
        over.hide();
        let since = Instant::now();
        while since.elapsed().as_millis() < std::env::var("SCARLET_HIDE_REST").ok().and_then(|n| n.parse().ok()).unwrap_or(120) {
            while SDL_PollEvent(&mut ev) > 0 {}
            if again {
                over.rest();
            }
            std::thread::sleep(std::time::Duration::from_millis(5))
        }
        over.back();
        eprintln!("REST {n}")
    }
    Ok(())
}
#[cfg(all(not(test), feature = "diagnostics"))]
#[no_mangle]
pub extern "C" fn main() -> i32 {
    if let Some(n) = std::env::var("SCARLET_HIDE").ok().and_then(|n| n.parse().ok()) {
        return match unsafe { hide_trial(n) } {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("{e}");
                1
            }
        };
    }
    check::check();
    0
}
#[cfg(all(not(test), not(feature = "diagnostics")))]
#[no_mangle]
pub extern "C" fn main() -> i32 {
    if std::env::args().nth(1).as_deref() == Some("--ports") {
        return ports::print();
    }
    unsafe {
        let result = startup();
        SDL_Quit();
        if let Err(e) = result {
            eprintln!("Scarlet: {e}");
            1
        } else {
            0
        }
    }
}
