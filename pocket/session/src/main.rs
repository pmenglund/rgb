//! Offline check for the two immutable RP00 production fixtures.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{env, fmt::Write, fs, io::Read, path::Path, process::ExitCode};

const PRODUCTION: &str = include_str!("../../../compatibility/rgb-pocket/production.json");

#[derive(Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u32,
    build_revision: String,
    roms: [Rom; 2],
}

#[derive(Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Rom {
    role: String,
    source: String,
    file: String,
    bytes: u64,
    sha256: String,
    // Production builds have no descriptor. An explicit null is required.
    descriptor_sha256: (),
}

fn read(path: &Path, limit: u64) -> Result<Vec<u8>, String> {
    let load = || -> std::io::Result<_> {
        if !path.symlink_metadata()?.is_file() {
            return Err(std::io::Error::other("expected a regular file"));
        }
        let mut data = Vec::new();
        fs::File::open(path)?
            .take(limit + 1)
            .read_to_end(&mut data)?;
        if data.len() as u64 > limit {
            return Err(std::io::Error::other("file exceeds size limit"));
        }
        Ok(data)
    };
    load().map_err(|e| format!("{}: {e}", path.display()))
}

fn validate(dir: &Path) -> Result<Manifest, String> {
    let expected: Manifest = serde_json::from_str(PRODUCTION).expect("reviewed fixture manifest");
    let bytes = read(&dir.join("manifest.json"), 16 * 1024)?;
    let manifest: Manifest =
        serde_json::from_slice(&bytes).map_err(|e| format!("manifest.json: {e}"))?;
    if manifest.version != expected.version || manifest.build_revision != expected.build_revision {
        return Err("unsupported manifest version or production build revision".into());
    }
    // Only paths from the compiled-in production record may reach the filesystem.
    for rom in &expected.roms {
        if !manifest.roms.contains(rom) {
            return Err(format!(
                "missing or mismatched production record for {}",
                rom.role
            ));
        }
        let bytes = read(&dir.join(&rom.file), rom.bytes)?;
        if bytes.len() as u64 != rom.bytes {
            return Err(format!("{} expected {} bytes", rom.role, rom.bytes));
        }
        let mut actual = String::with_capacity(64);
        for byte in Sha256::digest(&bytes) {
            write!(actual, "{byte:02x}").unwrap();
        }
        if actual != rom.sha256 {
            return Err(format!(
                "{} SHA-256 mismatch: expected {}, got {actual}",
                rom.role, rom.sha256
            ));
        }
        rgb_emulator::Machine::load(bytes, rgb_emulator::DMG_ENTRY)
            .map_err(|error| format!("{}: {error}", rom.role))?;
    }
    Ok(manifest)
}

fn main() -> ExitCode {
    let Some(dir) = env::args_os().nth(1) else {
        eprintln!("supply the directory prepared by sh tools/pocket/fixtures.sh");
        return ExitCode::FAILURE;
    };
    match validate(Path::new(&dir)) {
        Ok(manifest) => {
            println!("{}", serde_json::to_string_pretty(&manifest).unwrap());
            ExitCode::SUCCESS
        }
        Err(reason) => {
            eprintln!(
                "Pocket fixtures: {reason}. Check RGB_POCKET_FIXTURES or run sh tools/pocket/fixtures.sh"
            );
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn production_requires_explicit_descriptor_absence() {
        let mut manifest: serde_json::Value = serde_json::from_str(PRODUCTION).unwrap();
        let rom = &mut manifest["roms"][0];
        rom.as_object_mut().unwrap().remove("descriptor_sha256");
        assert!(serde_json::from_value::<Rom>(rom.clone()).is_err());
        rom["descriptor_sha256"] = "unexpected".into();
        assert!(serde_json::from_value::<Rom>(rom.clone()).is_err());
    }

    #[test]
    fn encode_lossless_screen() {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, 160, 144);
        encoder.set_color(png::ColorType::Rgb);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&[0; 160 * 144 * 3])
            .unwrap();
        let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
            .read_info()
            .unwrap();
        let mut screen = vec![255; reader.output_buffer_size().unwrap()];
        reader.next_frame(&mut screen).unwrap();
        assert_eq!(screen, vec![0; 160 * 144 * 3]);
    }

    #[test]
    fn serialize_server_config() {
        let info = serde_json::to_value(rmcp::model::ServerConfig::default()).unwrap();
        assert!(info["protocolVersion"].is_string());
    }
}
