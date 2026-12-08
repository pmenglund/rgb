"""Measure P01 production cartridges at physical frame boundaries."""
import hashlib
import json
import re
import runpy
import sys
from pathlib import Path

DEMO = runpy.run_path(str(Path(__file__).with_name("test-demo.py")))
C_BENCH = runpy.run_path(str(Path(__file__).with_name("benchmark-reference.py")))
FRAME = 70224


class FrameMeter:
    def __init__(self, bank, pc, static_end, stack_top, marker):
        self.bank, self.pc = bank, pc
        self.static_end, self.stack_top, self.marker = static_end, stack_top, marker
        self.frames = []

    def arm(self, gb):
        self.entry_sp = gb.register_file.SP
        if not self.static_end < self.entry_sp <= self.stack_top:
            raise ValueError("initial stack pointer outside available WRAM")
        if self.marker is not None:
            gb.memory[self.static_end:self.entry_sp] = [self.marker] * (self.entry_sp-self.static_end)

        def branch(on_carry):
            # Every conditional jump is preceded by one 12-cycle LY load and
            # one 8-cycle comparison. An interrupt between them stays active.
            taken = bool(gb.register_file.F & 0x10) == on_carry
            self.idle += 20 + (12 if taken else 8)

        gb.hook_register(self.bank, self.pc+4, branch, False)
        gb.hook_register(self.bank, self.pc+10, branch, True)

    def begin(self, gb):
        self.start = gb._cycles()
        self.idle = 0

    def end(self, gb):
        ticks = gb._cycles()-self.start
        if abs(ticks-FRAME) > 24 or not 0 < self.idle < ticks:
            raise ValueError(f"unexpected frame or idle timing: {ticks}, {self.idle}")
        active = ticks-self.idle
        # Each edge may split a 32-cycle polling iteration or a 24-cycle instruction.
        self.frames.append(dict(t_cycles=ticks, idle=self.idle, active=active, upper=active+64))

    def finish(self, gb):
        self.deepest = self.entry_sp
        if self.marker is None:
            return
        marked = bytes(gb.memory[self.static_end:self.entry_sp])
        self.deepest = self.static_end + next((i for i,v in enumerate(marked) if v != self.marker), len(marked))
        if self.deepest == self.static_end:
            raise ValueError("stack reached static memory")


def configuration(directory, rust):
    layout = json.loads((directory/"layout.json").read_text()) if rust else DEMO["c_layout"](directory)
    path = directory/("lantern-room.gb" if rust else "rom.gb")
    rom = path.read_bytes()
    op = "fe" if rust else "d6"
    pattern = bytes.fromhex(f"f044{op}9030faf044{op}9038fa")
    if rust:
        sections = layout["sections"]
        static_end = max(a+n for a,n in sections.values() if 0xc000 <= a < 0xe000)
        if sections[".data"][1] or bytes.fromhex("f33100e0") != rom[0x151:0x155]:
            raise ValueError("unexpected Rust startup or initialized RAM")
        top = 0xe000
        text_start, size = sections[".text"]
        index = rom.find(pattern, text_start, text_start+size)
        if index < 0 or rom.count(pattern) != 1:
            raise ValueError("unrecognized Rust LCD polling loops")
        bank, pc = 0, index
        end = max(a+n for a,n in sections.values() if a < 0x4000)
        if rom[end:] != b"\xff" * (len(rom)-end):
            raise ValueError("unexpected cartridge data beyond linked fixed ROM")
        banks = [end] + [0]*7  # reserve all fixed bytes through last occupied byte
        ram_used = sum(n for a,n in sections.values() if 0xc000 <= a < 0xe000)
    else:
        names = C_BENCH["read_map"](directory/"rom.map")
        static_end, top = names["s__HEAP"], names[".STACK"]
        if names["l__HEAP"] or any(k in names for k in ("_malloc","_calloc","_realloc")):
            raise ValueError("dynamic C heap requires separate accounting")
        bank, pc = divmod(names["_room_wait"], 65536)
        index = bank*16384 + pc-0x4000
        if rom[index:index+len(pattern)] != pattern:
            raise ValueError("unrecognized C LCD polling loops")
        usage = {b["name"]:int(b["used"]) for b in json.loads((directory/"usage.json").read_text())["banks"]}
        banks = [usage.get(f"ROM_{n}", 0) for n in range(8)]
        ram_used = sum(v for k,v in usage.items() if k.startswith("WRAM_"))
    free = [n for n,v in enumerate(banks) if v == 0]
    for n in free:
        if rom[n*16384:(n+1)*16384] != bytes([255])*16384:
            raise ValueError("unused ROM bank contains data")
    memory = dict(cartridge_bytes=len(rom), bank_used_bytes=banks, free_banks=free,
                  fixed_free_bytes=16384-banks[0], linked_wram_bytes=ram_used,
                  static_end=static_end, initial_sp=top, initial_gap=top-static_end)
    return path, layout, bank, pc, memory


def measure(directory, rust, golden):
    path, layout, bank, pc, memory = configuration(directory, rust)
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    production = golden["production"]
    known = [production["rust"]] if rust else list(production["c_builds"].values())
    if rust:
        launch = json.loads(Path("docs/journal/B02/script-launch.json").read_text())
        known.append(launch["production"])
    if digest not in [x["rom_sha256"] for x in known]:
        raise ValueError("production ROM differs from P01")
    expected = [dict(row, state=None) for row in golden["frames"]]
    meters = []
    for marker in (None, 0xa5, 0x5a):
        meter = FrameMeter(bank, pc, memory["static_end"], memory["initial_sp"], marker)
        result = DEMO["replay"](path, layout, production=True, observer=meter)
        if result.pop("frames") != expected or result not in known:
            raise ValueError("instrumentation changed P01 gameplay")
        meters.append(meter)
    if not meters[0].frames == meters[1].frames == meters[2].frames or meters[1].deepest != meters[2].deepest:
        raise ValueError("timing or stack observations differ across independent markers")
    memory.update(marker_entry_sp=meters[1].entry_sp, deepest_observed=meters[1].deepest,
                  live_clearance=meters[1].deepest-memory["static_end"])
    return dict(rom_sha256=digest, polling_loop=dict(bank=bank, pc=pc), memory=memory, frames=meters[0].frames)


if __name__ == "__main__":
    golden = json.loads(Path("docs/journal/P01/comparison.json").read_text())
    report = {name:measure(Path(arg), name=="rust", golden) for name,arg in zip(("c","rust"),sys.argv[1:3])}
    Path(sys.argv[3]).write_text(json.dumps(report,indent=2)+"\n")
