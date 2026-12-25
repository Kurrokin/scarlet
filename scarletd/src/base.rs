//! The log, the clock, timers and programs: what every other part uses.
use std::{
    collections::BTreeMap,
    io::{Read, Write},
    process::{Command, Stdio},
    sync::{atomic::{AtomicU64, Ordering}, Condvar, Mutex, MutexGuard, OnceLock},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// A lock that goes on after a thread died with it: the service must answer the remote in any case.
pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
/// Milliseconds since the service started.
pub fn now() -> f64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.
}
pub fn unix_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}
/// Seconds since the TV started, also those it slept.
pub fn uptime() -> f64 {
    std::fs::read_to_string("/proc/uptime").ok().and_then(|t| t.split(' ').next()?.parse().ok()).unwrap_or(-1.)
}
/// Year, month, day of a day number since 1970 (H. Hinnant's civil_from_days).
pub fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = ((doy - (153 * mp + 2) / 5 + 1) as u32, if mp < 10 { mp + 3 } else { mp - 9 } as u32);
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}
pub fn iso(ms: i64) -> String {
    let (y, m, d) = civil(ms.div_euclid(86_400_000));
    let t = ms.rem_euclid(86_400_000);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{:03}Z", t / 3_600_000, t / 60_000 % 60, t / 1000 % 60, t % 1000)
}

/* /tmp/aurorad.log goes with every restart of the TV. Lines about the network, power, SSH, the screensaver and the players are
   also kept in logs/aurorad.log: two files of 256 KB at most. */
const KEEP: &[&str] = &["network:", "LAN:", "Wi-Fi", "Plex LAN route", "Plex route", "Plex server is at", "launcher start", "power:", "SSH", "Homebrew SSH",
    "Restarting unresponsive", "Restored the configured", "listening on", "paused ", "nothing plays", "no screensaver", "idle ", "screensaver",
    "closing LG screensaver", "PC player", "memory low", "front:", "nothing in front", "Scarlet opened", "TV power-off", "sleep timer", "picture mode"];
pub fn log(text: impl AsRef<str>) {
    let text = text.as_ref().trim_end();
    let line = format!("{} [scarletd] {text}\n", iso(unix_ms()));
    let _ = std::io::stdout().write_all(line.as_bytes());
    if !KEEP.iter().any(|k| text.starts_with(k)) {
        return;
    }
    static KEPT: Mutex<u32> = Mutex::new(0);
    let mut count = lock(&KEPT);
    let folder = crate::store::base().join("logs");
    let file = folder.join("aurorad.log");
    if *count % 50 == 0 {
        let _ = std::fs::create_dir_all(&folder);
        if std::fs::metadata(&file).is_ok_and(|m| m.len() > 256 << 10) {
            let _ = std::fs::rename(&file, folder.join("aurorad.log.1"));
        }
    }
    *count += 1;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
        let _ = f.write_all(line.as_bytes());
    }
}
#[macro_export]
macro_rules! log {
    ($($t:tt)*) => { $crate::base::log(format!($($t)*)) };
}

/// Work beside everything else. Its own thread, with a small stack.
pub fn spawn(f: impl FnOnce() + Send + 'static) {
    let _ = std::thread::Builder::new().stack_size(512 << 10).spawn(f);
}
pub fn sleep(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms))
}

type Work = Box<dyn FnOnce() + Send>;
#[derive(Default)]
struct Timers {
    due: BTreeMap<(Instant2, u64), Work>,
    when: std::collections::HashMap<u64, Instant2>,
}
type Instant2 = u64;
static TIMERS: Mutex<Option<Timers>> = Mutex::new(None);
static RING: Condvar = Condvar::new();
/// Runs `f` on a thread of its own after so many milliseconds, unless it is cancelled before. The clock stands still while the TV sleeps.
pub fn after(ms: u64, f: impl FnOnce() + Send + 'static) -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| spawn(tick));
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let at = (now() * 1000.) as u64 + ms * 1000;
    let mut t = lock(&TIMERS);
    let t = t.get_or_insert_with(Timers::default);
    t.due.insert((at, id), Box::new(f));
    t.when.insert(id, at);
    RING.notify_one();
    id
}
pub fn cancel(id: u64) {
    if let Some(t) = lock(&TIMERS).as_mut() {
        if let Some(at) = t.when.remove(&id) {
            t.due.remove(&(at, id));
        }
    }
}
fn tick() {
    let mut guard = lock(&TIMERS);
    loop {
        let t = guard.get_or_insert_with(Timers::default);
        let time = (now() * 1000.) as u64;
        match t.due.keys().next().copied() {
            Some(key) if key.0 <= time => {
                t.when.remove(&key.1);
                if let Some(work) = t.due.remove(&key) {
                    drop(guard);
                    spawn(work);
                    guard = lock(&TIMERS);
                }
            }
            Some(key) => guard = RING.wait_timeout(guard, Duration::from_micros(key.0 - time)).map_or_else(|e| e.into_inner().0, |r| r.0),
            None => guard = RING.wait(guard).unwrap_or_else(|e| e.into_inner()),
        }
    }
}
/// Again and again, each time so long after the last run ended.
pub fn every(ms: u64, f: impl Fn() + Send + 'static) {
    spawn(move || loop {
        sleep(ms);
        f()
    })
}

pub struct Ran {
    pub ok: bool,
    pub out: String,
    pub err: String,
}
/// Starts a program that runs on beside this one, and says when it has ended. A program can ask to end with its parent (PR_SET_PDEATHSIG), and
/// Linux takes the thread that started it for the parent, not this whole program: started by the thread of a button, Scarlet's panel was
/// killed as soon as that press was answered, at every press (2026-12-25). So the thread that starts it here lives until it ends.
pub fn child(mut command: Command, end: impl FnOnce(u32, String) + Send + 'static) -> Option<u32> {
    let (tx, rx) = std::sync::mpsc::channel();
    spawn(move || match command.spawn() {
        Ok(mut c) => {
            let pid = c.id();
            let _ = tx.send(pid);
            let status = c.wait().map_or_else(|e| e.to_string(), |s| s.to_string());
            end(pid, status)
        }
        Err(e) => log!("could not start {}: {e}", command.get_program().to_string_lossy()),
    });
    // It says its number or gives up: there is no third way.
    rx.recv().ok()
}
/// A program and what it said. It is ended when it takes too long.
pub fn run(program: &str, args: &[&str], ms: u64) -> Ran {
    let failed = |why: String| Ran { ok: false, out: String::new(), err: why };
    let mut child = match Command::new(program).args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn() {
        Ok(c) => c,
        Err(e) => return failed(format!("{program}: {e}")),
    };
    let read = |mut from: Box<dyn Read + Send>| {
        let (tx, rx) = std::sync::mpsc::channel();
        spawn(move || {
            let mut b = vec![];
            let _ = from.by_ref().take(8 << 20).read_to_end(&mut b);
            let _ = tx.send(b);
        });
        rx
    };
    let (out, err) = (read(Box::new(child.stdout.take().unwrap())), read(Box::new(child.stderr.take().unwrap())));
    let end = Instant::now() + Duration::from_millis(ms);
    // The output ends with the program, or with one it started that still holds it.
    let first = out.recv_timeout(Duration::from_millis(ms));
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Some(s),
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(3)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    let text = |b: Vec<u8>| String::from_utf8_lossy(&b).into_owned();
    Ran {
        ok: status.is_some_and(|s| s.success()),
        out: text(first.unwrap_or_default()),
        err: if status.is_none() { "timeout".into() } else { text(err.recv_timeout(Duration::from_millis(200)).unwrap_or_default()) },
    }
}
pub fn random(bytes: usize) -> String {
    let mut b = vec![0; bytes];
    if std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)).is_err() {
        // Without random numbers there is no safe token.
        std::process::abort()
    }
    hex(&b)
}
pub fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}
pub fn sha256(b: &[u8]) -> String {
    use sha2::Digest;
    hex(&sha2::Sha256::digest(b))
}
/// The same time for every wrong secret of the right length.
pub fn same_secret(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |d, (a, b)| d | (a ^ b)) == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_child_outlives_the_thread_that_asked_for_it() {
        use std::os::unix::process::CommandExt;
        let (tx, rx) = std::sync::mpsc::channel();
        let pid = std::thread::spawn(move || {
            let mut c = Command::new("sleep");
            c.arg("30");
            unsafe {
                c.pre_exec(|| {
                    libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
                    Ok(())
                });
            }
            child(c, move |_, status| drop(tx.send(status))).unwrap()
        })
        .join()
        .unwrap();
        assert!(rx.recv_timeout(Duration::from_millis(400)).is_err(), "it still runs after that thread has ended");
        unsafe { libc::kill(pid as i32, libc::SIGTERM) };
        assert!(rx.recv_timeout(Duration::from_secs(2)).unwrap().contains("signal"));
    }
    #[test]
    fn dates_and_timers() {
        assert_eq!(iso(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(iso(1_798_101_550_123), "2026-12-24T08:39:10.123Z");
        assert_eq!(civil(-1), (1969, 12, 31));
        let (tx, rx) = std::sync::mpsc::channel();
        let (a, b) = (tx.clone(), tx.clone());
        after(60, move || a.send(2).unwrap());
        after(20, move || b.send(1).unwrap());
        cancel(after(10, move || tx.send(0).unwrap()));
        assert_eq!(rx.recv_timeout(Duration::from_secs(2)), Ok(1));
        assert_eq!(rx.recv_timeout(Duration::from_secs(2)), Ok(2));
        assert!(rx.recv_timeout(Duration::from_millis(50)).is_err());
    }
    #[test]
    fn programs_are_read_and_ended() {
        let r = run("/bin/sh", &["-c", "echo yes; echo no >&2"], 2000);
        assert!(r.ok && r.out == "yes\n" && r.err == "no\n");
        let t = Instant::now();
        assert!(!run("/bin/sh", &["-c", "exec sleep 5"], 200).ok && t.elapsed() < Duration::from_secs(2));
        assert!(!run("/nowhere", &[], 100).ok);
        assert_eq!(random(8).len(), 16);
        assert!(same_secret("ab", "ab") && !same_secret("ab", "ac") && !same_secret("a", "ab"));
        assert_eq!(&sha256(b"abc")[..8], "ba7816bf");
    }
}
/// SHA-1, only for the names of kept files: older versions of this service named them so.
pub fn sha1(data: &[u8]) -> String {
    let mut h: [u32; 5] = [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476, 0xc3d2_e1f0];
    let mut m = data.to_vec();
    m.push(0x80);
    while m.len() % 64 != 56 {
        m.push(0)
    }
    m.extend_from_slice(&(data.len() as u64 * 8).to_be_bytes());
    for block in m.chunks_exact(64) {
        let mut w = [0u32; 80];
        for (i, b) in block.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([b[0], b[1], b[2], b[3]])
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1)
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, w) in w.iter().enumerate() {
            let (f, k) = match i / 20 {
                0 => (b & c | !b & d, 0x5a82_7999),
                1 => (b ^ c ^ d, 0x6ed9_eba1),
                2 => (b & c | b & d | c & d, 0x8f1b_bcdc),
                _ => (b ^ c ^ d, 0xca62_c1d6u32),
            };
            let t = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*w);
            (e, d, c, b, a) = (d, c, b.rotate_left(30), a, t)
        }
        for (h, v) in h.iter_mut().zip([a, b, c, d, e]) {
            *h = h.wrapping_add(v)
        }
    }
    h.iter().map(|v| format!("{v:08x}")).collect()
}
