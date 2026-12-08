// cargo-gb collects supplementary linker scripts from build-script outputs.
fn main() {
    if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("sm83")
        && std::env::var_os("CARGO_FEATURE_NATIVE_SM83").is_some()
    {
        let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
        std::fs::write(out.join("rgb-vm.ld"), include_str!("rgb-vm.ld")).unwrap();
    }
    println!("cargo:rerun-if-changed=rgb-vm.ld");
}
