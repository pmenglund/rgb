//! Stage one linked program, check the SM83 ABI and publish one MBC5 cartridge.
use super::*;
use crate::publish::{install, DESCRIPTOR, ELF, ROM};
use rgb_rom::bind;

const GAMES: [(&str, &str); 3] = [
    ("lost-raven", "THE LOST RAVEN"),
    ("pressure-plate", "PRESSURE PLATE"),
    ("lantern-room", "LANTERN ROOM"),
];
// MC01 reviewed the complete position-independent transfer routine, including
// the bank-1 restore. LR01 independently pinned banks 2..31, including gaps.
const TRANSFER: &str = "e2146c934fbf30d9c0c1e797106123404be1b3445eba2ae7eb1159b1a1a1e04c";
const ART: &str = "83c548260f0d1dc624f3b79a532c6016096d5e4a97ce669507d1e1f2d3fd76db";
const CART: &str = "examples/multicart-rom";
const SIZE: usize = 512 * 1024;
const OAM: usize = 0xc800;

struct Profile {
    games: Vec<String>,
    inspect: bool,
    save: bool,
    missed_door: bool,
}

impl Profile {
    fn read() -> Result<Self> {
        let ids = env::var("RGB_MULTICART_GAMES")?;
        let mut games = vec![];
        for id in ids.split(',') {
            if !GAMES.iter().any(|g| g.0 == id) || games.iter().any(|g| g == id) {
                return Err("expected distinct RGB game IDs".into());
            }
            games.push(id.to_owned());
        }
        if games.len() < 2 {
            return Err("choose two or three games".into());
        }
        let flag = |key| -> Result<bool> {
            match env::var(key).unwrap_or_default().as_str() {
                "0" | "" => Ok(false),
                "1" => Ok(true),
                _ => Err(format!("invalid {key}").into()),
            }
        };
        let inspect = flag("RGB_MULTICART_INSPECT")?;
        let save = flag("RGB_MULTICART_SAVE")?;
        let missed_door = flag("RGB_ARCADE_TEST_MISSED_DOOR")?;
        if missed_door && !inspect {
            return Err("door mutation requires inspection".into());
        }
        Ok(Self {
            games,
            inspect,
            save,
            missed_door,
        })
    }
    fn includes(&self, id: &str) -> bool {
        self.games.iter().any(|g| g == id)
    }
}

fn copy_tree(src: &Path, dest: &Path) -> Result<()> {
    fs::create_dir_all(dest)?;
    for file in fs::read_dir(src)? {
        let file = file?;
        let path = dest.join(file.file_name());
        let kind = file.file_type()?;
        if kind.is_dir() {
            copy_tree(&file.path(), &path)?;
        } else if kind.is_file() {
            fs::copy(file.path(), path)?;
        } else {
            return Err(format!("unexpected source {}", file.path().display()).into());
        }
    }
    Ok(())
}

pub fn prepare(work: &Path) -> Result<()> {
    let profile = Profile::read()?;
    for name in [
        "rgb-target",
        "rgb-hal",
        "rgb-vm",
        "rgb-arcade",
        "rgb-inspect",
    ] {
        let src = Path::new("crates").join(name);
        let dst = work.join(&src);
        copy_tree(&src.join("src"), &dst.join("src"))?;
        let toml = fs::read_to_string(src.join("Cargo.toml"))?
            .replace("[package]", "[package]\nbuild = false");
        fs::write(dst.join("Cargo.toml"), toml)?;
    }
    for name in [
        "demo-rom",
        "lost-raven-rom",
        "pressure-plate-rom",
        "multicart-rom",
    ] {
        let src = Path::new("examples").join(name);
        let dst = work.join(&src);
        copy_tree(&src.join("src"), &dst.join("src"))?;
        for f in ["header.toml", "build.rs", "inspect-fields.json"] {
            if src.join(f).try_exists()? {
                fs::copy(src.join(f), dst.join(f))?;
            }
        }
        let manifest = fs::read_to_string(src.join("Cargo.toml"))?;
        let (package, settings) = manifest
            .split_once("[workspace]")
            .ok_or("expected standalone workspace")?;
        let toml = if src == Path::new(CART) {
            let workspace =
                "[workspace]\nresolver = \"2\"\nmembers = [\"crates/*\", \"examples/*\"]\n";
            fs::write(work.join("Cargo.toml"), format!("{workspace}{settings}"))?;
            package.replace("default = []", &format!("default = {:?}", profile.games))
        } else {
            package.replace("[\"staticlib\"]", "[\"rlib\"]").replace(
                "[dependencies]\n",
                "[dependencies]\nrgb-arcade = { path = \"../../crates/rgb-arcade\" }\n",
            )
        };
        fs::write(dst.join("Cargo.toml"), toml)?;
    }
    if profile.missed_door {
        let file = work.join("examples/pressure-plate-rom/src/lib.rs");
        let src = fs::read_to_string(&file)?;
        let site = "if was_open == room.door_open { 2 } else { 3 }";
        if src.matches(site).count() != 1 {
            return Err("missing redraw condition".into());
        }
        fs::write(
            file,
            src.replace(site, "if was_open == room.door_open { 2 } else { 2 }"),
        )?;
    }
    menu::draw(&work.join(CART))?;
    let assets = Path::new("examples/pressure-plate-rom/assets");
    copy_tree(assets, &work.join(assets))?;
    fs::create_dir_all(work.join("demo"))?;
    fs::copy("demo/room.json", work.join("demo/room.json"))?;
    fs::copy(Path::new(CART).join("Cargo.lock"), work.join("Cargo.lock"))?;
    Ok(())
}

fn symbols(listing: &str) -> Result<Ranges> {
    let mut map = Ranges::new();
    let suffixes = GAMES.map(|(id, _)| (id, format!("{}{}4main", id.len(), id.replace('-', "_"))));
    for line in listing.lines() {
        let parts = line.split_whitespace().collect::<Vec<_>>();
        let [a, s, _, name] = parts[..] else {
            continue;
        };
        let key = match name {
            "_GAMES" | "_transfer" | "_ROOM_SCRIPT" | "s__INITIALIZER" | "l__INITIALIZER" => name,
            _ => match suffixes.iter().find(|(_, suffix)| name.ends_with(suffix)) {
                Some((id, _)) => id,
                None => continue,
            },
        };
        let entry = [
            u32::from_str_radix(a, 16)? as usize,
            u32::from_str_radix(s, 16)? as usize,
        ];
        if map.insert(key.to_owned(), entry).is_some() {
            return Err(format!("duplicate {key}").into());
        }
    }
    Ok(map)
}

fn dispatch(profile: &Profile, names: &Ranges, rom: &[u8]) -> Result<()> {
    // repr(C) Game contains the label pointer and byte count, then the entry point.
    let [start, len] = range(names, "_GAMES")?;
    if len != 6 * profile.games.len()
        || start < 0x150
        || start + len > 0x8000
        || GAMES
            .iter()
            .any(|(id, _)| names.contains_key(*id) != profile.includes(id))
    {
        return Err("invalid menu table or linked games".into());
    }
    for (id, record) in profile
        .games
        .iter()
        .zip(rom[start..start + len].as_chunks::<6>().0)
    {
        let [offset, size, target] =
            [0, 2, 4].map(|i| u16::from_le_bytes([record[i], record[i + 1]]) as usize);
        let [addr, length] = range(names, id)?;
        let label = GAMES.iter().find(|g| g.0 == id).ok_or("unknown game")?.1;
        if target != addr
            || addr + length > 0x8000
            || offset + size > 0x8000
            || &rom[offset..offset + size] != label.as_bytes()
        {
            return Err(format!("incorrect menu dispatch for {id}").into());
        }
    }
    Ok(())
}

fn layout(profile: &Profile, sections: &Ranges, names: &Ranges, rom: &[u8]) -> Result<()> {
    let [start, length] = range(sections, ".text.rrt0")?;
    let [text, size] = range(sections, ".text")?;
    let init = range(names, "s__INITIALIZER")?[0];
    let data = range(sections, ".data")?[1];
    if start != 0x150
        || start + length > text.min(0x4000)
        || text + size > init
        || init + data > 0x8000
        || range(names, "l__INITIALIZER")?[0] != data
    {
        return Err("invalid program or initializer bounds".into());
    }
    dispatch(profile, names, rom)?;
    let mut end = 0xc000;
    for key in [".data", ".bss"] {
        let [addr, size] = range(sections, key)?;
        if addr < end || addr + size > OAM {
            return Err("static RAM overlaps scratch memory".into());
        }
        end = addr + size;
    }
    for (name, game) in [
        ("_ROOM_SCRIPT", "lantern-room"),
        ("_transfer", "lost-raven"),
    ] {
        if names.contains_key(name) != profile.includes(game) {
            return Err(format!("unexpected feature set for {name}").into());
        }
        let Some(&[addr, len]) = names.get(name) else {
            continue;
        };
        if addr < start || len == 0 || addr + len > text.min(0x4000) {
            return Err(format!("{name} outside fixed ROM").into());
        }
        let actual = &rom[addr..addr + len];
        if name == "_ROOM_SCRIPT" {
            if actual != room::script(&serde_json::from_slice(&fs::read("demo/room.json")?)?)? {
                return Err("linked Lantern script differs".into());
            }
        } else if digest(actual) != TRANSFER {
            return Err("unreviewed Raven transfer or missing bank restore".into());
        }
    }
    Ok(())
}

pub fn pack(work: &Path, llvm: &Path, out: &Path) -> Result<()> {
    let profile = Profile::read()?;
    let target = work.join(CART).join("target");
    let elf = target.join(ELF);
    let mut rom = flat(&target.join(ROM), true)?;
    let sections = sections(llvm, &elf)?;
    let listing = run(Command::new(llvm.join("llvm-nm"))
        .args(["-n", "-S"])
        .arg(&elf))?;
    let names = symbols(&listing)?;
    layout(&profile, &sections, &names, &rom)?;
    let mut inputs =
        json!({"flat":digest(&rom),"lock":digest(&fs::read(work.join("Cargo.lock"))?)});
    rom.resize(SIZE, 0xff);
    let mut views = vec![];
    if profile.includes("lost-raven") {
        raven::views(&mut rom, &work.join("export"))?;
        if digest(&rom[32768..]) != ART {
            return Err("Raven art or padding differs from standalone".into());
        }
        inputs["art"] = ART.into();
        for (i, view) in rom[32768..].as_chunks::<8192>().0.iter().enumerate() {
            views.push(json!({"offset":32768+i*8192,"sha256":digest(view)}));
        }
    } else if rom[32768..].iter().any(|&b| b != 0xff) {
        return Err("unexpected artwork".into());
    }
    if &rom[0x134..0x13e] != b"RGB ARCADE" {
        return Err("incorrect cartridge title".into());
    }
    rom[0x147..0x14a].copy_from_slice(if profile.save {
        &[0x1b, 4, 2]
    } else {
        &[0x19, 4, 0]
    });
    checksums(&mut rom);
    let pins: Value = serde_json::from_slice(&fs::read("reference/rust-target.json")?)?;
    let mut tools = json!({});
    for key in ["rust", "llvm", "rust_gb"] {
        tools[key] = pins[key]["commit"]
            .as_str()
            .ok_or("missing tool pin")?
            .into();
    }
    let elf = fs::read(elf)?;
    let mut record = json!({
        "games":profile.games,"inspect":profile.inspect,"save":profile.save,"inputs":inputs,
        "views":views,"sections":sections,"symbols":names,"tools":tools,
        "reserved":{"oam":[OAM,0xc8a0],"state":[0xc900,0xc912],"crest":[0xc920,0xc921],
            "panic":[0xc9ff,0xca00],"text":[0xca00,0xca14],"dma":[0xff80,0xff8a]},
        "bank_size":16384,"bytes":rom.len(),"rom_sha256":digest(&rom),"elf_sha256":digest(&elf),
        "header":{"cgb":rom[0x143],"mapper":rom[0x147],"size":rom[0x148],"ram":rom[0x149]}
    });
    if profile.inspect {
        let spec = fs::read(work.join(CART).join("inspect-fields.json"))?;
        let mut descriptor = bind(&listing, serde_json::from_slice(&spec)?, 2)?;
        let addr = descriptor["address"].as_u64().unwrap() as usize;
        let len = 1 + 2 * descriptor["slot_size"].as_u64().unwrap() as usize;
        if ![".data", ".bss"].iter().any(|&k| {
            let [a, s] = sections[k];
            a <= addr && addr + len <= a + s
        }) {
            return Err("inspection region falls outside static work RAM".into());
        }
        descriptor["rom_sha256"] = record["rom_sha256"].clone();
        let bytes = pretty(&descriptor)?;
        fs::write(work.join(DESCRIPTOR), &bytes)?;
        record["inspect_sha256"] = digest(bytes.as_bytes()).into();
    }
    fs::write(work.join(ELF), elf)?;
    fs::write(work.join(ROM), &rom)?;
    manifest(&work.join("manifest.json"), record)?;
    install(work, out, false)?;
    if let Some(launch) = env::var_os("RGB_MULTICART_LAUNCH_OUT").filter(|s| !s.is_empty()) {
        install(work, Path::new(&launch), true)?;
    }
    println!("{} {}", digest(&rom), out.join(ROM).display());
    Ok(())
}
