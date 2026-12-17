//! webOS SDK libc predates getauxval. Read the calling process's native word
//! pairs so Rust's thread stack setup sees the actual AT_MINSIGSTKSZ value.
#[cfg(target_arch = "arm")]
#[no_mangle]
pub unsafe extern "C" fn getauxval(key: usize) -> usize {
    let fd = libc::open(
        b"/proc/self/auxv\0".as_ptr().cast(),
        libc::O_RDONLY | libc::O_CLOEXEC,
    );
    if fd >= 0 {
        let mut entry = [0usize; 2];
        let n = std::mem::size_of_val(&entry);
        while libc::read(fd, entry.as_mut_ptr().cast(), n) == n as isize && entry[0] != 0 {
            if entry[0] == key {
                libc::close(fd);
                return entry[1];
            }
        }
        libc::close(fd);
    }
    *libc::__errno_location() = libc::ENOENT;
    0
}
