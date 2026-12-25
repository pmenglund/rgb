//! rgb.toml is authoritative. Keep the Cargo and cargo-gb inputs usable directly.
#[path = "identity.rs"]
mod identity;

use rgb_rom::{digest, pretty, replace, Result};
use serde_json::json;
use std::{
    fs,
    path::{Path, PathBuf},
};
use toml_edit::Document;

pub struct Project {
    name: String,
    title: String,
    output: String,
    flag: &'static str,
    sha256: String,
}

impl Project {
    pub fn read() -> Result<Self> {
        let text = fs::read_to_string("rgb.toml")?;
        if text.len() > 65536 {
            return Err("rgb.toml exceeds 64 KiB".into());
        }
        let doc = Document::parse(text.as_str())?;
        let game = doc
            .get("game")
            .and_then(|g| g.as_table())
            .ok_or("rgb.toml needs a [game] section")?;
        if doc.len() != 1
            || game
                .iter()
                .any(|(k, _)| !matches!(k, "name" | "output" | "title" | "target"))
        {
            return Err(
                "unknown rgb.toml setting, expected game.name, title, output and target".into(),
            );
        }
        let field = |k: &str| -> Result<&str> {
            game.get(k)
                .and_then(|v| v.as_str())
                .ok_or_else(|| format!("rgb.toml needs a string for game.{k}").into())
        };
        let name = field("name")?;
        let output = field("output")?;
        for (key, slug) in [("name", name), ("output", output)] {
            identity::validate(key, slug).map_err(|err| format!("game.{key}: {err}"))?;
        }
        let title = field("title")?;
        if title.trim().is_empty()
            || title.len() > 15
            || !title.bytes().all(|b| (32..=126).contains(&b))
        {
            return Err("game.title must contain 1..15 printable ASCII characters".into());
        }
        let flag = match field("target")? {
            "dmg" => "None",
            "hybrid" => "Hybrid",
            "cgb" => "CgbOnly",
            _ => return Err("game.target must be dmg, hybrid or cgb".into()),
        };
        Ok(Self {
            name: name.into(),
            title: title.into(),
            output: output.into(),
            flag,
            sha256: digest(text.as_bytes()),
        })
    }

    fn ext(&self) -> &'static str {
        if self.flag == "None" {
            "gb"
        } else {
            "gbc"
        }
    }

    fn rom(&self) -> PathBuf {
        Path::new("target").join(format!("{}.{}", self.name, self.ext()))
    }

    pub fn configure(&self) -> Result<()> {
        let cargo = Path::new("Cargo.toml");
        let header = Path::new("header.toml");
        let original = fs::read_to_string(cargo)?;
        let contents = fs::read_to_string(header)?;
        // Change just the value spans, preserving comments and other settings.
        let mut manifest = original.clone();
        let mut settings = contents.clone();
        let doc = Document::parse(original.as_str())?;
        let name = doc
            .get("package")
            .and_then(|p| p.get("name"))
            .ok_or("missing Cargo package name")?;
        if name.as_str() != Some(&self.name) {
            manifest.replace_range(
                name.span().ok_or("missing package name span")?,
                &json!(self.name).to_string(),
            );
        }
        for (key, value) in [("title", self.title.as_str()), ("cgb_flag", self.flag)] {
            let doc = Document::parse(settings.as_str())?;
            let item = doc
                .get(key)
                .ok_or_else(|| format!("missing {key} in header.toml"))?;
            if item.as_str() != Some(value) {
                settings.replace_range(
                    item.span().ok_or("missing header span")?,
                    &json!(value).to_string(),
                );
            }
        }
        if original != manifest {
            replace(cargo, manifest.as_bytes())?;
        }
        if contents != settings {
            replace(header, settings.as_bytes())?;
        }
        println!("{}", self.rom().display());
        Ok(())
    }

    pub fn publish(&self, rom: &Path, data: &[u8]) -> Result<PathBuf> {
        let mut expected = [0u8; 16];
        expected[..self.title.len()].copy_from_slice(self.title.as_bytes());
        expected[15] = match self.flag {
            "None" => 0,
            "Hybrid" => 0x80,
            _ => 0xc0,
        };
        if rom != self.rom() || data[0x134..0x144] != expected {
            return Err("ROM does not match rgb.toml, rebuild the project".into());
        }
        let folder = Path::new("target/cartridge");
        if Path::new("target").is_symlink() || folder.is_symlink() {
            return Err("refusing symlinked cartridge directory".into());
        }
        fs::create_dir_all(folder)?;
        let filename = format!("{}.{}", self.output, self.ext());
        let dest = folder.join(&filename);
        let receipt =
            json!({"file":filename,"rom_sha256":digest(data),"project_sha256":self.sha256});
        replace(&dest, data)?;
        replace(&folder.join("build.json"), pretty(&receipt)?.as_bytes())?;
        Ok(dest)
    }
}
