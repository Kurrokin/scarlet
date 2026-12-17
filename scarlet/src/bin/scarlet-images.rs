#[path = "../decode.rs"]
mod decode;
fn main() {
    #[cfg(target_arch = "aarch64")]
    {
        let _ = decode::serve(std::io::stdin().lock(), std::io::stdout().lock());
    }
}
