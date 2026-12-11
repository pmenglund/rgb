"""Compare execution of the linked Rust VM cartridge with the pinned C cartridge traces."""
import argparse
import hashlib
import json
import runpy
import struct
from pathlib import Path

from pyboy import PyBoy

ROOT = Path(__file__).resolve().parents[1]
BOOT = runpy.run_path(str(ROOT / "tools/test-boot-rom.py"))
COMPARE = runpy.run_path(str(ROOT / "tools/test-vm-traces.py"))["compare"]
BUTTONS = ("right", "left", "up", "down", "a", "b", "select", "start")


def run_case(path, layout, case, name, symbol, *, equal_assignments=False):
    ref = json.loads((ROOT / "docs/journal/R01" / (name + "-trace.json")).read_text())
    fixture = json.loads((ROOT / "compatibility/fixtures" / (name + ".json")).read_text())
    program = bytes.fromhex(fixture["bytecode"])
    addr = layout["symbols"]
    origin = addr[symbol]
    rom = path.read_bytes()
    if not origin + len(program) <= 0x4000 or rom[origin:origin + len(program)] != program:
        raise ValueError("linked fixture differs from source")
    samples = fixture.get("joy0_by_frame", [0])
    initial = fixture.get("initial_globals", [])
    if ref["bytecode"] != fixture["bytecode"] or ref["initial_globals"] != initial or ref["joy0_by_frame"] != samples:
        raise ValueError("oracle used different starting conditions")
    if equal_assignments:
        # Reuse the input fixture's initial global 7 and two physical input
        # samples. Substitute only its twelve script bytes in emulator memory.
        ref = json.loads((ROOT / "docs/journal/V08/equal-assignments.json").read_text())
        probe = bytes.fromhex(ref["bytecode"])
        if (case != 1 or len(probe) != len(program) or ref["initial_globals"] != initial
                or ref["joy0_by_frame"] != samples):
            raise ValueError("incompatible equal-assignment fixture")
        name, program = ref["fixture"], probe
    # Records are published after execution; the C contract reports pre-instruction state.
    previous_globals = [0] * 768
    for index, value in initial:
        previous_globals[index] = value
    pending, previous_stack, events, video, errors = [], [], [], [], []
    physical_writes = []
    captured_stores = []
    requests = 0
    pressed = 0
    store = addr["_rgb_dmg_store_video"]
    if rom[store:store+2] != bytes([0x12, 0xc9]):
        raise ValueError("expected LD (DE),A; RET in physical video store")

    commit = addr["_rgb_vm_commit_word"]
    if rom[commit:commit+8] != bytes.fromhex("6b6259507b2272c9"):
        raise ValueError("unrecognized compiled global/stack word store")

    with path.open("rb") as stream:
        gb = PyBoy(stream, window="null", cgb=False, sound_emulated=False, log_level="ERROR")
        gb.set_emulation_speed(0)
        mem = gb.memory

        def memory_words(start, length):
            if not 0xc000 <= start <= start + 2 * length <= layout["static_end"]:
                raise ValueError("reported VM storage outside linked static WRAM")
            return list(struct.unpack("<" + "H" * length, bytes(mem[start:start+2*length]))) if length else []

        def observe(_):
            nonlocal pending, previous_stack, previous_globals
            try:
                (kind, pc, op, joy, bank, region, index, value, globals_ptr, stack_ptr, depth,
                 outcome, exception, n_pass, frame, _) = memory_words(addr["_V02_RECORD"], 16)
                if depth > 64 or len(events) >= 128 or gb.memory[addr["_V02_EVENTS"]] != len(events):
                    raise ValueError("invalid trace record count or stack depth")
                current = memory_words(globals_ptr, 768)
                stack = memory_words(stack_ptr, depth)
                changes = [[i, v] for i, v in enumerate(current) if previous_globals[i] != v]
                if kind == 1:
                    write = None if not region else [{1: "globals", 2: "stack"}[region], index, value]
                    decoded = []
                    for address, byte in physical_writes:
                        if globals_ptr <= address < globals_ptr + 1536:
                            decoded.append(["globals", address - globals_ptr, byte])
                        elif stack_ptr <= address < stack_ptr + 128:
                            decoded.append(["stack", address - stack_ptr, byte])
                        else:
                            raise ValueError("word store outside VM memory")
                    expected = ref["events"][len(events)]["writes"]
                    if decoded != expected:
                        raise ValueError(f"event {len(events)} physical stores: Rust {decoded}, C {expected}"
                                         f" ({name}, opcode {op:#04x})")
                    captured_stores.append(decoded)
                    physical_writes.clear()
                    event = dict(kind="instruction", pc=pc, opcode=op, joy0=joy, script_bank=bank,
                                 context=1, lock=0, stack=previous_stack, write=write)
                elif kind == 2 and not changes and stack == previous_stack:
                    event = dict(kind="scheduler", result=("done", "idle", "busy", "exception")[outcome],
                                 exception=exception)
                else:
                    raise ValueError("invalid scheduler record or unexplained state change")
                event.update(logical_frame=frame, scheduler_pass=n_pass, globals_changed=pending)
                events.append(event)
                previous_globals, previous_stack, pending = current, stack, changes
            except Exception as error:
                errors.append(error)

        def video_store(_):
            regs = gb.register_file
            video.append([regs.D << 8 | regs.E, regs.A, mem[0xff44], mem[0xff41] & 3])

        try:
            if equal_assignments:
                mem[0, origin:origin + len(program)] = list(program)
            gb.hook_register(0, addr["_v02_publish"], observe, None)
            gb.hook_register(0, store, video_store, None)
            def word_store(high):
                regs = gb.register_file
                physical_writes.append([regs.HL, regs.D if high else regs.A])
            gb.hook_register(0, commit + 5, word_store, False)
            gb.hook_register(0, commit + 6, word_store, True)
            for _ in range(300):
                gb.tick(1, False, False)
                if errors:
                    raise errors[0]
                state = mem[addr["_V02_STATE"]]
                if state == 1:
                    if requests >= 2:
                        raise ValueError("unexpected input request")
                    sample = samples[min(requests, len(samples) - 1)]
                    for bit, button in enumerate(BUTTONS):
                        mask = 1 << bit
                        if (sample ^ pressed) & mask:
                            (gb.button_press if sample & mask else gb.button_release)(button)
                    if requests == 0:
                        mem[addr["_V02_CASE"]] = case
                    pressed = sample
                    requests += 1
                    mem[addr["_V02_STATE"]] = 0
                elif state == 2:
                    break
                elif state != 0:
                    raise ValueError(f"cartridge stopped with status {state}")
            else:
                raise ValueError("cartridge timed out")
            if requests != 2 or mem[addr["_V02_EVENTS"]] != len(events):
                raise ValueError("incomplete input or trace")
            COMPARE(events, ref["events"])
            if ([v[:2] for v in video] != [[0x9900, 0x35], [0x9901, 0x76]]
                    or any(not 144 <= ly <= 153 or mode != 1 for _, _, ly, mode in video)
                    or list(mem[0x9900:0x9902]) != [0x35, 0x76]):
                raise ValueError("ordered VBlank writes failed")
        finally:
            gb.stop(save=False)
    return {"case": name, "bytecode_sha256": hashlib.sha256(program).hexdigest(),
            "c_rom_sha256": ref["rom_sha256"], "target_events": events, "physical_stores_by_instruction": captured_stores, "video_writes": video}


def probe_ports(path, layout):
    addr = layout["symbols"]
    samples = [1, 2, 4, 8, 16, 32, 64, 128, 0x11]
    events = []
    request = 0
    held = 0
    with path.open("rb") as stream:
        gb = PyBoy(stream, window="null", cgb=False, sound_emulated=False, log_level="ERROR")
        mem = gb.memory
        gb.set_emulation_speed(0)
        def store(_):
            regs = gb.register_file
            events.append([tick, regs.D << 8 | regs.E, regs.A,
                           mem[0xff44], mem[0xff41] & 3, bool(mem[0xff40] & 0x80)])
        try:
            gb.hook_register(0, addr["_rgb_dmg_store_video"], store, None)
            for tick in range(300):
                gb.tick(1, False, False)
                state = mem[addr["_V02_STATE"]]
                if state == 1:
                    sample = samples[request]
                    for bit, button in enumerate(BUTTONS):
                        if (held ^ sample) & (1 << bit):
                            (gb.button_press if sample & (1 << bit) else gb.button_release)(button)
                    held = sample
                    mem[addr["_V02_CASE"]] = 2
                    mem[addr["_V02_STATE"]] = 0
                    request += 1
                elif state == 2:
                    break
                elif state:
                    raise ValueError(f"port probe stopped with state {state}")
            else:
                raise ValueError("port probe timed out")
            result = list(mem[addr["_V02_PROBE"]:addr["_V02_PROBE"]+48])
            if request != len(samples) or result[:9] != samples:
                raise ValueError("physical joypad samples differ")
            counts = result[12:12 + result[9]]
            if len(counts) < 2 or sum(counts) != 32 or any(n == 0 for n in counts):
                raise ValueError("video batch did not exercise partial resumption")
            expected = [[0x9900 + i, i + 1] for i in range(32)]
            expected += [[0x9920, 0x43], [0xff40, 0], [0x9922, 0x67], [0xff40, 0x91]]
            if [e[1:3] for e in events] != expected or list(mem[0x9900:0x9921]) != [*range(1, 33), 0x43]:
                raise ValueError("port probe modified the wrong tiles")
            if mem[0x9922] != 0x67 or any(on and (mode != 1 or not 144 <= ly <= 153)
                                          for _, _, _, ly, mode, on in events):
                raise ValueError("port probe missed video timing or LCD-off writes")
            from itertools import groupby
            observed = [sum(1 for _ in group) for _, group in groupby(events[:32], key=lambda e: e[0])]
            if observed != counts:
                raise ValueError("reported applied prefixes differ from physical frame stores")
        finally:
            gb.stop(save=False)
    return {"joypad": samples, "writes_per_frame": counts, "observed_video_stores": events}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("rom", type=Path)
    parser.add_argument("layout", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    BOOT["check_emulator"]()
    rom = args.rom.read_bytes()
    BOOT["check_header"](rom, b"RGB V02", 0)
    layout = json.loads(args.layout.read_text())
    results = [run_case(args.rom, layout, i, name, symbol) for i, (name, symbol) in
               enumerate([("stack-and-wait", "_STACK_SCRIPT"), ("input-and-exception", "_INPUT_SCRIPT")])]
    # Keep the original two-case V02 report stable. This independent C trace
    # must also match the two actual byte stores for each equal assignment.
    run_case(args.rom, layout, 1, "input-and-exception", "_INPUT_SCRIPT", equal_assignments=True)
    args.output.write_text(json.dumps({"rom_sha256": hashlib.sha256(rom).hexdigest(),
                                     "cases": results, "port_probe": probe_ports(args.rom, layout)}, indent=2) + "\n")
