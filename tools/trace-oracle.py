"""Observe an original script executing in the pinned Game Boy C interpreter."""

import argparse
import hashlib
import json
import re
from importlib.metadata import version
from pathlib import Path

from pyboy import PyBoy

ROOT = Path(__file__).resolve().parents[1]
RUNNER = ("done", "idle", "busy", "exception")


class Hooks:
    """Propagate Python callback failures across PyBoy's Cython boundary."""
    def __init__(self, machine):
        self.machine = machine
        self.error = None

    def register(self, bank, address, callback, context):
        def checked(value):
            if self.error is None:
                try:
                    callback(value)
                except Exception as exc:
                    self.error = exc
        self.machine.hook_register(bank, address, checked, context)

    def tick(self):
        self.machine.tick(1, False, False)
        if self.error is not None:
            raise self.error


def read_symbols(path):
    symbols = {}
    for line in path.read_text().splitlines():
        match = re.match(r"\s*([0-9A-Fa-f]{8})\s+(_\w+)\s+", line)
        if match:
            symbols[match[2]] = int(match[1], 16)
    return symbols


def mapper_image(rom, rtc, save=False, color=False):
    if not rtc and not save and not color:
        return str(rom)
    from io import BytesIO
    image = bytearray(rom.read_bytes())
    # Fit an MBC3 + RTC + battery to each independently linked test ROM.
    if rtc or save:
        image[0x147], image[0x149] = (0x10 if rtc else 0x1b), 3
    if color:
        image[0x143] = 0x80
    image[0x14d] = -(sum(image[0x134:0x14d]) + 25) & 255
    image[0x14e:0x150] = ((sum(image[:0x14e]) + sum(image[0x150:])) & 65535).to_bytes(2, "big")
    return BytesIO(image)


def clear_video(mem, color):
    mem[0xff40] = 0x51
    for bank in range(1 + int(color)):
        if color:
            mem[bank, 0x8000:0x9fff] = [0] * 8191
            mem[bank, 0x9fff] = 0
        else:
            mem[0x8000:0xa000] = [0]*8192


def video_state(mem, color):
    out = []
    for bank in range(1 + int(color)):
        data = [*mem[bank, 0x8000:0x9fff], mem[bank, 0x9fff]] if color else mem[0x8000:0xa000]
        out.extend([bank*8192+i,b] for i,b in enumerate(data) if b)
    return out


def decode_sgb(pulses):
    packets = []
    for i in range(0, len(pulses), 260):
        p = pulses[i:i+260]
        if len(p)!=260 or p[:2]!=[0,48] or p[-2:]!=[32,48] or p[3::2]!=[48]*129:
            raise ValueError("incomplete Super Game Boy packet")
        bits = p[2:258:2]
        if any(v not in (16,32) for v in bits):
            raise ValueError("invalid P14/P15 bit")
        packets.append([sum((bits[i+j]==16)<<j for j in range(8)) for i in range(0,128,8)])
    return packets


def palette_hardware(mem, color, clear=False):
    out = []
    for port in range(0xff47,0xff4a):
        if clear: mem[port] = 0
        out.append(mem[port])
    if color:
        for port in (0xff68,0xff6a):
            saved = mem[port]
            for i in range(64):
                mem[port] = i
                if clear: mem[port+1] = 0
                out.append(mem[port+1])
            mem[port] = saved
    return out


def trace(rom, symbols, program, initial, inputs, *, logical_clock=False, actor=None, observe_events=False, ui=False, rtc=False, music=(), save=False, scene=False, update_tail=None, collision=None, video=None, tilemap=None, serial=False, palette=None, sgb=False, link=None, projectile_tail=None, camera=False, dialog=None, audio=None):
    if not 1 <= len(program) <= 256:
        raise ValueError("program must occupy 1 to 256 bytes")
    if version("pyboy") != json.loads((ROOT / "reference/rust-target.json").read_text())["emulator"]["version"]:
        raise ValueError("unexpected PyBoy version")
    machine = PyBoy(mapper_image(rom, rtc, save, video=="cgb"), window="null", sound_emulated=bool(ui or audio is not None), sound_volume=0, cgb=video=="cgb", log_level="ERROR")
    machine.set_emulation_speed(0)
    hooks = Hooks(machine)
    mem = machine.memory
    events = []
    globals_before = [0] * 768
    base = symbols["_rgb_program"]
    heap = symbols["_script_memory"]
    stack_base = None
    frame = 0
    pass_number = 0
    logical_frame = 0
    sampled_frame = -1

    def word(addr):
        return mem[addr] | (mem[addr + 1] << 8)

    def variable_changes():
        current = mem[heap:heap + 1536]
        changes = []
        for index, old in enumerate(globals_before):
            new = current[index * 2] | (current[index * 2 + 1] << 8)
            if old != new:
                changes.append([index, new])
                globals_before[index] = new
        return changes

    # Packed actor_t has a 38-byte prefix through animations, and 56 bytes
    # total in the pinned SDCC build. Verify the stride against the map.
    if actor is not None:
        if not 0 <= actor < 21 or symbols["_actors_active_head"] - symbols["_actors"] != 21 * 56:
            raise ValueError("unexpected actor layout")
        actor_address = symbols["_actors"] + actor * 56

    ui_fields = (("_win_pos_x", 5), ("_text_in_speed", 2), ("_text_render_base_addr", 2),
                 ("_text_scroll_addr", 5), ("_text_sound_mask", 4), ("_hide_sprites", 1),
                 ("_vwf_direction", 1), ("_ui_text_data", 256))
    pulses = []
    if sgb:
        addr=symbols["_sgb_transfer"]
        code=bytes(mem[0,addr:addr+96])
        # LD (C),A inside the linked sender writes to P1 with C=0.
        sites=[i for i,b in enumerate(code[:code.index(0xc9)]) if b==0xe2]
        if len(sites)!=6:
            raise ValueError("unknown C SGB transfer routine")
        def pulse(_):
            if machine.register_file.C != 0: raise ValueError("unexpected SGB register")
            pulses.append(machine.register_file.A & 48)
        for i in sites:
            hooks.register(0,addr+i,pulse,None)
    if dialog is not None:
        # Inject a logical pad sample as joypad() returns inside input_update.
        # The original C code calculates the edge mask from that sample.
        addr=symbols["_input_update"]
        call=bytes([0xcd,*symbols["_joypad"].to_bytes(2,"little")])
        off=bytes(mem[0,addr:addr+32]).index(call)+3
        modal_pos=0
        def sample_modal(_):
            nonlocal modal_pos
            if events:
                machine.register_file.A=dialog[min(modal_pos,len(dialog)-1)]
                modal_pos+=1
        hooks.register(0,addr+off,sample_modal,None)
    if audio:
        # Append calls to the original timer service to the test runner's
        # pass-end marker. Keep its original counter update and return.
        a=symbols["_rgb_pass_end"]
        marker=bytes(mem[0,a:a+8])
        counter=symbols["_rgb_passes"].to_bytes(2,"little")
        if marker!=b"\xfa"+counter+b"\x3c\xea"+counter+b"\xc9":
            raise ValueError("unrecognized reference pass marker")
        calls=(b"\xcd"+symbols["_music_play_isr"].to_bytes(2,"little"))*audio
        body=marker[:-1]+calls+b"\xc9"
        dest=base+256-len(body)
        if base+len(program)>dest: raise ValueError("audio fixture exceeds runner storage")
        mem[0,dest:dest+len(body)]=list(body)
        mem[0,a:a+3]=[0xc3,*dest.to_bytes(2,"little")]
    serial_data = []
    def observe_engine():
        if audio is not None and events[-1]["kind"]=="scheduler":
            a=symbols["_music_current_track_bank"]
            b=symbols["_sfx_play_bank"]
            m=symbols["_hUGE_mute_mask"]
            v=list(mem[a:a+11])+list(mem[b:b+4])+list(mem[m:m+7])+[mem[symbols["_hUGE_current_wave"]]]
            for i in (3,5,12):
                p=v[i]|(v[i+1]<<8)
                if base<=p<base+len(program): v[i:i+2]=(p-base).to_bytes(2,"little")
            for i in range(4):
                start=m+7+16*i
                v+=list(mem[start:start+6])
            events[-1]["audio"]=v+[mem[a] for a in (0xff12,0xff17,0xff21,0xff24,0xff25)]
        if dialog is not None and events[-1]["kind"]=="scheduler":
            fields=(("_text_options",1),("_text_drawn",1),("_text_ff",1),("_vwf_current_font_idx",1),("_vwf_current_font_bank",1),("_vwf_current_font_desc",2),("_vwf_tile_data",32))
            events[-1]["dialog"]=[v for name,n in fields for v in mem[symbols[name]:symbols[name]+n]]
        if camera and events[-1]["kind"]=="scheduler":
            fields=(("_camera_x",8),("_camera_settings",1),("_scroll_x",4),("_scroll_x_min",4),("_scroll_x_max",4),("_scroll_offset_x",2),("_pending_h_x",6),("_parallax_rows",18))
            events[-1]["camera"]=[v for name,n in fields for v in mem[symbols[name]:symbols[name]+n]]
        if projectile_tail is not None and events[-1]["kind"]=="scheduler":
            base_s=symbols["_projectiles"]
            def slot(addr):
                ptr=word(addr)
                return 1+(ptr-base_s)//41 if ptr else 0
            d=symbols["_projectile_defs"]
            values=list(mem[d:d+140])
            for i in range(5):
                p=base_s+41*i
                values += list(mem[p:p+39])+[slot(p+39)]
            events[-1]["projectiles"]=values+[slot(symbols["_projectiles_active_head"]),slot(symbols["_projectiles_inactive_head"])]
        if link is not None and events[-1]["kind"]=="scheduler":
            fields=(("_link_operation_mode",1),("_exchange_state",1),("_link_packet",32),("_link_packet_sent",1),("_link_packet_received",1))
            events[-1]["link_port"]=[v for name,n in fields for v in mem[symbols[name]:symbols[name]+n]]
        if sgb and events[-1]["kind"] == "scheduler":
            events[-1]["sgb"] = decode_sgb(pulses)
        if palette and events[-1]["kind"] == "scheduler":
            fields = (("_BkgPalette",64),("_SprPalette",64),("_DMG_palette",3),("_fade_running",1),("_fade_frames_per_step",1),("_fade_timer",1),("_fade_style",1))
            events[-1]["palette"] = [v for name,n in fields for v in mem[symbols[name]:symbols[name]+n]] + palette_hardware(mem,video=="cgb")
        if serial and events[-1]["kind"] == "scheduler":
            serial_data.extend(map(ord,machine._serial()))
            events[-1]["serial"] = serial_data.copy()
        if video and events[-1]["kind"]=="scheduler":
            events[-1]["vram"]=video_state(mem,video=="cgb")
        if update_tail is not None:
            start=symbols["_actors"]
            def actor_link(ptr): return 1+(ptr-start)//56 if ptr else 0
            events[-1]["links"] = list(mem[actor_address+47:actor_address+51]) + [actor_link(word(addr)) for addr in (actor_address+54,actor_address+52,symbols["_actors_active_head"],symbols["_actors_inactive_head"])]
        if scene:
            addr = symbols["_scene_stack"]
            current = symbols["_current_scene"]
            depth = (word(symbols["_scene_stack_ptr"]) - addr) // 8
            events[-1]["scene"] = list(mem[addr:addr+64]) + list(mem[current:current+3]) + [depth]
            if events[-1].get("result") == "exception":
                a = word(symbols["_vm_exception_params_offset"])
                n = mem[symbols["_vm_exception_params_length"]]
                events[-1]["payload"] = [mem[symbols["_vm_exception_params_bank"]],*mem[a:a+n]]
        if rtc:
            events[-1]["ram_bank"] = mem[symbols["__current_ram_bank"]]
        if ui:
            events[-1]["ui"] = [v for symbol, size in ui_fields for v in mem[symbols[symbol]:symbols[symbol]+size]]
            if events[-1]["kind"] == "scheduler":
                events[-1]["registers"] = [mem[0xff40], mem[0xff24]]
        if observe_events:
            fields = (("_input_events", 40), ("_input_slots", 8), ("_timer_events", 20),
                      ("_timer_values", 8), ("_music_events", 20))
            events[-1]["event_slots"] = [
                value for symbol, size in fields for value in mem[symbols[symbol]:symbols[symbol]+size]
            ]
        if actor is not None:
            events[-1]["actor"] = list(mem[actor_address:actor_address + 38])

    def step(_):
        nonlocal sampled_frame, stack_base
        if not events:
            if serial:
                machine._serial()
                serial_data.clear()
            if camera:
                mem[symbols["_camera_settings"]]=63
                a=symbols["_scroll_x_max"]
                mem[a:a+4]=[128,0,64,0]
                a=symbols["_parallax_rows"]
                mem[a:a+18]=[0]*18
            if projectile_tail is not None:
                start=symbols["_projectiles"]
                def put_word(addr,value):
                    mem[addr:addr+2]=list(value.to_bytes(2,"little"))
                for i in range(5):
                    put_word(start+i*41+39,start+(i-1)*41 if i else 0)
                put_word(symbols["_projectiles_inactive_head"],start+4*41)
                mem[symbols["_current_scene"]]=1
                put_word(symbols["_current_scene"]+1,base+len(program)-projectile_tail)
                mem[symbols["_sprites_len"]]=2
                a=symbols["_scene_sprites_base_tiles"]
                mem[a:a+2]=[17,73]
            if update_tail is not None:
                mem[actor_address+44:actor_address+49]=[1,*(base+len(program)-update_tail).to_bytes(2,"little"),0,128]
            if collision:
                w,h=collision
                ptr=symbols["_collision_ptr"]
                mem[ptr:ptr+2]=list((base+len(program)-w*h).to_bytes(2,"little"))
                mem[symbols["_image_tile_width"]],mem[symbols["_image_tile_height"]],mem[symbols["_collision_bank"]]=w,h,0
            if scene:
                ptr = symbols["_scene_stack_ptr"]
                mem[ptr:ptr+2] = list(symbols["_scene_stack"].to_bytes(2,"little"))
                ptr = symbols["_current_scene"]
                mem[ptr:ptr+3] = [7,0x34,0x56]
            if save:
                ptr = symbols["_save_signature"]
                if bytes(mem[ptr:ptr+4]) != b"SAVE":
                    raise ValueError("unexpected oracle save signature")
                bank, ptr = divmod(symbols["_save_points"],65536)
                size = 6
                while mem[bank,ptr] or mem[bank,ptr+1]:
                    size += 3 + mem[bank,ptr+2] + (mem[bank,ptr+3] << 8)
                    ptr += 5
                if size != 5325:
                    raise ValueError("unexpected oracle save block layout")
                mem[0] = 10
                addr = symbols["_save_blob_size"]
                mem[addr:addr+2] = list(size.to_bytes(2,"little"))
            if music:
                head = tail = 0
                for data in music:
                    head = (head + 1) & 3
                    if head == tail:
                        tail = (tail + 1) & 3
                    mem[symbols["_routine_queue"] + head] = data
                mem[symbols["_routine_queue_head"]] = head
                mem[symbols["_routine_queue_tail"]] = tail
            if rtc:
                mem[0] = 0x0a
                mem[symbols["__current_ram_bank"]] = 0
            if ui:
                for symbol, size in ui_fields:
                    mem[symbols[symbol]:symbols[symbol]+size] = [0] * size
                mem[symbols["_vwf_direction"]] = int(ui == "rtl")
                mem[symbols["_text_in_speed"]] = 2
                mem[symbols["_text_out_speed"]] = 4
                mem[0xff40], mem[0xff26], mem[0xff24] = 0xd1, 0x80, 0
            if actor is not None:
                mem[actor_address:actor_address + 38] = [0] * 22 + [v for i in range(8) for v in (3*i, 3*i+2)]
            for index, value in initial:
                if not 0 <= index < 768 or not 0 <= value <= 65535:
                    raise ValueError("initial global outside the VM word range")
                mem[heap + 2 * index] = value & 255
                mem[heap + 2 * index + 1] = value >> 8
                globals_before[index] = value
            if video:
                clear_video(mem,video=="cgb")
                mem[symbols["__is_CGB"]]=int(video=="cgb")
                mem[symbols["_overlay_priority"]], mem[symbols["_text_palette"]]=128,3
                mem[symbols["_allocated_sprite_tiles"]]=16
            if audio is not None:
                a=symbols["_music_current_track_bank"];mem[a:a+11]=[255]+[0]*10
                a=symbols["_sfx_play_bank"];mem[a:a+4]=[255,0,0,0]
                a=symbols["_hUGE_mute_mask"];mem[a:a+7]=[0]*7
                mem[symbols["_hUGE_current_wave"]]=0
                mem[0xff26]=0x80
                for a in (0xff12,0xff17,0xff21,0xff24,0xff25): mem[a]=0
            if dialog is not None:
                table=symbols["_ui_fonts"]
                mem[0,table:table+3]=list(program[-3:])
                for name,n in (("_text_options",1),("_text_drawn",1),("_text_ff",1),("_vwf_current_font_desc",8),("_vwf_current_font_idx",1),("_vwf_current_font_bank",1),("_vwf_tile_data",32)):
                    a=symbols[name]
                    mem[a:a+n]=[0]*n
                mem[symbols["_text_drawn"]]=1
                mem[symbols["_text_sound_bank"]]=255
                mem[0xff40]=0xd1
            if palette:
                for name,n in (("_BkgPalette",64),("_SprPalette",64),("_DMG_palette",3)):
                    a=symbols[name]
                    mem[a:a+n]=[0]*n
                mem[symbols["_fade_style"]]=int(palette=="black")
                mem[symbols["_fade_frames_per_step"]]=1
                mem[symbols["_fade_timer"]]=mem[symbols["_fade_running"]]=0
                palette_hardware(mem, video=="cgb",clear=True)
                mem[0xff40]=0xd1
            if tilemap:
                w,h=tilemap
                ptr=base+len(program)-2*w*h
                for symbol,value in (("_image_ptr",ptr),("_image_attr_ptr",ptr+w*h)):
                    a=symbols[symbol]
                    mem[a:a+2]=list(value.to_bytes(2,"little"))
                mem[symbols["_image_tile_width"]],mem[symbols["_image_tile_height"]]=w,h
                mem[symbols["_image_bank"]],mem[symbols["_image_attr_bank"]]=1,1
        if sampled_frame != logical_frame:
            for t,kind,*packet in link or ():
                if t!=logical_frame: continue
                if kind==1:
                    mem[symbols["_link_packet_sent"]]=1
                else:
                    a=symbols["_link_packet"]
                    mem[a:a+len(packet)]=packet
                    mem[symbols["_link_packet_received"]]=1
            sample = inputs[min(logical_frame, len(inputs) - 1)]
            mem[symbols["_joypads"] + 1] = sample
            mem[symbols["_last_joy"]] = inputs[min(logical_frame - 1, len(inputs) - 1)] if logical_frame else 0
            mem[symbols["_frame_joy"]] = sample
            if dialog is not None:
                mem[symbols["_joy_pressed"]]=sample & ~mem[symbols["_last_joy"]]
            sampled_frame = logical_frame
        ctx = machine.register_file.D << 8 | machine.register_file.E
        pc = word(ctx) - base
        sp, bottom = word(ctx + 8), word(ctx + 10)
        stack_base = bottom
        if not 0 <= pc < len(program) or not 0 <= sp - bottom <= 128 or (sp - bottom) % 2:
            raise ValueError("C interpreter escaped the fixture or its context stack")
        if len(events) >= 4096:
            raise ValueError("instruction trace exceeded its event budget")
        events.append(dict(kind="instruction", scheduler_pass=pass_number, emulator_frame=frame,
                           logical_frame=logical_frame, joy0=mem[symbols["_joypads"] + 1],
                           context=mem[ctx + 12], script_bank=mem[ctx + 2], pc=pc,
                           opcode=mem[0, base + pc],
                           writes=[] if mem[0, base + pc] in (0, 1, 2, 9, 0x13, 0x14, 0x18, 0x27, 0x54) else None,
                           stack=[word(a) for a in range(bottom, sp, 2)],
                           globals_changed=variable_changes(), lock=mem[symbols["_vm_lock_state"]]))

        observe_engine()

    def pass_end(_):
        nonlocal pass_number, logical_frame
        result = RUNNER[mem[symbols["_rgb_result"]]]
        events.append(dict(kind="scheduler", scheduler_pass=pass_number, emulator_frame=frame,
                           logical_frame=logical_frame, result=result, exception=mem[symbols["_vm_exception_code"]],
                           globals_changed=variable_changes()))
        observe_engine()
        pass_number += 1
        if result == "idle":
            logical_frame += 1

    # Offsets in the pinned SDCC output, checked against the actual store
    # opcode before registering a breakpoint. The CPU then executes the store.
    def store_byte(opcode):
        registers = machine.register_file
        if opcode == 0x12:  # LD (DE),A
            addr, value = registers.D << 8 | registers.E, registers.A
        elif opcode == 0x02:  # LD (BC),A
            addr, value = registers.B << 8 | registers.C, registers.A
        else:  # LD (HL+),A or LD (HL),B
            addr = registers.HL
            value = registers.A if opcode == 0x22 else registers.B
        if heap <= addr < heap + 1536:
            region, offset = "globals", addr - heap
        elif stack_base is not None and stack_base <= addr < stack_base + 128:
            region, offset = "stack", addr - stack_base
        else:
            raise ValueError("script write outside the observed globals and stack")
        events[-1]["writes"].append([region, offset, value])

    def sample_clock(_):
        # An explicit input for rate-limit comparisons, analogous to joypad
        # injection. Preserve the C implementation of the rate calculation.
        addr = symbols["_sys_time"]
        mem[addr] = logical_frame & 255
        mem[addr + 1] = (logical_frame >> 8) & 255

    try:
        if logical_clock:
            bank, address = divmod(symbols["_vm_rate_limit_const"], 65536)
            hooks.register(bank, address, sample_clock, None)
        for symbol, offset, opcode in (
            ("_vm_push", 28, 0x12), ("_vm_push", 31, 0x12),
            ("_vm_set", 100, 0x22), ("_vm_set", 101, 0x70),
            ("_vm_set_const", 39, 0x02), ("_vm_set_const", 42, 0x02),
            ("_vm_input_get", 47, 0x02), ("_vm_input_get", 50, 0x02),
        ):
            bank, address = divmod(symbols[symbol], 65536)
            if mem[bank, address + offset] != opcode:
                raise ValueError(f"unexpected store in {symbol}+{offset}")
            hooks.register(bank, address + offset, store_byte, opcode)
        if base + 256 > 0x4000:
            raise ValueError("expected fixture storage in fixed ROM")
        mem[0, base:base + len(program)] = list(program)
        hooks.register(0, symbols["_VM_STEP"], step, None)
        hooks.register(0, symbols["_rgb_pass_end"], pass_end, None)
        for frame in range(1, 301):
            hooks.tick()
            if serial:
                serial_data.extend(map(ord,machine._serial()))
            if events and mem[symbols["_rgb_finished"]] == 1:
                break
        else:
            raise ValueError("C oracle did not finish within 300 frames")
    finally:
        machine.stop(save=False)
    return events


def check(events, expected):
    if len(events) != len(expected):
        raise ValueError(f"expected {len(expected)} events, observed {len(events)}")
    for index, (event, fields) in enumerate(zip(events, expected)):
        observed_fields = set(event) - {"emulator_frame"}
        if set(fields) != observed_fields:
            raise ValueError(f"event {index} expected fields differ from the trace contract")
        for key, wanted in fields.items():
            if event.get(key) != wanted:
                raise ValueError(f"event {index}, {key}: expected {wanted}, observed {event.get(key)}")


def load_oracle(build):
    rom = build / "rom.gb"
    symbols = read_symbols(build / "rom.map")
    digest = hashlib.sha256(rom.read_bytes()).hexdigest()
    lock = json.loads((ROOT / "reference/oracle/builds.json").read_text())
    relevant = {name: symbols[name] for name in lock["symbols"]}
    if relevant != lock["roms"].get(digest):
        raise ValueError("unrecognized C oracle ROM or mismatched linker symbols")
    return rom, symbols, digest


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("build", type=Path, help="directory containing the C oracle ROM and linker map")
    parser.add_argument("fixture", type=Path)
    parser.add_argument("--check", action="store_true", help="compare observed events with the fixture")
    args = parser.parse_args()
    rom, symbols, digest = load_oracle(args.build)
    fixture = json.loads(args.fixture.read_text())
    program = bytes.fromhex(fixture["bytecode"])
    initial = fixture.get("initial_globals", [])
    inputs = fixture.get("joy0_by_frame", [0])
    if not inputs or any(type(value) is not int or not 0 <= value <= 255 for value in inputs):
        raise ValueError("expected a nonempty sequence of joypad bytes")
    events = trace(rom, symbols, program, initial, inputs)
    if args.check:
        check(events, fixture["expected"])
    print(json.dumps(dict(schema_version=1, fixture=fixture["id"],
                          rom_sha256=digest, initial_globals=initial, rng_seed=1, joy0_by_frame=inputs,
                          bytecode=program.hex(), events=events), indent=2))


if __name__ == "__main__":
    main()
