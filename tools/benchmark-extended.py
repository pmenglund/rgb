"""Time matched, untraced extended GBVM workloads in the two SM83 runtimes."""
import hashlib
import io
import json
from pathlib import Path
import runpy
import subprocess
import sys

TOOLS = Path(__file__).resolve().parent
JOURNAL = TOOLS.parent / "docs/journal"

# Labels relocate to each fixed fixture slot. Little-endian operands in the
# switch table, RPN stream and child arguments follow the core parity fixtures.
CASES = {
    "stop": ("00", 0),
    "assign": ("14 1234 0007 00", 0x1234),
    "add": ("15 ff25 ff07 0a fb0700 00 00", 44),
    "multiply": ("15 ff25 ff07 0c fb0700 00 00", 259),
    "divide": ("15 ff25 ff07 0d fb0700 00 00", 5),
    "signed_branch": ("01 ffff 01 0001 0f 01 @less ffff fffe 02 00 "
                      "less: 1a 01 @equal ffff ffff 01 00 equal: 14 cafe 0007 00", 0xcafe),
    "switch": ("01 ff80 08 01 02 ffff 8000 &trap 80ff &hit "
               "trap: 14 0001 0007 00 hit: 14 0002 0007 00", 2),
    "nested_calls": ("01 1234 04 @outer 00 outer: 0a @inner 03 05 01 "
                     "inner: 11 fffc 13 ffff 0007 02 01 0b 00", 0x1234),
    "direct_read": ("14 0010 0001 14 abcd 0010 13 0010 0007 00", 0xabcd),
    "indirect_read": ("14 0010 0001 14 abcd 0010 29 0001 0007 00", 0xabcd),
    "indirect_write": ("14 0007 0001 14 abcd 0010 28 0010 0001 00", 0xabcd),
    "fixed_word": ("06 @data 07 01 0007 00 data: 3412", 0x1234),
    "banked_word": ("06 7ff0 07 01 0007 00", 0x1234),
    "banked_call": ("0a 7ff2 07 00", 0x1234),
    "child_argument": ("14 1234 0000 0e 01 0006 @child 00 0000 00 child: 13 ffff 0007 00", 0x1234),
}

# Bank 7, CPU address $7ff0. A little-endian word followed by SET_CONST
# and RET_FAR. Both cartridges reserve enough unused space at this offset.
BANK_OFFSET = 7 * 0x4000 + 0x3ff0
DATA = bytes.fromhex("3412 14 1234 0007 0b 00")


def require(condition, message):
    if not condition:
        raise ValueError(message)


def fixture(image, code):
    require(0 < len(code) <= 256, "program outside fixture slot")
    require(image[BANK_OFFSET:BANK_OFFSET+len(DATA)] == b"\xff" * len(DATA), "bank 7 fixture occupied")
    data = bytearray(image)
    data[BANK_OFFSET:BANK_OFFSET+len(DATA)] = DATA
    return data


def layout(llvm, elf):
    def listing(tool, option):
        return subprocess.check_output([llvm / tool, option, elf], text=True).splitlines()

    symbols = {f[2]: int(f[0], 16) for line in listing("llvm-nm", "-n")
               if len(f := line.split()) == 3}
    sections = {f[0]: (int(f[2]), int(f[1])) for line in listing("llvm-size", "-A")
                if len(f := line.split()) == 3 and f[1].isdigit() and f[2].isdigit()}
    fixed = symbols["s__INITIALIZER"] + symbols["l__INITIALIZER"]
    end = max(a+n for a, n in sections.values() if 0xc000 <= a < 0xe000)
    banks = {k: n for k, (a, n) in sections.items() if a == 0x4000}
    require(0 < fixed <= 16384 and 0xc000 < end < 0xe000, "invalid resident layout")
    require(banks and max(banks.values()) <= 16384, "invalid overlay layout")
    return symbols, dict(fixed_used=fixed, fixed_free=16384-fixed, static_end=end,
                         wram_extent=end-0xc000, overlays=banks)


def rust_pass(rom, symbols, floor, program, marker):
    from pyboy import PyBoy

    data = fixture(rom, program)
    origin = symbols["_PROGRAM"]
    require(origin + 256 <= 0x4000 and data[origin:origin+256] == bytes(256), "bad Rust fixture slot")
    data[origin:origin+len(program)] = program
    main, entry, clock = (symbols[k] for k in ("_main", "_extended_pass", "_clock_check"))
    require(data[clock:clock+9] == bytes(8) + b"\xc9", "bad Rust clock")
    require(data[main+2:main+7] == bytes.fromhex("f3 3e01 e090"), "missing DI or mapper setup")
    call = b"\xcd" + entry.to_bytes(2, "little")
    after = data.index(call, main, main + 192) + 3
    expected = b"\x01" + symbols["_RESULT"].to_bytes(2, "little") + b"\x02"
    require(after < 0x4000 and data[after:after+4] == expected, "unexpected scheduler call site")
    machine = PyBoy(io.BytesIO(data), window="null", sound_emulated=False, cgb=False, log_level="ERROR")
    machine.set_emulation_speed(0)
    mem, reg = machine.memory, machine.register_file
    starts, ends, calibration, interrupts = [], [], [], []

    def enter(_):
        sp = reg.SP
        starts.append((machine._cycles(), sp, mem[sp] | mem[sp+1] << 8))
        if marker is not None and floor < sp < 0xe000:
            mem[floor:sp] = [marker] * (sp-floor)

    def leave(_):
        ends.append((machine._cycles(), reg.SP, reg.A, mem[0xff90],
                     bytes(mem[floor:starts[0][1]]) if starts and marker is not None else b""))

    try:
        machine.hook_register(0, entry, enter, None)
        machine.hook_register(0, after, leave, None)
        machine.hook_register(0, 0x40, lambda _: interrupts.append(machine._cycles()), None)
        for pc in (clock, clock+8):
            machine.hook_register(0, pc, lambda _: calibration.append(machine._cycles()), None)
        for _ in range(180):
            machine.tick(1, False, False)
            if mem[symbols["_FINISHED"]] == 1:
                break
        else:
            raise ValueError("extended benchmark timeout")
        require(len(calibration) == 2 and calibration[1] - calibration[0] == 32 and not interrupts,
                "bad clock or unexpected VBlank interrupt")
        require(len(starts) == len(ends) == 1, "expected one Rust pass")
        start, sp, ret = starts[0]
        end, final_sp, status, bank, stack = ends[0]
        require(floor < sp < 0xe000 and ret == after and final_sp == sp+2, "bad Rust call boundary")
        require(status == mem[symbols["_RESULT"]] == 0 and bank == 1, "Rust did not finish or restore bank")
        ptr = symbols["_GLOBAL_7"]
        row = dict(t_cycles=end-start, global_7=mem[ptr] | mem[ptr+1] << 8, result="done", entry_sp=sp)
        if marker is not None:
            first = next((i for i, byte in enumerate(stack) if byte != marker), None)
            require(first is not None and first > 0, "invalid stack marker or WRAM collision")
            row["stack_bytes"] = len(stack)-first
        return row
    finally:
        machine.stop(save=False)


def repeat(run):
    plain, a, b = (run(marker) for marker in (None, 0xa5, 0x5a))
    require(a == b and plain == {k: a[k] for k in plain}, "stack markers changed results or timing")
    return a


def validate(name, expected, c, rust):
    for side, row in (("C", c), ("Rust", rust)):
        require(row["result"] == "done" and row["global_7"] == expected and row["t_cycles"] > 0,
                f"{name}: bad {side} readback {row}")


# Keep setup and readback fixed as the number of operations changes.
# A near call plus its return and each RPN expression are measured together.
COMPACT = runpy.run_path(str(TOOLS / "benchmark-compact.py"))
COUNTS = list(COMPACT["COUNTS"])
REPEATED = {
    "assign": ("", "14 1234 0007", "00", 0, 0x1234),
    "add": ("", "15 ff25 ff07 0a fb0700 00", "00", 0, 44),
    "multiply": ("", "15 ff25 ff07 0c fb0700 00", "00", 0, 259),
    "divide": ("", "15 ff25 ff07 0d fb0700 00", "00", 0, 5),
    "branch_taken": ("", "1a 00 @next{i} 0000 0000 01 00 next{i}:", "14 cafe 0007 00", 0xcafe, 0xcafe),
    "call_return": ("", "04 @func", "14 cafe 0007 00 func: 05 00", 0xcafe, 0xcafe),
    "direct_read": ("14 0010 0001 14 abcd 0010", "13 0010 0007", "00", 0, 0xabcd),
    "indirect_read": ("14 0010 0001 14 abcd 0010", "29 0001 0007", "00", 0, 0xabcd),
    "indirect_write": ("14 0007 0001 14 abcd 0010", "28 0010 0001", "00", 0, 0xabcd),
    "fixed_word": ("", "06 @data 07 01 0007", "00 data: 3412", 0, 0x1234),
    "banked_word": ("", "06 7ff0 07 01 0007", "00", 0, 0x1234),
}


def sweep(measure):
    ranked = []
    for name, (setup, op, tail, initial, expected) in REPEATED.items():
        samples = []
        for n in COUNTS:
            body = " ".join(op.format(i=i) for i in range(n))
            samples.append(measure(name, f"{setup} {body} {tail}", expected if n else initial))
        totals = {side: [row[side]["t_cycles"] for row in samples] for side in ("c", "rust")}
        costs = {side: COMPACT["marginal"](name, values) for side, values in totals.items()}
        ranked.append(dict(name=name, **costs, delta=costs["rust"]-costs["c"], totals=totals))
    return sorted(ranked, key=lambda row: -row["delta"])


def check(result, baseline):
    """The unpatched C image has already passed its platform's B01 gate."""
    for key in ("pyboy", "counts", "bank_offset", "data", "rejected_wrong_immediate"):
        require(result[key] == baseline[key], f"changed benchmark control: {key}")

    require(result["counts"] == COUNTS, "unexpected repetition counts")
    passes = {r["name"]: r for r in result["ranked"]}
    for group in ("ranked", "marginal"):
        limits = {r["name"]: r for r in baseline[group]}
        rows = result[group]
        require({r["name"] for r in rows} == limits.keys() and len(rows) == len(limits),
                f"{group}: missing or duplicate workload")
        for row in rows:
            name = row["name"]
            old = limits[name]
            if group == "ranked":
                require(row["c"] == old["c"], f"{name}: C result changed")
                for key in ("global_7", "result"):
                    require(row["rust"][key] == row["c"][key], f"{name}: bad Rust {key}")
                require(row["rust"]["stack_bytes"] <= old["rust"]["stack_bytes"], f"{name}: stack grew")
                measured, limit = row["rust"]["t_cycles"], old["rust"]["t_cycles"]
                c = row["c"]["t_cycles"]
            else:
                require(row["totals"]["c"] == old["totals"]["c"], f"{name}: C samples changed")
                for side in ("c", "rust"):
                    require(row[side] == COMPACT["marginal"](name, row["totals"][side]),
                            f"{name}: inconsistent {side} cost")
                    if name in passes:
                        require(row["totals"][side][1] == passes[name][side]["t_cycles"],
                                f"{name}: single estimate differs from full pass")
                measured, limit, c = row["rust"], old["rust"], row["c"]
            require(row["delta"] == measured-c, f"{name}: inconsistent difference")
            require(0 < measured <= limit, f"{name}: cost {measured} exceeds {limit}")
            require(measured <= 5 * c, f"{group}/{name}: {measured} cycles exceeds 5x C ({5 * c})")


def check_rom_edges(rom, symbols):
    """Check the target mapper separately, without changing timed calls."""
    from pyboy import PyBoy

    image = bytearray(rom)
    # SET_CONST $3412, global 7 spans $3ffe in bank 0 and $4000 in bank 2.
    # Its immediate also forms the little-endian data word $1234 at $3fff.
    for offset, payload in ((0x3ffe, "14 34"), (0x8000, "12 0007 0b 00"),
                            (0xbffe, "56 78"), (0xc000, "a3")):
        block = bytes.fromhex(payload)
        end = offset + len(block)
        require(image[offset:end] == b"\xff" * len(block), "occupied ROM boundary fixture")
        image[offset:end] = block

    for source, status, expected in (
        ("0a 3ffe 02 00", 0, 0x3412),
        ("06 3fff 02 01 0007 00", 0, 0x1234),
        ("06 7ffe 02 01 0007 00", 0, 0x7856),
        ("06 7fff 02 00 0007 00", 0, 0x78),
        ("06 7fff 02 01 0007 00", 4, 0xbeef),
        ("06 4000 ff 01 0007 00", 4, 0xbeef),
        ("06 3fff ff 01 0007 00", 4, 0xbeef),
    ):
        # Seed the destination so an erroneous zero store is visible too.
        program = bytes.fromhex("14 beef 0007 " + source)
        data = fixture(image, program)
        origin = symbols["_PROGRAM"]
        data[origin:origin+len(program)] = program
        machine = PyBoy(io.BytesIO(data), window="null", sound_emulated=False, cgb=False, log_level="ERROR")
        machine.set_emulation_speed(0)
        mem = machine.memory

        def select_bank_three(_):
            mem[0x2000] = 3
            mem[0xff90] = 3
            require(mem[0x4000] == 0xa3, "bad entry bank marker")

        try:
            machine.hook_register(0, symbols["_extended_pass"], select_bank_three, None)
            for _ in range(180):
                machine.tick(1, False, False)
                if mem[symbols["_FINISHED"]] == 1:
                    break
            else:
                raise ValueError(f"ROM boundary timeout: {source}")
            ptr = symbols["_GLOBAL_7"]
            value = mem[ptr] | (mem[ptr+1] << 8)
            require((mem[symbols["_RESULT"]], value) == (status, expected),
                    f"bad ROM boundary result: {source}")
            require(mem[0xff90] == 3 and mem[0x4000] == 0xa3, f"mapper not restored: {source}")
        finally:
            machine.stop(save=False)


def report(c_dir, target, llvm):
    C = runpy.run_path(str(TOOLS / "benchmark-reference.py"))
    assemble = runpy.run_path(str(TOOLS / "test-core-parity.py"))["assemble"]
    control = C["report"](c_dir)
    require(any(control == json.loads((JOURNAL / f"B01/{platform}.json").read_text())
                for platform in ("linux", "macos")), "unreviewed B01 control")
    c_rom = (c_dir / "rom.gb").read_bytes()
    cs = C["read_map"](c_dir / "rom.map")
    require(hashlib.sha256(c_rom).hexdigest() == control["rom_sha256"], "C image changed")
    rs, memory = layout(llvm, target / "rgb-native-rom.elf")
    rom = (target / "rgb-native-rom.gb").read_bytes()
    origins = dict(c=cs["_rgb_program"], rust=rs["_PROGRAM"])

    def measure(name, source, expected):
        c_code, r_code = (assemble(source, origins[k]) for k in ("c", "rust"))
        c_image = fixture(c_rom, c_code)

        def c_pass(marker):
            result = C["play"](c_image, cs, c_code, marker, (0,))
            require(len(result) == 1, f"{name}: expected one C pass")
            row = {k: result[0][k] for k in ("result", "global_7", "t_cycles")}
            if marker is not None:
                row.update(entry_sp=result[0]["entry_sp"],
                           stack_bytes=result[0]["stack_written_below_entry_sp_bytes"])
            return row

        c = repeat(c_pass)
        rust = repeat(lambda marker: rust_pass(rom, rs, memory["static_end"], r_code, marker))
        validate(name, expected, c, rust)
        return dict(name=name, delta=rust["t_cycles"]-c["t_cycles"], c=c, rust=rust,
                         c_code=c_code.hex(), rust_code=r_code.hex())

    check_rom_edges(rom, rs)
    rows = [measure(name, *case) for name, case in CASES.items()]
    # Corrupt only a Rust immediate, keeping the number of instructions intact.
    bad = rust_pass(rom, rs, memory["static_end"], bytes.fromhex("140123000700"), None)
    try:
        validate("assign", CASES["assign"][1], next(r["c"] for r in rows if r["name"] == "assign"), bad)
    except ValueError as exc:
        if "bad Rust readback" not in str(exc):
            raise
    else:
        raise ValueError("corrupt assignment passed")
    return dict(pyboy=control["pyboy_version"], c_rom_sha256=control["rom_sha256"],
                rust_rom_sha256=hashlib.sha256(rom).hexdigest(), memory=memory, origins=origins,
                bank_offset=BANK_OFFSET, data=DATA.hex(), rejected_wrong_immediate=True,
                counts=COUNTS, marginal=sweep(measure),
                ranked=sorted(rows, key=lambda r: -r["delta"]))


if __name__ == "__main__":
    c_dir, target, llvm, output = map(Path, sys.argv[1:])
    baseline = JOURNAL / "V11/extended.json"
    revision = (TOOLS.parent / "reference/extended-revision").read_text().strip()
    selected = JOURNAL / revision / "extended.json"
    require(not output.exists() or not any(p.samefile(output) for p in (baseline, selected)),
            "output aliases published measurements")
    result = report(c_dir, target, llvm)
    check(result, json.loads(baseline.read_text()))
    recorded = json.loads(selected.read_text())
    # B01's approved macOS and Linux ROM hashes differ. Keep exact costs,
    # script slots, bytecode and memory checks across both toolchains.
    require(dict(result, c_rom_sha256=recorded["c_rom_sha256"]) == recorded, "extended build or timings changed")
    output.write_text(json.dumps(result, indent=2) + "\n")
    print("Marginal T-cycles: workload C Rust difference")
    for row in result["marginal"]:
        print(row["name"], row["c"], row["rust"], row["delta"])
    print("Whole pass T-cycles: workload C Rust difference")
    for row in result["ranked"]:
        print(row["name"], row["c"]["t_cycles"], row["rust"]["t_cycles"], row["delta"])
