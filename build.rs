fn main() {
    println!("cargo:rerun-if-changed=packaging/aircue.rc");
    println!("cargo:rerun-if-changed=assets/aircue.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu")
    {
        let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("aircue-icon.o");
        let status = std::process::Command::new("x86_64-w64-mingw32-windres")
            .args(["packaging/aircue.rc", "-O", "coff", "-o"])
            .arg(&out)
            .status();
        match status {
            Ok(s) if s.success() => {
                println!("cargo:rustc-link-arg-bins={}", out.display());
            }
            other => {
                println!("cargo:warning=Windows icon resource was not built: {other:?}");
            }
        }
    }
}
