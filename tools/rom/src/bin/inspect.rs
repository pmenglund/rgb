#[path = "../assets.rs"]
mod assets;
#[path = "../project.rs"]
mod project;
use rgb_rom::studio;

use rgb_rom::{bind, compiled, digest, global_sum, header_sum, pretty, replace, run, Result};
use std::{env, fs, path::PathBuf, process::Command};

fn main() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let first = args.next().ok_or("missing ROM")?;
    if first == "--pixels" {
        use std::io::Write;
        let path = PathBuf::from(args.next().ok_or("missing reference PNG")?);
        std::io::stdout().write_all(&assets::screenshot(&path)?)?;
        return Ok(());
    }
    if first == "--check-studio" {
        use std::io::Read;
        let mut data = Vec::new();
        std::io::stdin().take(131073).read_to_end(&mut data)?;
        if data.len() > 131072 {
            return Err("studio document too large".into());
        }
        studio::compile(&data)?;
        return Ok(());
    }
    if first == "--configure" {
        let project = project::Project::read()?;
        assets::compile(std::path::Path::new("assets"))?;
        return project.configure();
    }
    let release = first == "--release";
    let named = first == "--named";
    let rom = PathBuf::from(if release || named {
        args.next().ok_or("missing ROM")?
    } else {
        first
    });
    if args.next().is_some() {
        return Err("unexpected argument".into());
    }
    let llvm = match env::var_os("RGB_LLVM_BIN").filter(|v| !v.is_empty()) {
        Some(value) => PathBuf::from(value),
        None => PathBuf::from(run(Command::new("rustc").args(["--print", "sysroot"]))?.trim())
            .join("../llvm/bin"),
    };
    let listing = run(Command::new(llvm.join("llvm-nm"))
        .args(["--defined-only", "--print-size"])
        .arg(rom.with_extension("elf")))?;
    let data = fs::read(&rom)?;
    let target = rom.parent().ok_or("missing target directory")?;
    if release {
        if listing.contains("RGB_INSPECT")
            || data.len() < 32768
            || data[0x148] > 7
            || data.len() != 32768 << data[0x148]
            || (data.len() > 32768 && data[0x147] != 0x1b)
            || header_sum(&data) != data[0x14d]
            || global_sum(&data) != data[0x14e..0x150]
        {
            return Err("expected a production starter cartridge with valid checksums".into());
        }
        let path = if fs::read_to_string(".rgb-project")? == "rgb-starter-v2\n" {
            project::Project::read()?.publish(&rom, &data)?
        } else {
            let path = target.join("cartridge.gb");
            replace(&path, &data)?;
            path
        };
        println!("Built {} ({})", path.display(), digest(&data));
    } else {
        let mut layout = if named {
            bind(
                &listing,
                serde_json::from_slice(&fs::read("inspect-fields.json")?)?,
                2,
            )?
        } else {
            compiled(&listing, &data)?
        };
        layout["rom_sha256"] = digest(&data).into();
        let dir = target.join("inspection");
        fs::create_dir_all(&dir)?;
        let dest = dir.join(rom.file_name().ok_or("missing file name")?);
        replace(&dest, &data)?;
        replace(
            &dest.with_extension("inspect.json"),
            pretty(&layout)?.as_bytes(),
        )?;
        println!("{}", dest.display());
    }
    Ok(())
}
