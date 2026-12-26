//! Optional hardware smoke check. EGL pbuffer only. No window, SDL, swap or screen capture.
use std::{ffi::c_void, ptr};
type E = *mut c_void;
extern "C" {
    fn eglGetDisplay(native: E) -> E;
    fn eglInitialize(d: E, major: *mut i32, minor: *mut i32) -> u32;
    fn eglChooseConfig(d: E, attrs: *const i32, cfg: *mut E, size: i32, count: *mut i32) -> u32;
    fn eglCreatePbufferSurface(d: E, cfg: E, attrs: *const i32) -> E;
    fn eglCreateContext(d: E, cfg: E, share: E, attrs: *const i32) -> E;
    fn eglMakeCurrent(d: E, draw: E, read: E, ctx: E) -> u32;
    fn eglGetError() -> u32;
    fn eglDestroyContext(d: E, c: E) -> u32;
    fn eglDestroySurface(d: E, s: E) -> u32;
    fn eglTerminate(d: E) -> u32;
    fn glGetError() -> u32;
    fn glReadPixels(x: i32, y: i32, w: i32, h: i32, format: u32, kind: u32, p: *mut u8);
}
pub unsafe fn check(data: crate::model::Data) {
    let shots = std::env::var("SCARLET_SHOTS").ok();
    let size = if shots.is_some() {
        [1920, 1080]
    } else {
        [192, 108]
    };
    let null = ptr::null_mut();
    let display = eglGetDisplay(null);
    if display.is_null() || eglInitialize(display, ptr::null_mut(), ptr::null_mut()) == 0 {
        println!("Offscreen EGL unavailable ({:#x})", eglGetError());
        return;
    }
    let mut cfg = null;
    let mut count = 0;
    // EGL_SURFACE_TYPE=PBUFFER_BIT, RENDERABLE_TYPE=OPENGL_ES2_BIT
    let choose = [
        0x3033, 1, 0x3040, 4, 0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3021, 8, 0x3038,
    ];
    if eglChooseConfig(display, choose.as_ptr(), &mut cfg, 1, &mut count) == 0 || count < 1 {
        println!("No offscreen config ({:#x})", eglGetError());
        eglTerminate(display);
        return;
    }
    let p = eglCreatePbufferSurface(
        display,
        cfg,
        [0x3057, size[0], 0x3056, size[1], 0x3038].as_ptr(),
    );
    let c = eglCreateContext(display, cfg, null, [0x3098, 2, 0x3038].as_ptr());
    if !p.is_null() && !c.is_null() && eglMakeCurrent(display, p, p, c) != 0 {
        let mut g = crate::gl::Gpu::new(size).expect("GLES2 startup");
        if let Some(seconds) = std::env::var("SCARLET_CHAOS").ok().and_then(|v| v.parse().ok()) {
            let seed = std::env::var("SCARLET_SEED").ok().and_then(|v| v.parse().ok()).unwrap_or(20261226);
            crate::shell::cause_bugs(&mut g, seconds, seed);
            return;
        }
        if let Some(dir) = shots {
            crate::shell::shots(&mut g, dir);
            return;
        }
        g.begin();
        g.glass([60., 60., 1800., 960.], 36.);
        g.text(
            "Scarlet",
            [60., 160., 1600., 120.],
            44,
            crate::gl::WHITE,
            true,
        );
        // Cross a batch boundary with square fills before the rounded test.
        for _ in 0..513 {
            g.rect([10., 10., 30., 30.], 0., crate::gl::WHITE);
        }
        g.rect([900., 450., 120., 180.], 8., [1., 0., 0., 1.]);
        g.flush();
        let mut pixel = [0u8; 4];
        glReadPixels(96, 54, 1, 1, 0x1908, 0x1401, pixel.as_mut_ptr());
        assert_eq!(glGetError(), 0, "GL command failed");
        assert!(
            pixel[0] > 230 && pixel[1] < 20 && pixel[2] < 20,
            "unexpected colour {pixel:?}"
        );
        g.rect([900., 450., 120., 180.], 0., [0., 0., 1., 0.5]);
        g.flush();
        glReadPixels(96, 54, 1, 1, 0x1908, 0x1401, pixel.as_mut_ptr());
        assert_eq!(pixel[3], 255, "Opaque UI lost alpha");
        g.video();
        glReadPixels(96, 54, 1, 1, 0x1908, 0x1401, pixel.as_mut_ptr());
        assert_eq!(pixel, [0; 4], "Video surface must be transparent");
        println!("GLES2 shaders, glass, atlas and offscreen draw OK");
        crate::shell::check_frames(&mut g, data);
        assert_eq!(glGetError(), 0, "Rendering a view failed");
        eglMakeCurrent(display, null, null, null);
    } else {
        println!("Offscreen EGL context unavailable ({:#x})", eglGetError())
    }
    if !c.is_null() {
        eglDestroyContext(display, c);
    }
    if !p.is_null() {
        eglDestroySurface(display, p);
    }
    eglTerminate(display);
}

// Only reads the diagnostic's private EGL buffer. Never reads the TV's screen.
pub fn drawer_pixels() -> Vec<u8> {
    let mut rgba = vec![0_u8; 44 * 102 * 4];
    unsafe {
        glReadPixels(145, 3, 44, 102, 0x1908, 0x1401, rgba.as_mut_ptr());
        assert_eq!(glGetError(), 0)
    }
    rgba
}

pub fn private_pixel(x: i32, y: i32) -> [u8; 4] {
    let mut rgba = [0; 4];
    unsafe {
        glReadPixels(x, y, 1, 1, 0x1908, 0x1401, rgba.as_mut_ptr());
        assert_eq!(glGetError(), 0);
    }
    rgba
}
