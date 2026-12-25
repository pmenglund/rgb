//! Offline host tools for the SM83 build. No dependency enters the game workspace.
mod arcade;
mod art;
mod menu;
mod patterns;
mod publish;
mod raven;
mod room;

use rgb_rom::{digest, global_sum, header_sum, pretty, replace, run, Result};
use serde_json::{json, Value};
use std::{collections::BTreeMap, env, fs, path::Path, process::Command};

type Ranges = BTreeMap<String, [usize; 2]>;

fn sections(llvm: &Path, elf: &Path) -> Result<Ranges> {
    let output = run(Command::new(llvm.join("llvm-size")).arg("-A").arg(elf))?;
    let mut ranges = Ranges::new();
    for line in output.lines() {
        if let [name, size, addr] = line.split_whitespace().collect::<Vec<_>>()[..] {
            if let (Ok(a), Ok(s)) = (addr.parse::<u32>(), size.parse::<u32>()) {
                ranges.insert(name.to_owned(), [a as usize, s as usize]);
            }
        }
    }
    Ok(ranges)
}

fn range(map: &Ranges, name: &str) -> Result<[usize; 2]> {
    map.get(name)
        .copied()
        .ok_or_else(|| format!("missing {name}").into())
}

fn flat(path: &Path, color: bool) -> Result<Vec<u8>> {
    let data = fs::read(path)?;
    if data.len() != 32768
        || data[0x147..0x14a] != [0x19, 0, 0]
        || (color && data[0x143] != 0xc0)
        || header_sum(&data) != data[0x14d]
    {
        return Err("unexpected cargo-gb cartridge layout".into());
    }
    Ok(data)
}

fn checksums(data: &mut [u8]) {
    data[0x14d] = header_sum(data);
    let sum = global_sum(data);
    data[0x14e..0x150].copy_from_slice(&sum);
}

fn manifest(path: &Path, mut value: Value) -> Result<()> {
    value.sort_all_objects();
    replace(path, pretty(&value)?.as_bytes())
}

fn demo(source: &Path, llvm: &Path, out: &Path) -> Result<()> {
    let mut rom = flat(&source.join("lantern-room.gb"), false)?;
    rom.resize(131072, 0xff);
    rom[0x148] = 2;
    checksums(&mut rom);
    let elf = source.join("lantern-room.elf");
    let listing = run(Command::new(llvm.join("llvm-nm"))
        .args(["-n", "--defined-only"])
        .arg(&elf))?;
    let mut symbols = BTreeMap::new();
    for line in listing.lines() {
        if let [address, _, name @ ("_ROOM_SCRIPT" | "_ROOM_STATE")] =
            line.split_whitespace().collect::<Vec<_>>()[..]
        {
            if symbols
                .insert(name, usize::from_str_radix(address, 16)?)
                .is_some()
            {
                return Err("duplicate room symbol".into());
            }
        }
    }
    if !symbols.contains_key("_ROOM_SCRIPT")
        || symbols.contains_key("_ROOM_STATE")
            != (env::var("RGB_REPLAY_STATE").as_deref() == Ok("1"))
    {
        return Err("unexpected room symbols for the requested build".into());
    }
    let layout = json!({"state":symbols.get("_ROOM_STATE"),"script":symbols["_ROOM_SCRIPT"],"sections":sections(llvm,&elf)?,"rom_sha256":digest(&rom)});
    fs::create_dir_all(out)?;
    replace(&out.join("lantern-room.gb"), &rom)?;
    replace(&out.join("lantern-room.elf"), &fs::read(elf)?)?;
    manifest(&out.join("layout.json"), layout)
}

fn main() -> Result<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let paths: Vec<_> = args.iter().skip(1).map(Path::new).collect();
    match (args.first().and_then(|s| s.to_str()), paths.as_slice()) {
        (Some("room"), [spec, out]) => room::build(spec, out),
        (Some("demo"), [src, llvm, out]) => demo(src, llvm, out),
        (Some("raven"), [out, llvm]) => raven::pack(out, llvm),
        (Some("prepare"), [work]) => arcade::prepare(work),
        (Some("pack"), [work, llvm, out]) => arcade::pack(work, llvm, out),
        _ => Err("expected room, demo, raven, prepare or pack and input/output paths".into()),
    }
}
