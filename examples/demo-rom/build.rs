use std::{env, process::Command};

fn main() {
    println!("cargo:rustc-check-cfg=cfg(room_replay)");
    println!("cargo:rerun-if-env-changed=RGB_REPLAY_STATE");
    if env::var("RGB_REPLAY_STATE").as_deref() == Ok("1") {
        println!("cargo:rustc-cfg=room_replay");
    }
    println!("cargo:rerun-if-changed=../../demo/room.json");
    println!("cargo:rerun-if-env-changed=RGB_ROM_TOOL");
    let mut command = match env::var_os("RGB_ROM_TOOL") {
        Some(tool) => {
            println!("cargo:rerun-if-changed={}", tool.to_string_lossy());
            Command::new(tool)
        }
        None => {
            // A direct cargo gb build in the full checkout.
            println!("cargo:rerun-if-changed=../../tools/rom/src");
            let mut sh = Command::new("sh");
            sh.arg("../../tools/rom-tool");
            sh
        }
    };
    let result = command
        .args(["room", "../../demo/room.json"])
        .arg(env::var_os("OUT_DIR").unwrap())
        .status()
        .expect("run the Rust room asset compiler");
    assert!(result.success(), "room asset compilation failed");
}
