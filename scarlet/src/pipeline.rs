use crate::decode::{self, Pixels};
use std::{
    io::{self, Read, Write},
    os::unix::io::AsRawFd,
    process::{Child, Command, Stdio},
};

struct Worker(Child, #[cfg(feature = "diagnostics")] bool);
impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
impl Worker {
    fn start() -> Option<Self> {
        let bin = std::env::current_exe()
            .ok()?
            .with_file_name("scarlet-images");
        let mut p = Self(
            Command::new(bin)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .ok()?,
            #[cfg(feature = "diagnostics")]
            false,
        );
        // A stopped child must never strand the image thread in a blocking write.
        let fd = p.0.stdin.as_ref()?.as_raw_fd();
        unsafe {
            let flags = libc::fcntl(fd, libc::F_GETFL);
            if flags < 0 || libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) < 0 {
                return None;
            }
        }
        let mut head = [0; 4];
        p.read(&mut head).ok()?;
        (head == *b"SCI2").then_some(p)
    }
    fn read(&mut self, mut dst: &mut [u8]) -> io::Result<()> {
        let pipe = self.0.stdout.as_mut().ok_or(io::ErrorKind::BrokenPipe)?;
        while !dst.is_empty() {
            let mut fd = libc::pollfd {
                fd: pipe.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            };
            if unsafe { libc::poll(&mut fd, 1, 2500) } <= 0 {
                return Err(io::ErrorKind::TimedOut.into());
            }
            let n = pipe.read(dst)?;
            if n == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            dst = &mut dst[n..];
        }
        Ok(())
    }
    fn request(&mut self, data: &[u8], w: u32, h: u32) -> io::Result<Option<Pixels>> {
        #[cfg(feature = "diagnostics")]
        let target = self.0.id() as libc::pid_t;
        let pipe = self.0.stdin.as_mut().ok_or(io::ErrorKind::BrokenPipe)?;
        let mut hdr = [0; 12];
        decode::words(&mut hdr.as_mut_slice(), &[data.len() as u32, w, h])?;
        for mut bytes in [&hdr[..], data] {
            while !bytes.is_empty() {
                let mut fd = libc::pollfd {
                    fd: pipe.as_raw_fd(),
                    events: libc::POLLOUT,
                    revents: 0,
                };
                if unsafe { libc::poll(&mut fd, 1, 2500) } <= 0 {
                    return Err(io::ErrorKind::TimedOut.into());
                }
                match pipe.write(bytes) {
                    Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
                    Ok(n) => {
                        #[cfg(feature = "diagnostics")]
                        if self.1 && bytes.len() > n && bytes.len() > 12 {
                            assert_eq!(unsafe { libc::kill(target, libc::SIGKILL) }, 0);
                            self.1 = false;
                        }
                        bytes = &bytes[n..];
                    }
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => continue,
                    Err(e) => return Err(e),
                }
            }
        }
        let mut hdr = [0; 8];
        self.read(&mut hdr)?;
        let mut r = &hdr[..];
        let x = decode::read_word(&mut r)?;
        let y = decode::read_word(&mut r)?;
        if x == 0 && y == 0 {
            return Ok(None);
        }
        let (w, h) = if data.is_empty() { (64, 64) } else { (w, h) };
        if !decode::valid(x, y) || x > w || y > h {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut rgba = vec![0; x as usize * y as usize * 4];
        self.read(&mut rgba)?;
        Ok(Some(Pixels { w: x, h: y, rgba }))
    }
}
pub struct Pipeline(
    Option<Worker>,
    Option<std::collections::HashMap<char, Vec<u8>>>,
    /// When the worker was started last.
    std::time::Instant,
);
impl Pipeline {
    #[cfg(feature = "diagnostics")]
    pub fn wide(&self) -> bool {
        self.0.is_some()
    }
    #[cfg(feature = "diagnostics")]
    pub fn interrupt_transfer(&mut self) {
        self.0.as_mut().unwrap().1 = true;
    }
    #[cfg(feature = "diagnostics")]
    pub fn interrupt_worker(&mut self) {
        if let Some(worker) = self.0.as_mut() {
            worker.0.kill().unwrap();
            worker.0.wait().unwrap();
        }
    }
    pub fn new() -> Self {
        Self(Worker::start(), None, std::time::Instant::now())
    }
    /// The 64-bit worker. One that was lost, as after a silence right after power-on, is started again, at most once a minute: without
    /// it every later picture is decoded in this 32-bit process.
    fn worker(&mut self) -> Option<&mut Worker> {
        if self.0.is_none() && self.2.elapsed().as_secs() >= 60 {
            self.2 = std::time::Instant::now();
            self.0 = Worker::start()
        }
        self.0.as_mut()
    }
    pub fn avatar(&mut self, c: char) -> Option<Pixels> {
        if !decode::FACES.contains(c) {
            return None;
        }
        if let Some(worker) = self.worker() {
            match worker.request(&[], c as u32, 0) {
                Ok(Some(p)) => return Some(p),
                Err(_) => {
                    self.0.take();
                }
                Ok(None) => {}
            }
        }
        let icons = self.1.get_or_insert_with(decode::avatar_images);
        decode::decode(icons.get(&c)?, 64, 64)
    }
    pub fn load(&mut self, b: &[u8], w: u32, h: u32) -> Option<Pixels> {
        if b.is_empty() || !decode::valid(w, h) || b.len() > decode::MAX_SOURCE {
            return None;
        }
        if let Some(worker) = self.worker() {
            if let Ok(result) = worker.request(b, w, h) {
                return result;
            }
            self.0.take();
        }
        decode::decode(b, w, h)
    }
}
