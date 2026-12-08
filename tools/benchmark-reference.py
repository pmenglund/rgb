"""Measure the untraced C scheduler on the pinned monochrome emulator."""
import argparse
import hashlib
import io
import json
import re
from importlib.metadata import version
from pathlib import Path

from pyboy import PyBoy

ROOT = Path(__file__).resolve().parents[1]
FRAME = 70224
# Hex is the bytecode executed by both future B02 implementations.
WORKLOADS = {
    "stop": "00",
    "copy_eight_words": "01123413ffff00070201" * 8 + "00",
    "input_across_wait": "54000007185400000700",
    "stack_32_words": "011234" * 32 + "022000",
}
RESULTS = ("done", "idle", "busy", "exception")


def read_map(path):
    return {name: int(addr, 16) for addr, name in re.findall(
        r"^\s*([0-9A-Fa-f]{8})\s+(\S+)\s", path.read_text(), re.M)}


def play(rom, symbols, program, marker, input_samples):
    slot = symbols["_rgb_program"]
    clock = symbols["_rgb_clock_check"]
    update = symbols["_script_runner_update"]
    if not (slot + 256 <= 0x4000 and rom[slot:slot + 256] == bytes(256)
            and rom[clock:clock + 9] == bytes(8) + b"\xc9"):
        raise ValueError("unexpected fixed-bank fixture or calibration code")
    data = bytearray(rom)
    data[slot:slot + len(program)] = program
    machine = PyBoy(io.BytesIO(data), window="null", sound_emulated=False, cgb=False, log_level="ERROR")
    machine.set_emulation_speed(0)
    mem = machine.memory
    regs = machine.register_file
    calibration, passes, hook_errors = [], [], []
    return_pc = start = entry_sp = floor = first_start = logical_frame = 0

    def observe(address, callback):
        # PyBoy's native hook dispatcher does not propagate Python exceptions.
        def checked(context):
            if not hook_errors:
                try:
                    callback(context)
                except Exception as error:
                    hook_errors.append(error)
        machine.hook_register(0, address, checked, None)

    def finished(_):
        nonlocal logical_frame
        now = machine._cycles()
        if start == 0 or regs.SP != entry_sp + 2 or regs.A >= len(RESULTS):
            raise ValueError("unexpected scheduler return")
        observed = {"result": RESULTS[regs.A], "t_cycles": now - start,
                    "logical_frame": logical_frame, "entry_t_cycles_since_first": start - first_start,
                    "global_7": mem[symbols["_script_memory"] + 14] | (mem[symbols["_script_memory"] + 15] << 8)}
        if observed["result"] == "idle":
            logical_frame += 1
        if marker is not None:
            changed = [addr for addr in range(floor, entry_sp) if mem[addr] != marker]
            if not changed or min(changed) == floor:
                raise ValueError("stack measurement reached its boundary")
            observed["entry_sp"] = entry_sp
            observed["marker_floor"] = floor
            observed["deepest_written_address"] = min(changed)
            observed["stack_written_below_entry_sp_bytes"] = entry_sp - min(changed)
            observed["clearance_above_static_end_bytes"] = min(changed) - symbols["s__HEAP"]
        passes.append(observed)

    def entered(_):
        nonlocal return_pc, start, entry_sp, floor, first_start
        entry_sp = regs.SP
        pc = mem[entry_sp] | (mem[entry_sp + 1] << 8)
        if not return_pc:
            # Verify DI; CALL update; LD HL,result; LD (HL),A; EI in the built driver.
            call = bytes([0xf3, 0xcd]) + update.to_bytes(2, "little")
            restore = bytes([0x21]) + symbols["_rgb_result"].to_bytes(2, "little") + bytes([0x77, 0xfb])
            if pc >= 0x4000 or rom[pc-4:pc] != call or rom[pc:pc+5] != restore:
                raise ValueError("unexpected scheduler call site")
            return_pc = pc
            observe(pc, finished)
        elif pc != return_pc:
            raise ValueError("scheduler called from another site")
        if marker is not None:
            floor = max(symbols["s__HEAP"], entry_sp - 256)
            if not floor < entry_sp <= symbols[".STACK"]:
                raise ValueError("stack outside the unused WRAM corridor")
            mem[floor:entry_sp] = [marker] * (entry_sp - floor)
        mem[symbols["_joypads"] + 1] = input_samples[min(logical_frame, len(input_samples) - 1)]
        start = machine._cycles()
        if not first_start:
            first_start = start

    try:
        for offset in [0, 8]:
            observe(clock + offset, lambda _: calibration.append(machine._cycles()))
        observe(update, entered)
        for _ in range(180):
            machine.tick(1, False)
            if hook_errors:
                raise hook_errors[0]
            if mem[symbols["_rgb_finished"]] == 1 and passes:
                break
        else:
            raise ValueError("benchmark did not finish")
        if len(calibration) != 2 or calibration[1] - calibration[0] != 32:
            raise ValueError(f"eight-NOP timing calibration failed: {calibration}")
        if passes[-1]["result"] != "done" or mem[symbols["_rgb_result"]] != 0:
            raise ValueError("workload did not terminate normally")
        return passes
    finally:
        machine.stop(save=False)


def report(build):
    rom = (build / "rom.gb").read_bytes()
    symbols = read_map(build / "rom.map")
    usage = (build / "usage.json").read_bytes()
    banks = {b["name"]: int(b["used"]) for b in json.loads(usage)["banks"]}
    expected_version = json.loads((ROOT / "reference/rust-target.json").read_text())["emulator"]["version"]
    if version("pyboy") != expected_version:
        raise ValueError("expected the pinned emulator")
    result = {"rom_sha256": hashlib.sha256(rom).hexdigest(), "image_bytes": len(rom),
              "linker_used_bytes": banks, "rom_used_bytes": sum(v for k, v in banks.items() if k.startswith("ROM_")),
              "usage_sha256": hashlib.sha256(usage).hexdigest(),
              "static_end_address": symbols["s__HEAP"], "stack_top_address": symbols[".STACK"],
              "scheduler_interrupts": "masked", "static_end_to_stack_top_bytes": symbols[".STACK"] - symbols["s__HEAP"],
              "pyboy_version": expected_version, "dmg_t_cycles_per_frame": FRAME,
              "eight_nop_t_cycles": 32, "workloads": {}}
    for name, hexcode in WORKLOADS.items():
        program = bytes.fromhex(hexcode)
        samples = [16, 1] if name == "input_across_wait" else [0]
        timing = play(rom, symbols, program, None, samples)
        high_water = play(rom, symbols, program, 0xa5, samples)
        alternate = play(rom, symbols, program, 0x5a, samples)
        if high_water != alternate or timing != [
                {k: row[k] for k in timing[0]} for row in high_water]:
            raise ValueError(f"{name}: timing or stack measurements did not repeat")
        expected_globals = {"stop": [0], "copy_eight_words": [0x1234, 0x1234],
                            "input_across_wait": [16, 1], "stack_32_words": [0, 0]}
        if [p["global_7"] for p in timing] != expected_globals[name]:
            raise ValueError(f"{name}: unexpected global 7 on scheduler return")
        result["workloads"][name] = {"bytecode": hexcode, "joy0_by_logical_frame": samples, "passes": high_water}
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("build", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    args.output.write_text(json.dumps(report(args.build), indent=2) + "\n")
