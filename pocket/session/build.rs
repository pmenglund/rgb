// A portable digest of the inputs shared by headless and console builds.
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
};

fn collect(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_dir() {
            collect(&entry.path(), files)
        } else if entry.file_type().unwrap().is_file() {
            files.push(entry.path())
        }
    }
}
fn main() {
    let mut files: Vec<_> = [
        "build.rs",
        "Cargo.toml",
        "../Cargo.toml",
        "../Cargo.lock",
        "../rust-toolchain.toml",
        "../../Cargo.toml",
        "../../Cargo.lock",
        "../../crates/rgb-emulator/Cargo.toml",
        "../../reference/rgb-pocket.json",
    ]
    .map(PathBuf::from)
    .into();
    for dir in ["src", "../../crates/rgb-emulator/src"] {
        println!("cargo:rerun-if-changed={dir}");
        collect(Path::new(dir), &mut files);
    }
    files.sort();
    let mut hash = Sha256::new();
    for path in files {
        println!("cargo:rerun-if-changed={}", path.display());
        let bytes = fs::read(&path).unwrap();
        hash.update(path.to_str().unwrap());
        hash.update((bytes.len() as u64).to_le_bytes());
        hash.update(bytes);
    }
    let hash: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    println!("cargo:rustc-env=POCKET_REVISION={hash}");
}
