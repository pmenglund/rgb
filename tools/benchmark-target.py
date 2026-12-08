"""Measure masked SM83 scheduler calls against the four published C workloads."""
import hashlib
import json
import sys
from pathlib import Path

from pyboy import PyBoy

CASES = [("stop", "_STOP"), ("copy_eight_words", "_COPY"),
         ("input_across_wait", "_INPUT"), ("stack_32_words", "_STACK")]
RESULTS = ["done", "idle", "busy", "exception"]


def word(value):
    return value.to_bytes(2, "little")


def measure(path, symbols, case, case_name, baseline, marker, profile=None):
    rom = path.read_bytes()
    origin = symbols[CASES[case][1]]
    code = bytes.fromhex(baseline["bytecode"])
    if origin + len(code) > 0x4000 or rom[origin:origin + len(code)] != code:
        raise ValueError("linked workload differs from B01: " + case_name)
    addr = symbols["_b02_pass"]
    clock = symbols["_b02_clock"]
    if rom[clock:clock+9] != bytes(8) + b"\xc9":
        raise ValueError("clock calibration code changed")
    call = b"\xcd" + word(addr)
    main = symbols["_main"]
    at = rom.index(call, main, main+512)
    ret = at+3
    # DI; push the sampled pad; load the static VM and script reference; CALL.
    prefix = rom[at-10:at]
    if (prefix[:4] != bytes.fromhex("f3f53311") or prefix[6:] != bytes.fromhex("f801444d")
            or rom[ret:ret+5] != b"\x11" + word(symbols["_B02_RESULT"]) + b"\x12\xfb"):
        raise ValueError("unrecognized masked scheduler call site")
    # The callee consumes the one-byte pad argument in addition to the return PC.
    if bytes.fromhex("e1e801e9") not in rom[addr:main]:
        raise ValueError("unexpected scheduler return convention")
    # The driver copies global 7 into its result slot after EI. Observe the VM
    # word directly at return, after validating the linked load/store sequence.
    trailer = rom[ret+5:ret+17]
    if (trailer[0] != 0x21 or trailer[3:7] != bytes.fromhex("5e235621")
            or trailer[7:9] != word(symbols["_B02_GLOBAL"]) or trailer[9:] != bytes.fromhex("732372")):
        raise ValueError("unrecognized global result copy")
    global7 = int.from_bytes(trailer[1:3], "little")
    observed, calibration, errors = [], [], []
    frame = 0
    active = None
    floor = max(symbols["static_end"], 0xe000-512)
    with path.open("rb") as cart:
        gb = PyBoy(cart, window="null", sound_emulated=False, cgb=False, log_level="ERROR")
        gb.set_emulation_speed(0)
        mem, regs = gb.memory, gb.register_file

        def enter(_):
            nonlocal active, profile
            if profile is not None:
                profile(gb)
                profile = None
            sp = regs.SP
            if active or not floor < sp < 0xe000 or list(mem[sp:sp+2]) != list(word(ret)):
                errors.append("unexpected stack at scheduler entry")
                return
            if marker is not None:
                mem[floor:sp] = [marker] * (sp-floor)
            active = (gb._cycles(), sp)

        def leave(_):
            nonlocal active, frame
            if active is None or regs.SP != active[1]+3 or regs.A >= len(RESULTS):
                errors.append("unexpected scheduler return")
                return
            start, sp = active
            outcome = RESULTS[regs.A]
            row = dict(result=outcome, logical_frame=frame, t_cycles=gb._cycles()-start,
                       global_7=mem[global7] + 256*mem[global7+1])
            if marker is not None:
                touched = [a for a in range(floor, sp) if mem[a] != marker]
                if not touched or touched[0] == floor:
                    errors.append("stack marker outside confirmed bounds")
                    return
                row["deepest_written"] = touched[0]
            observed.append(row)
            frame += int(outcome == "idle")
            active = None

        def irq(_):
            if active:
                errors.append("IRQ during masked benchmark")

        try:
            gb.hook_register(0, addr, enter, None)
            gb.hook_register(0, ret, leave, None)
            gb.hook_register(0, 0x40, irq, None)
            for pc in [clock, clock+8]:
                gb.hook_register(0, pc, lambda _: calibration.append(gb._cycles()), None)
            samples = baseline["joy0_by_logical_frame"]
            requests = 0
            for _ in range(400):
                gb.tick(1, False, False)
                if errors:
                    raise ValueError(errors[0])
                state = mem[symbols["_B02_STATE"]]
                if state == 2:
                    break
                if state == 1:
                    if requests >= len(samples):
                        raise ValueError("unexpected controller sample request")
                    sample = samples[requests]
                    for name, mask in [("a", 16), ("right", 1)]:
                        (gb.button_press if sample & mask else gb.button_release)(name)
                    mem[symbols["_B02_CASE"]] = case
                    mem[symbols["_B02_STATE"]] = 0
                    requests += 1
            else:
                raise ValueError("benchmark timed out")
            if requests != len(samples) or len(calibration) != 2 or calibration[1]-calibration[0] != 32:
                raise ValueError("input count or timing calibration differs")
        finally:
            gb.stop(save=False)
    return observed


def report(directory):
    path = directory / "rgb-bench-rom.gb"
    symbols = json.loads((directory / "symbols.json").read_text())
    baseline = json.loads(Path("docs/journal/B01/macos.json").read_text())
    workloads = {}
    for i, (name, _) in enumerate(CASES):
        ref = baseline["workloads"][name]
        simple, first, second = [measure(path, symbols, i, name, ref, marker)
                                 for marker in (None, 0xa5, 0x5a)]
        if first != second or simple != [{k: row[k] for k in simple[0]} for row in first]:
            raise ValueError("intrinsic stack or timing changed with markers")
        summary = {}
        for rows, role in [(ref["passes"], "c"), (first, "rust")]:
            ticks = {}
            for row in rows:
                f = row["logical_frame"]
                ticks[f] = ticks.get(f, 0) + row["t_cycles"]
            summary[role] = list(ticks.values())
        if [[r[k] for k in ("result", "logical_frame", "global_7")] for r in first] != [
                [r[k] for k in ("result", "logical_frame", "global_7")] for r in ref["passes"]]:
            raise ValueError(name + ": scheduler results differ from C")
        workloads[name] = dict(bytecode=ref["bytecode"], joy0_by_logical_frame=ref["joy0_by_logical_frame"],
                               rust_passes=first, frame_cycles=summary)
    return dict(rom_sha256=hashlib.sha256(path.read_bytes()).hexdigest(), calibration_t_cycles=32,
                workloads=workloads)


if __name__ == "__main__":
    Path(sys.argv[2]).write_text(json.dumps(report(Path(sys.argv[1])), indent=2) + "\n")
