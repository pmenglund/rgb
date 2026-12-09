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


def run_target(path, symbols, program, targets, actor=None, observe_events=False, inputs=(0,), ui=False, rtc=False, music=(), save=False, scene=False, update_tail=None, collision=None, video=None, tilemap=None, serial=False, palette=None, sgb=False, link=None, projectile_tail=None, camera=False, dialog=None, audio=None):
    machine = PyBoy(ORACLE["mapper_image"](path, rtc, save, video=="cgb"), window="null", sound_emulated=bool(ui or audio is not None), sound_volume=0, cgb=video=="cgb", log_level="ERROR")
    machine.set_emulation_speed(0)
    hooks = ORACLE["Hooks"](machine)
    mem = machine.memory
    origin = symbols["_NATIVE_PROGRAM"]
    events = []
    calls = []
    passes = []

    def hook_resident(name, callback):
        address = symbols[name]
        hooks.register(int(address >= 0x4000), address, callback, None)

    def actor_address():
        return word(mem, symbols["_NATIVE_ACTORS"]) + 56 * actor

    frame = 0
    pulses = []
    if sgb:
        addr=symbols["_rgb_sgb_pulse"]
        code=bytes(mem[0,addr:addr+16])
        store=code.index(bytes([0xe0,0]))
        hooks.register(0,addr+store,lambda _: pulses.append(machine.register_file.A & 48),None)
    serial_data = []
    def setup(_):
        if serial:
            machine._serial()
            serial_data.clear()
        if audio is not None:
            mem[symbols["_NATIVE_AUDIO_TICKS"]]=audio
            mem[0xff26]=0x80
            for a in (0xff12,0xff17,0xff21,0xff24,0xff25):mem[a]=0
        if dialog is not None:
            a=symbols["_NATIVE_MODAL"]
            mem[a:a+len(dialog)+1]=[len(dialog),*dialog]
            a=symbols["_NATIVE_FONT_TABLE"]
            mem[a:a+2]=list((origin+len(program)-3).to_bytes(2,"little"))
            a=word(mem,symbols["_NATIVE_DIALOG"])
            mem[a+1]=1
        if camera:
            a=word(mem,symbols["_NATIVE_CAMERA"])
            mem[a+8]=63
            mem[a+17:a+21]=[128,0,64,0]
            mem[a+48]=tilemap[1] if tilemap else 0
        if projectile_tail is not None:
            a=word(mem,symbols["_NATIVE_PROJECTILES"])
            mem[a+342:a+345]=[2,17,73]
            addr=word(mem,symbols["_NATIVE_SCENES"])+64
            mem[addr:addr+3]=[1,*(origin+len(program)-projectile_tail).to_bytes(2,"little")]
        if update_tail is not None:
            addr=actor_address()
            mem[addr+44:addr+49]=[1,*(origin+len(program)-update_tail).to_bytes(2,"little"),0,128]
        if collision:
            w,h=collision
            ptr=symbols["_NATIVE_WORLD_MAP"]
            mem[ptr:ptr+6]=[*(origin+len(program)-w*h).to_bytes(2,"little"),w,0,h,0]
        if scene:
            ptr = word(mem, symbols["_NATIVE_SCENES"])+64
            mem[ptr:ptr+3] = [7,0x34,0x56]
        if music:
            addr = symbols["_NATIVE_MUSIC"]
            mem[addr:addr + 1 + len(music)] = [len(music), *music]
        if rtc or save:
            mem[0] = 0x0a
        if ui:
            addr = word(mem, symbols["_NATIVE_UI"])
            mem[addr+5:addr+7] = [2, 4]
            mem[addr+19] = int(ui == "rtl")
            mem[0xff40], mem[0xff26], mem[0xff24] = 0xd1, 0x80, 0
        if video:
            ORACLE["clear_video"](mem,video=="cgb")
            w,h=tilemap or (0,0)
            addr=origin+len(program)-2*w*h
            ptr=symbols["_NATIVE_GFX"]
            mem[ptr:ptr+8]=[*addr.to_bytes(2,"little"),*(addr+w*h).to_bytes(2,"little"),w,0,int(video=="cgb"),0]
        if dialog is not None:
            mem[0xff40]=0xd1
            mem[word(mem,symbols["_NATIVE_UI"])+15]=255
        if palette:
            addr=word(mem,symbols["_NATIVE_PALETTES"])
            mem[addr+132]=1
            mem[addr+134]=int(palette=="black")
            ORACLE["palette_hardware"](mem,video=="cgb",clear=True)
            mem[0xff40]=0xd1
        mem[symbols["_NATIVE_INPUT"]] = inputs[0]
        if actor is not None:
            addr = actor_address() + 22
            mem[addr:addr+16] = [v for i in range(8) for v in (3*i, 3*i+2)]

    entries = []
    def snapshot():
        rec = symbols["_NATIVE_RECORD"]
        pc, op, next_pc, bank, slot, depth, heap, scheduler_pass, lock, context = [word(mem, rec + 2*i) for i in range(10)]
        if depth > 64 or len(events) >= 256:
            raise ValueError("Rust escaped the context or event budget")
        state = dict(pc=pc-origin, opcode=op, next_pc=next_pc-origin, bank=bank,
                           stack=[word(mem, slot+2*i) for i in range(depth)],
                           globals=[word(mem, heap+2*i) for i in range(768)], scheduler_pass=scheduler_pass, lock=lock, context=context)

        if ui:
            addr = word(mem, symbols["_NATIVE_UI"])
            state["ui"] = list(mem[addr:addr+276])
            state["registers"] = [mem[0xff40], mem[0xff24]]
        if observe_events:
            addr = word(mem, symbols["_NATIVE_EVENT_SLOTS"])
            state["event_slots"] = list(mem[addr:addr+96])
        if actor is not None:
            addr = actor_address()
            state["actor"] = list(mem[addr:addr+38])

        if update_tail is not None:
            addr=actor_address()
            base=word(mem,symbols["_NATIVE_ACTORS"])
            heads=word(mem,symbols["_NATIVE_ACTOR_HEADS"])
            links=[word(mem,a) for a in (addr+54,addr+52,heads,heads+2)]
            state["links"]=list(mem[addr+47:addr+51])+[1+(v-base)//56 if v else 0 for v in links]
        if scene:
            ptr=word(mem,symbols["_NATIVE_SCENES"])
            state["scene"] = list(mem[ptr:ptr+68])
        if rtc:
            state["ram_bank"] = mem[symbols["_NATIVE_RAM_BANK"]]
        return state

    def published(_):
        state = snapshot()
        state["entry"] = entries.pop()
        events.append(state)

    try:
        hook_resident("_native_enter", lambda _: entries.append(snapshot()))
        hook_resident("_engine_ready", setup)
        mem[0, origin:origin + len(program)] = list(program)
        hook_resident("_native_publish", published)
        def pass_end(_):
            nonlocal frame
            if mem[symbols["_NATIVE_PASS"]] == 1:
                frame += 1
                mem[symbols["_NATIVE_INPUT"]] = inputs[min(frame, len(inputs) - 1)]
            observed = snapshot()
            observed["result"] = ("done","idle","busy","exception")[mem[symbols["_NATIVE_PASS"]]]
            if observed["result"] == "exception":
                ptr = symbols["_NATIVE_EXCEPTION"]
                observed["exception"] = mem[ptr]
                addr = word(mem,ptr+3)
                observed["payload"] = [mem[ptr+1], *mem[addr:addr+mem[ptr+2]]]
            if audio is not None:
                a=word(mem,symbols["_NATIVE_AUDIO"]);m=word(mem,symbols["_NATIVE_TRACKER"])
                v=list(mem[a:a+15])+list(mem[m:m+8])
                for i in (3,5,12):
                    p=v[i]|(v[i+1]<<8)
                    if origin<=p<origin+len(program):v[i:i+2]=(p-origin).to_bytes(2,"little")
                channel=word(mem,symbols["_NATIVE_CHANNELS"])
                for i in range(4):
                    start=channel+10*i
                    v+=list(mem[start:start+6])
                observed["audio"]=v+[mem[a] for a in (0xff12,0xff17,0xff21,0xff24,0xff25)]
            if dialog is not None:
                a=word(mem,symbols["_NATIVE_DIALOG"])
                observed["dialog"]=list(mem[a:a+7])+list(mem[a+13:a+45])
            if camera:
                a=word(mem,symbols["_NATIVE_CAMERA"])
                observed["camera"]=list(mem[a:a+47])
            if projectile_tail is not None:
                a=word(mem,symbols["_NATIVE_PROJECTILES"])
                observed["projectiles"]=list(mem[a:a+342])
            if link is not None:
                a=word(mem,symbols["_NATIVE_LINK"])
                observed["link_port"]=list(mem[a:a+36])
                if observed["result"]=="idle":
                    for t,kind,*packet in link:
                        if t!=frame: continue
                        if kind==1:
                            mem[a+34]=1
                        else:
                            mem[a+2:a+2+len(packet)]=packet
                            mem[a+35]=1
            if sgb:
                observed["sgb"]=ORACLE["decode_sgb"](pulses)
            if palette:
                addr=word(mem,symbols["_NATIVE_PALETTES"])
                observed["palette"]=list(mem[addr:addr+135])+ORACLE["palette_hardware"](mem,video=="cgb")
            if serial:
                serial_data.extend(map(ord,machine._serial()))
                observed["serial"]=serial_data.copy()
            if video:
                observed["vram"]=ORACLE["video_state"](mem,video=="cgb")
            passes.append(observed)
        hook_resident("_native_pass_end", pass_end)
        for bank, addr in targets:
            hooks.register(bank, addr, calls.append, [bank, addr])
        for _ in range(300):
            hooks.tick()
            if serial:
                serial_data.extend(map(ord,machine._serial()))
            state = mem[symbols["_NATIVE_STATE"]]
            if state == 2:
                return events, calls, passes
            if state == 3:
                raise ValueError(f"Rust cartridge error after {len(events)} instructions")
        raise ValueError(f"Rust timed out after {len(events)} instructions, PC={machine.register_file.PC:04x}")
    finally:
        machine.stop(save=False)


def compare_steps(rust, passes, c_events, c_origin, rust_origin, programs=None):
    c_steps = [e for e in c_events if e["kind"] == "instruction"]
    expected_passes = [e["result"] for e in c_events if e["kind"] == "scheduler"]
    if [p["result"] for p in passes] != expected_passes:
        raise ValueError(f"scheduler mismatch: Rust {passes}, C {expected_passes}")
    if len(c_steps) != len(rust) or not rust or c_events[-1].get("result") not in ("done","exception"):
        raise ValueError("dispatch count or completion differs")
    globals_ = [0]*768
    # A near or far call pushes the linked return address. Map only the
    # actual return sites for this fixture between the two link layouts.
    returns = {}
    for e in c_steps:
        if e["opcode"] == 1 and programs is not None:
            off = e["pc"] + 1
            left, right = (int.from_bytes(code[off:off+2], "big") for code in programs)
            if left != right:
                if left - c_origin != right - rust_origin or not 0 <= left - c_origin < len(programs[0]):
                    raise ValueError("fixture constant differs beyond relocation")
                returns[left] = right
        if e["opcode"] in (0x04, 0x0a):
            site = e["pc"] + (3 if e["opcode"] == 0x04 else 4)
            returns[c_origin + site] = rust_origin + site
    index = 0
    for event in c_events:
        for slot, value in event["globals_changed"]:
            globals_[slot] = returns.get(value, value)
        if event["kind"] == "scheduler":
            scheduler = passes[event["scheduler_pass"]]
            for key in ("exception","payload","scene","actor","ui","event_slots","links","vram","serial","palette","sgb","link_port","projectiles","camera","dialog","audio"):
                if key in event and scheduler.get(key,0) != event[key]:
                    raise ValueError(f"{key} mismatch at pass {event['scheduler_pass']}")
            if "registers" in event and rust[index-1]["registers"] != event["registers"]:
                raise ValueError(f"peripheral register mismatch at pass {event['scheduler_pass']}")
            if passes[event["scheduler_pass"]]["globals"] != globals_:
                raise ValueError(f"global state mismatch at scheduler pass {event['scheduler_pass']}")
            continue
        actual = rust[index]
        if (actual["pc"], actual["opcode"], actual["scheduler_pass"]) != (event["pc"], event["opcode"], event["scheduler_pass"]):
            raise ValueError(f"dispatch mismatch at instruction {index}")
        entry = actual["entry"]
        for key in ("actor", "event_slots", "ui", "ram_bank", "scene","links"):
            if key in event and entry[key] != event[key]:
                raise ValueError(f"{key} mismatch before instruction {index}")
        stack = [returns.get(value, value) for value in event["stack"]]
        if (entry["pc"], entry["stack"], entry["globals"], entry["bank"], entry["lock"], entry["context"]) != (event["pc"], stack, globals_, event["script_bank"], event["lock"], event["context"]):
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
    if len(image) < 65536 or image[0x147] != 0x19 or bank not in (2, 3):
        raise ValueError("expected banked MBC5 Rust base image")
    if any(byte != 0xff for byte in image[offset:offset+len(routine)]):
        raise ValueError("original routine overlaps linked Rust code or data")
    image[offset:offset + len(routine)] = routine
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
    dmg = c_rom, c_symbols, digest
    cgb = ORACLE["load_oracle"](args.oracle / "cgb")
    core_cases = []
    programs = TOOLS.parent / "compatibility/programs"
    cases = json.loads((programs / "core.json").read_text()) + json.loads((programs / "native-audio.json").read_text())
    for case in cases:
        c_rom, c_symbols, _ = cgb if case.get("video") == "cgb" else dmg
        c_program = CORE["assemble"](case["code"], c_symbols["_rgb_program"])
        r_program = CORE["assemble"](case["code"], symbols["_NATIVE_PROGRAM"])
        options = CORE["case_options"](case)
        inputs = case.get("inputs", [0])
        c_trace = ORACLE["trace"](c_rom, c_symbols, c_program, [], inputs,
                                  logical_clock=case.get("logical_clock", False), **options)
        events, _, schedule = run_target(args.target / "rgb-native-rom.gb", symbols, r_program,
                                         [], inputs=inputs, **options)
        try:
            compare_steps(events, schedule, c_trace, c_symbols["_rgb_program"], symbols["_NATIVE_PROGRAM"], (c_program, r_program))
        except ValueError as exc:
            raise ValueError(f"{case['name']}: {exc}") from exc
        if schedule[-1]["result"] != case.get("result","done"):
            raise ValueError(f"incomplete target execution in {case['name']}")
        executed = sorted({e["opcode"] for e in events})
        if not set(case["expect"]) <= set(executed):
            raise ValueError(f"target missed opcode in {case['name']}")
        core_cases.append({"name": case["name"], "dispatches": len(events), "executed": executed})
    report = dict(c_rom_sha256=digest, cgb_rom_sha256=cgb[2], rust_base_sha256=hashlib.sha256(rust_rom).hexdigest(),
                  wait_frames_sha256=hashlib.sha256(routine).hexdigest(), native_entry_hits=hits,
                  instruction_count=len(rust), executed=sorted({e["opcode"] for e in rust}), scheduler_results=[p["result"] for p in passes], core_cases=core_cases,
                  final_globals=globals_[:4], rejected_corrupted_inline=True, c_bytecode=c_code.hex(), rust_bytecode=r_code.hex())
    args.report.write_text(json.dumps(report, indent=2)+"\n")
    print(f"{len(rust)} matching dispatches; entered original wait_frames {hits.count(invoke)} times")


if __name__ == "__main__":
    main()
