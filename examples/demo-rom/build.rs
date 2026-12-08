use std::{env, process::Command};

fn main() {
    println!("cargo:rustc-check-cfg=cfg(room_replay)");
    println!("cargo:rerun-if-env-changed=RGB_REPLAY_STATE");
    if env::var("RGB_REPLAY_STATE").as_deref() == Ok("1") {
        println!("cargo:rustc-cfg=room_replay");
    }
    println!("cargo:rustc-check-cfg=cfg(pilot_full_reset)");
    println!("cargo:rerun-if-env-changed=RGB_PILOT_FULL_RESET");
    if env::var("RGB_PILOT_FULL_RESET").as_deref() == Ok("1") {
        println!("cargo:rustc-cfg=pilot_full_reset");
    }
    println!("cargo:rerun-if-changed=../../demo/room.json");
    println!("cargo:rerun-if-changed=../../tools/room-assets.py");
    let result = Command::new("python3")
        .arg("../../tools/room-assets.py")
        .arg(env::var_os("OUT_DIR").unwrap())
        .status()
        .expect("run the room asset compiler");
    assert!(result.success(), "room asset compilation failed");
}
