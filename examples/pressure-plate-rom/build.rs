use std::{env, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=../../demo/room.json");
    println!("cargo:rerun-if-changed=../../tools/room-assets.py");
    let status = Command::new("python3")
        .arg("../../tools/room-assets.py")
        .arg(env::var_os("OUT_DIR").unwrap())
        .status()
        .expect("run the room asset compiler");
    assert!(status.success(), "room asset compilation failed");
}
