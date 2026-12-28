// SPDX-License-Identifier: MIT
// An isolated test double invoked under different names. It never starts RGB
// or opens a device.
use std::{env, fs, path::Path, process, thread, time::Duration};
fn main() {
    let args: Vec<_> = env::args().collect();
    let bin = Path::new(&args[0]);
    match bin.file_name().unwrap().to_str().unwrap() {
        "rustc" => {
            if args[1] == "--print" {
                println!("{}", bin.parent().unwrap().parent().unwrap().display());
            } else {
                println!("host: x86_64-unknown-linux-gnu");
                if bin.to_string_lossy().contains("stage1") {
                    println!("commit-hash: {}", env::var("TEST_PIN").unwrap());
                }
            }
        }
        "cargo" => {
            fs::create_dir_all("target/rgb-tools/debug").unwrap();
            // Reuse the same test double on every simulated build. Overwriting
            // a recently executed binary in place can invalidate it on macOS.
            let inspect = Path::new("target/rgb-tools/debug/inspect");
            if !inspect.exists() {
                fs::hard_link(env::current_exe().unwrap(), inspect).unwrap();
            }
        }
        "inspect" => println!("target/test.gb"),
        "cargo-gb" => {
            let source = fs::read_to_string("src/a").unwrap();
            if source == "fixture" {
                return;
            }
            if source == "bad" {
                fs::write("failed", "").unwrap();
                process::exit(1);
            }
            fs::write("target/test.gb", "test").unwrap();
        }
        "open" | "python" if env::var_os("TEST_LAUNCH").is_some() => {
            fs::write("player-args", args[1..].join("\n")).unwrap();
        }
        "python" => {
            fs::write("running", process::id().to_string()).unwrap();
            while !Path::new("quit").exists() {
                thread::sleep(Duration::from_millis(20))
            }
        }
        _ => panic!("unexpected test command"),
    }
}
