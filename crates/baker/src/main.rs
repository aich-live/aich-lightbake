// The caller owns the job directory and encoding.
// Return errors before the caller assembles a bundle.
#![forbid(unsafe_code)]
fn main() -> lightbake_native::Result<()> {
    let dir = std::env::args_os().nth(1).ok_or("Expected job directory")?;
    if dir == "--version" {
        println!("lightbake-native {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    lightbake_native::bake(std::path::Path::new(&dir))
}
