"""Reconcile the release's assembly encoder and C dispatch table."""
import argparse
import hashlib
import json
import re
import tarfile
from collections import Counter, defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ENCODER = "include/vm.i"
TABLE = "src/core/vm_instructions.c"
DECODER = "src/core/vm.c"
GROUPS = {
    "VM_MAIN": "core", "VM_ACTOR": "actor", "VM_CAMERA": "camera",
    "VM_GAMEBOY": "gameboy", "VM_GBPRINTER": "printer", "VM_LOAD_SAVE": "save",
    "VM_MATH": "math", "VM_MUSIC": "music", "VM_PALETTE": "palette",
    "VM_PROJECTILE": "projectile", "VM_RTC": "clock", "VM_SCENE": "scene",
    "VM_SGB": "sgb", "VM_SIO": "serial", "VM_UI": "ui",
}


# These handlers consume data following the dispatcher's fixed arguments.
PAYLOADS = {
    "vm_switch": "case value and destination table",
    "vm_rpn": "terminated reverse Polish expression stream",
    "vm_asm": "inline native code",
    "vm_raise": "exception parameter bytes",
    "vm_load_text": "text arguments and encoded text",
    "vm_choice": "menu item table",
    "vm_load_palette": "palette entries selected by the mask",
    "vm_sgb_transfer": "Super Game Boy packets",
}


def load_sources(archive, pin):
    if hashlib.sha256(archive.read_bytes()).hexdigest() != pin["source_archive_sha256"]:
        raise ValueError("GBVM archive digest differs from reference/lock.json")
    sources = {}
    prefix = f"gbvm-{pin['commit']}/"
    with tarfile.open(archive) as tar:
        for item in tar:
            path = item.name.removeprefix(prefix)
            if item.isfile() and item.name.startswith(prefix) and (
                path == ENCODER or path.startswith("src/") and path.endswith(".c")
                or path.startswith(("test/", "examples/")) and "/data/src/data/" in path and path.endswith(".s")
            ):
                sources[path] = tar.extractfile(item).read().decode()
    return sources


def encoders(source):
    by_code, by_name, forms = {}, {}, defaultdict(list)
    lines = source.splitlines()
    for line_no, line in enumerate(lines, 1):
        if not line.startswith("OP_"):
            continue
        m = re.fullmatch(r"(OP_\w+)\s*=\s*(0x[0-9A-Fa-f]+)\s*", line.partition(";")[0])
        if not m:
            raise ValueError(f"unrecognized opcode declaration at {ENCODER}:{line_no}")
        name, code = m[1], int(m[2], 16)
        if not 0 <= code <= 255 or code in by_code or name in by_name:
            raise ValueError(f"duplicate or invalid opcode {name} at {line_no}")
        by_code[code] = (name, line_no)
        by_name[name] = code
    macro_pattern = r"^\.macro[ \t]+([^,\s]+),?([^\n]*)\n([\s\S]*?)^\.endm\b"
    for m in re.finditer(macro_pattern, source, re.M):
        body = [line.partition(";")[0].strip() for line in m[3].splitlines()]
        operands = [value.strip() for line in body if line.startswith(".db ")
                    for value in line[4:].split(",")]
        if operands and operands[0].startswith("OP_"):
            if operands[0] not in by_name:
                raise ValueError(f"unrecognized opcode in {m[1]}")
            forms[by_name[operands[0]]].append(dict(macro=m[1], line=source.count("\n", 0, m.start()) + 1,
                                                    arguments=m[2].strip(), bytes=operands[1:]))
    if set(forms) != set(by_code):
        raise ValueError("instruction definition has no encoder")
    return by_code, forms


def dispatch(source):
    rows = {}
    start = source.index("const SCRIPT_CMD script_cmds[] = {")
    table, terminator, _ = source[start:].partition("};")
    if not terminator:
        raise ValueError("unterminated dispatch table")
    for offset, line in enumerate(table.splitlines()[1:], 1):
        code = len(rows) + 1
        source_line = source.count("\n", 0, start) + offset + 1
        initializer, _, comment = line.partition("//")
        if not initializer.strip():
            continue
        if re.fullmatch(r"\s*\{\s*0,\s*0,\s*0\s*\},?\s*", initializer):
            rows[code] = None
        else:
            m = re.fullmatch(r"\s*\{(vm_\w+),\s*BANK\((\w+)\),\s*(\d+)\s*\},?\s*", initializer)
            if not m or m[2] not in GROUPS:
                raise ValueError(f"unknown dispatch entry at line {source_line}")
            rows[code] = (m[1], GROUPS[m[2]], int(m[3]), source_line)
        label = re.search(r"0x([\da-fA-F]+)", comment)
        if label and int(label[1], 16) != code:
            raise ValueError(f"dispatch position contradicts annotation at line {source_line}")
    return rows


def definitions(sources):
    found = defaultdict(list)
    pattern = re.compile(r"^[\w\t *]+?\b(vm_\w+|VM_STEP)\s*\([^;{}]*\)[^;{}]*\{", re.M)
    for path, source in sources.items():
        if path.endswith(".c"):
            for m in pattern.finditer(source):
                found[m[1]].append([path, source.count("\n", 0, m.start(1)) + 1])
    return found


def inventory(sources, pin):
    names, forms = encoders(sources[ENCODER])
    slots = dispatch(sources[TABLE])
    handlers = definitions(sources)
    if names.get(0, (None,))[0] != "OP_VM_STOP" or set(names) != {0} | {n for n, row in slots.items() if row}:
        raise ValueError("encoder and dispatch table disagree on active opcodes")
    decoder = sources[DECODER].split("UBYTE VM_STEP(", 1)[1].split("ld de, #_script_cmds", 1)[0]
    assembly = [line.partition(";")[0].strip() for line in decoder.splitlines()]
    if not any(assembly[i:i + 3] == ["ld a, (hl+)", "or a", "ret z"] for i in range(len(assembly))):
        raise ValueError("no zero-byte stop guard before table lookup")
    assembly = [line for line in assembly if line]
    if assembly[-5:] != ["ld h, #0", "ld l, a", "add hl, hl", "add hl, hl", "dec hl"]:
        raise ValueError("unrecognized four-byte dispatch indexing")
    records = []
    for code in sorted(names):
        name, line = names[code]
        handler, group, count, table_line = slots[code] if code else ("VM_STEP", "core", 0, None)
        if len(handlers[handler]) != 1:
            raise ValueError(f"expected one definition for {handler}")
        if any(len(form["bytes"]) != count for form in forms[code]):
            raise ValueError(f"encoder width differs from dispatch for {name}")
        records.append(dict(id=f"GBVM-{code:02X}", opcode=code, name=name, subsystem=group,
                            dispatch_argument_bytes=count, declaration_line=line, encoders=forms[code],
                            table_line=table_line, handler=handler, source=handlers[handler][0],
                            length_kind="inline_payload" if handler in PAYLOADS else (
                                "fixed" if code in (0, 1, 2, 0x13, 0x18, 0x54) else "not_characterized"),
                            inline_payload=PAYLOADS.get(handler), status_record="baseline",
                            semantics_source=handler))
    uses = Counter()
    generated_files = 0
    for path, source in sources.items():
        if path.endswith(".s"):
            generated_files += 1
            uses.update(re.findall(r"^\s*(VM_[A-Z0-9_]+)\b", source, re.M))
    all_macros = set(re.findall(r"^\.macro[ \t]+([^,\s]+)", sources[ENCODER], re.M))
    if set(uses) - all_macros:
        raise ValueError(f"unrecognized generated script macros: {sorted(set(uses) - all_macros)}")
    summary = dict(gbvm_commit=pin["commit"], source_archive_sha256=pin["source_archive_sha256"],
                   encoder=ENCODER, dispatch=TABLE, decoder=DECODER,
                   source_sha256={p:hashlib.sha256(sources[p].encode()).hexdigest() for p in (ENCODER,TABLE,DECODER)},
                   instructions=len(records), table_slots=len(slots),
                   empty_slots=[i for i, row in slots.items() if row is None],
                   outside_dispatch={"first": max(slots) + 1, "last_inclusive": 255},
                   subsystems=dict(sorted(Counter(row["subsystem"] for row in records).items())),
                   runtime_c_modules=sorted(path for path in sources if path.startswith("src/")),
                   compatibility_status="status.json", generated_assembly_files=generated_files,
                   generated_script_macro_uses=dict(sorted(uses.items())))
    return {"inventory.json":json.dumps(summary, indent=2) + "\n",
            "opcodes.jsonl":"".join(json.dumps(row, separators=(",", ":")) + "\n" for row in records)}


def check_linked_table(directory, contents):
    """Verify each handler address, bank and width in the independently linked C cartridge."""
    lock = json.loads((ROOT / "reference/oracle/builds.json").read_text())
    rom = (directory / "rom.gb").read_bytes()
    if hashlib.sha256(rom).hexdigest() not in lock["roms"]:
        raise ValueError("unrecognized reference ROM")
    symbols = {name: int(address, 16) for address, name in re.findall(
        r"^\s*([0-9A-F]{8})\s+(_\w+)\s+", (directory / "rom.map").read_text(), re.M
    )}
    check_table_bytes(rom, symbols, contents)


def check_table_bytes(rom, symbols, contents):
    base = symbols["_script_cmds"]
    summary = json.loads(contents["inventory.json"])
    opcodes = {row["opcode"]: row for row in map(json.loads, contents["opcodes.jsonl"].splitlines())}
    banks = {group: symbol for symbol, group in GROUPS.items()}
    for code in range(1, summary["table_slots"] + 1):
        expected = bytes(4)
        if code in opcodes:
            row = opcodes[code]
            handler = symbols["_" + row["handler"]] & 0xffff
            bank = symbols["___bank_" + banks[row["subsystem"]]]
            expected = handler.to_bytes(2, "little") + bytes([bank, row["dispatch_argument_bytes"]])
        start = base + (code - 1) * 4
        if rom[start:start + 4] != expected:
            raise ValueError(f"linked dispatch mismatch at opcode {code:#04x}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("--write", action="store_true", help="regenerate the inventory instead of checking it")
    parser.add_argument("--oracle-dir", type=Path, help="also check the compiled C dispatch table and map")
    args = parser.parse_args()
    pin = json.loads((ROOT / "reference/lock.json").read_text())["gbvm"]
    files = inventory(load_sources(args.archive, pin), pin)
    if args.oracle_dir:
        check_linked_table(args.oracle_dir, files)
    for name, content in files.items():
        path = ROOT / "compatibility" / name
        if args.write:
            path.write_text(content)
        elif path.read_bytes() != content.encode():
            raise ValueError(f"inventory drift: {name}")
    print("Verified GBVM instruction inventory")


if __name__ == "__main__":
    main()
