"""Generate the writer and descriptor together in a disposable build tree."""
import json
from pathlib import Path
import re
import sys


def identifier(name):
    if not re.fullmatch(r"[a-zA-Z_][a-zA-Z_0-9]*", name):
        raise ValueError("invalid inspection name")
    return name


def generate(game, root):
    declaration = json.loads((game / "inspect-objects.json").read_text())
    layout = dict(version=2, symbol="_RGB_INSPECT_V2", game_update=dict(type="u16le", offset=0), objects=[])
    parameters = ["update: u16"]
    sources = {"update"}
    for param in declaration["parameters"]:
        name, ty = identifier(param["name"]), param["type"]
        if name in sources or not re.fullmatch(r"[a-zA-Z_][a-zA-Z_0-9]*(?:::[a-zA-Z_][a-zA-Z_0-9]*)*", ty):
            raise ValueError("invalid or duplicate publisher parameter")
        sources.add(name)
        parameters.append(f"{name}: {ty}")
    writes = ["lo", "hi"]
    names = set()
    for obj in declaration["objects"]:
        name = identifier(obj["name"])
        if name in names or not obj["fields"]:
            raise ValueError("duplicate or empty object")
        names.add(name)
        fields = []
        for field in obj["fields"]:
            key = identifier(field["name"])
            if any(old["name"] == key for old in fields):
                raise ValueError("duplicate field")
            source = field["source"]
            if not re.fullmatch(r"[A-Za-z_][A-Za-z_0-9]*(?:\.(?:[A-Za-z_][A-Za-z_0-9]*|[0-9]+))*", source):
                raise ValueError("expected a Rust variable or member")
            if source.split(".")[0] not in sources:
                raise ValueError("undeclared field source")
            kind = field["type"]
            fields.append(dict(name=key, type=kind, offset=len(writes)))
            if kind == "u8":
                writes.append(source)
            elif kind == "bool":
                writes.append(f"u8::from({source})")
            elif kind == "u16le":
                writes.extend(f"{source}.to_le_bytes()[{n}]" for n in range(2))
            else:
                raise ValueError("unsupported field type")
        layout["objects"].append(dict(name=name, fields=fields))
    if not names or len(writes) > 255:
        raise ValueError("empty publication or slot too large")
    layout["slot_size"] = len(writes)
    manifest = game / "Cargo.toml"
    lock = root / "Cargo.lock"
    manifest_text = manifest.read_text()
    if 'rgb-inspect' in manifest_text or 'name = "rgb-inspect"' in lock.read_text():
        raise ValueError("expected a fresh isolated build")
    relative = "crates" if game == root else "../../crates"
    manifest.write_text(manifest_text.replace("[dependencies]", f'[dependencies]\nrgb-inspect = {{ path = "{relative}/rgb-inspect" }}'))
    locked = lock.read_text()
    package = re.search(r'(?m)^name = "([a-zA-Z0-9_-]+)"$', manifest_text)
    if not package:
        raise ValueError("expected a named game package")
    # Cargo locks the optional bank dependency even for unbanked builds.
    # Older standalone starters lack both the declaration and the lock entry.
    bank = ' "gb-bank",\n' if re.search(r"(?m)^gb-bank\s*=", manifest_text) else ""
    marker = f'name = "{package[1]}"\nversion = "0.0.0"\ndependencies = [\n{bank} "gb-rt",\n "rgb-hal",'
    if locked.count(marker) != 1:
        raise ValueError("unexpected starter dependencies")
    locked = locked.replace(marker, marker + '\n "rgb-inspect",')
    lock.write_text(locked.replace('[[package]]\nname = "rgb-target"',
                                   '[[package]]\nname = "rgb-inspect"\nversion = "0.0.0"\n\n[[package]]\nname = "rgb-target"'))
    (game / "inspect-fields.json").write_text(json.dumps(layout, indent=2) + "\n")
    count = 1 + 2 * len(writes)
    (game / "src/inspection.rs").write_text(f"""#[no_mangle]
static mut RGB_INSPECT_V2: [u8; {count}] = [0; {count}];

pub fn publish({", ".join(parameters)}) {{
    let [lo, hi] = update.to_le_bytes();
    let bytes = [{", ".join(writes)}];
    // The game loop exclusively owns both slots and commits once per VBlank.
    unsafe {{ rgb_inspect::publish(core::ptr::addr_of_mut!(RGB_INSPECT_V2).cast(), bytes); }}
}}
""")


if __name__ == "__main__":
    generate(*(Path(arg).resolve() for arg in sys.argv[1:]))
