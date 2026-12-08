"""Compare native GBVM execution in two independently built cartridges."""
import argparse
import hashlib
import json
import runpy
import subprocess
import tempfile
from pathlib import Path

from pyboy import PyBoy

TOOLS = Path(__file__).resolve().parent
CORE = runpy.run_path(str(TOOLS / "test-core-parity.py"))
ORACLE = CORE["ORACLE"]


def target_symbols(llvm, elf):
    names = subprocess.check_output([llvm / "llvm-nm", "-n", elf], text=True)
    return {f[2]: int(f[0], 16) for line in names.splitlines() if len(f := line.split()) == 3}


def word(mem, addr):
    return mem[addr] | mem[addr + 1] << 8


def run_target(path, symbols, program, targets):
    machine = PyBoy(str(path), window="null", sound_emulated=False, cgb=False, log_level="ERROR")
    machine.set_emulation_speed(0)
    mem = machine.memory
    origin = symbols["_NATIVE_PROGRAM"]
    events = []
    calls = []
    passes = []

    def published(_):
        rec = symbols["_NATIVE_RECORD"]
        pc, op, next_pc, bank, slot, depth, heap, scheduler_pass, lock = [word(mem, rec + 2*i) for i in range(9)]
        if depth > 64 or len(events) >= 256:
            raise ValueError("Rust escaped the context or event budget")
        events.append(dict(pc=pc-origin, opcode=op, next_pc=next_pc-origin, bank=bank,
                           stack=[word(mem, slot+2*i) for i in range(depth)],
                           globals=[word(mem, heap+2*i) for i in range(768)], scheduler_pass=scheduler_pass, lock=lock))

    try:
        mem[0, origin:origin + len(program)] = list(program)
        machine.hook_register(0, symbols["_native_publish"], published, None)
        def pass_end(_):
            passes.append(("done", "idle", "busy")[mem[symbols["_NATIVE_PASS"]]])
        machine.hook_register(0, symbols["_native_pass_end"], pass_end, None)
        for bank, addr in targets:
            machine.hook_register(bank, addr, calls.append, [bank, addr])
        for _ in range(300):
            machine.tick(1, False, False)
            state = mem[symbols["_NATIVE_STATE"]]
            if state == 2:
                return events, calls, passes
            if state == 3:
                raise ValueError(f"Rust cartridge error after {len(events)} instructions")
        raise ValueError(f"Rust timed out after {len(events)} instructions, PC={machine.register_file.PC:04x}")
    finally:
        machine.stop(save=False)


def compare_steps(rust, passes, c_events, c_origin, rust_origin):
    c_steps = [e for e in c_events if e["kind"] == "instruction"]
    expected_passes = [e["result"] for e in c_events if e["kind"] == "scheduler"]
    if passes != expected_passes:
        raise ValueError(f"scheduler mismatch: Rust {passes}, C {expected_passes}")
    if len(c_steps) != len(rust) or not rust or c_events[-1].get("result") != "done":
        raise ValueError("dispatch count or completion differs")
    globals_ = [0]*768
    # A near or far call pushes the linked return address. Map only the
    # actual return sites for this fixture between the two link layouts.
    returns = {}
    for e in c_steps:
        if e["opcode"] in (0x04, 0x0a):
            site = e["pc"] + (3 if e["opcode"] == 0x04 else 4)
            returns[c_origin + site] = rust_origin + site
    index = 0
    for event in c_events:
        for slot, value in event["globals_changed"]:
            globals_[slot] = returns.get(value, value)
        if event["kind"] == "scheduler":
            if index and rust[index - 1]["globals"] != globals_:
                raise ValueError(f"global state mismatch at scheduler pass {event['scheduler_pass']}")
            continue
        actual = rust[index]
        if (actual["pc"], actual["opcode"], actual["scheduler_pass"]) != (event["pc"], event["opcode"], event["scheduler_pass"]):
            raise ValueError(f"dispatch mismatch at instruction {index}")
        if index:
            prior = rust[index-1]
            stack = [returns.get(value, value) for value in event["stack"]]
            if (prior["next_pc"], prior["stack"], prior["globals"], prior["bank"], prior["lock"]) != (event["pc"], stack, globals_, event["script_bank"], event["lock"]):
                raise ValueError(f"state mismatch before instruction {index}, opcode {event['opcode']:02x}")
        index += 1
    return globals_


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("oracle", "target", "llvm", "report"):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    c_rom, c_symbols, digest = ORACLE["load_oracle"](args.oracle)
    symbols = target_symbols(args.llvm, args.target / "rgb-native-rom.elf")
    rust_rom = (args.target / "rgb-native-rom.gb").read_bytes()
    # Link the original SDCC wait_frames machine code in its original bank.
    # Derive both boundaries from the pinned build rather than reimplement it.
    bank, wait = divmod(c_symbols["_wait_frames"], 65536)
    end_bank, end = divmod(c_symbols["_vm_invoke"], 65536)
    if bank != end_bank or not 0x4000 <= wait < end < 0x8000 or end-wait > 256:
        raise ValueError("unexpected wait_frames layout")
    offset = bank*0x4000 + wait - 0x4000
    routine = c_rom.read_bytes()[offset:offset+end-wait]
    # Both calls load SCRIPT_CTX through the SDCC stack frame and mutate the
    # bottom VM stack word. CALL_NATIVE also reads GBDK's selected-bank shadow.
    shadow = c_symbols["__current_bank"]
    if shadow != 0xff90:
        raise ValueError("unexpected GBDK bank shadow")
    source = ("01 0001 1b f802 2a 66 6f 110a00 19 2a 66 6f 3657 23 3613 e1e7 "
              "13 ffff 0000 2d @routine 01 13 ffff 0001 14 0002 ffff "
              f"0d ffff 01 {wait:04x} {bank:02x} 06 {wait+1:04x} {bank:02x} 01 0003 14 beef 0002 00 "
              "routine: f806 2a 66 6f 110a00 19 2a 66 6f f090 22 3624 c9")
    c_code = CORE["assemble"](source, c_symbols["_rgb_program"])
    r_code = CORE["assemble"](source, symbols["_NATIVE_PROGRAM"])
    c_events = ORACLE["trace"](c_rom, c_symbols, c_code, [], [0])
    image = bytearray(rust_rom)
    if len(image) != 32768 or image[0x147] != 0x19 or bank not in (2, 3):
        raise ValueError("expected 32 KiB MBC5 Rust base image")
    image.extend(b'\xff' * 32768)
    image[offset:offset + len(routine)] = routine
    image[0x148] = 1
    image[0x14d] = -(sum(image[0x134:0x14d]) + 25) & 255
    image[0x14e:0x150] = ((sum(image[:0x14e])+sum(image[0x150:])) & 65535).to_bytes(2, "big")
    with tempfile.TemporaryDirectory() as temp:
        path = Path(temp)/"native.gb"
        path.write_bytes(image)
        origin = symbols["_NATIVE_PROGRAM"]
        inline = [0, origin + 4]
        callee = [0, origin + r_code.index(bytes.fromhex("f8062a666f"))]
        invoke = [bank, wait]
        hooks = [inline, callee, invoke]
        rust, hits, passes = run_target(path, symbols, r_code, hooks)
        # One changed inline immediate must be detected even with exactly the
        # same opcode sequence, calls, return addresses and scheduler results.
        wrong = bytearray(r_code)
        wrong[wrong.index(bytes.fromhex("3657")) + 1] ^= 1
        mutated, _, mutant_passes = run_target(path, symbols, wrong, hooks)
        try:
            compare_steps(mutated, mutant_passes, c_events, c_symbols["_rgb_program"], origin)
        except ValueError as exc:
            if "state mismatch" not in str(exc):
                raise
        else:
            raise ValueError("accepted corrupted native routine")
    globals_ = compare_steps(rust, passes, c_events, c_symbols["_rgb_program"], symbols["_NATIVE_PROGRAM"])
    if hits != [inline, callee, invoke, invoke, invoke] or globals_[:4] != [0x1357, 0x2401, 0xbeef, int.from_bytes(routine[1:3], "little")] or rust[-1]["stack"]:
        raise ValueError(f"native execution or cleanup missing: hits={hits}, globals={globals_[:3]}")
    core_cases = []
    for case in json.loads((TOOLS.parent / "compatibility/programs/core.json").read_text()):
        c_program = CORE["assemble"](case["code"], c_symbols["_rgb_program"])
        r_program = CORE["assemble"](case["code"], symbols["_NATIVE_PROGRAM"])
        c_trace = ORACLE["trace"](c_rom, c_symbols, c_program, [], [0], logical_clock=case.get("logical_clock", False))
        events, _, schedule = run_target(args.target / "rgb-native-rom.gb", symbols, r_program, [])
        try:
            compare_steps(events, schedule, c_trace, c_symbols["_rgb_program"], symbols["_NATIVE_PROGRAM"])
        except ValueError as exc:
            raise ValueError(f"{case['name']}: {exc}") from exc
        executed = sorted({e["opcode"] for e in events})
        if not set(case["expect"]) <= set(executed):
            raise ValueError(f"target missed opcode in {case['name']}")
        core_cases.append({"name": case["name"], "dispatches": len(events), "executed": executed})
    report = dict(c_rom_sha256=digest, rust_base_sha256=hashlib.sha256(rust_rom).hexdigest(),
                  wait_frames_sha256=hashlib.sha256(routine).hexdigest(), native_entry_hits=hits,
                  instruction_count=len(rust), executed=sorted({e["opcode"] for e in rust}), scheduler_results=passes, core_cases=core_cases,
                  final_globals=globals_[:4], rejected_corrupted_inline=True, c_bytecode=c_code.hex(), rust_bytecode=r_code.hex())
    args.report.write_text(json.dumps(report, indent=2)+"\n")
    print(f"{len(rust)} matching dispatches; entered original wait_frames {hits.count(invoke)} times")


if __name__ == "__main__":
    main()
