"""Attribute emulated SM83 T-cycles in the B02 production and intrinsic cartridges."""
import argparse
import hashlib
import json
import re
import runpy
import subprocess
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
B02 = runpy.run_path(str(TOOLS / "benchmark-demo.py"))
BENCH = runpy.run_path(str(TOOLS / "benchmark-target.py"))
J = TOOLS.parent / "docs/journal"
FUNCTIONS = {"scheduler": "::run_pass::<", "step": "::step::<", "byte": ">>::byte",
             "word": ">>::word", "rom_read": ">::read_rom", "variable": ">::variable",
             "read_word": ">::read_word", "commit_word": "_rgb_vm_commit_word"}


def read(path):
    return json.loads(path.read_text())


def rust_sites(llvm, elf, rom, functions):
    symbols = subprocess.check_output([llvm/"llvm-nm", "-n", "--demangle", elf], text=True)
    lines = [line.split(maxsplit=2) for line in symbols.splitlines()]
    listing = subprocess.check_output([llvm/"llvm-objdump", "-d", elf], text=True)
    calls = re.findall(r"^\s*([a-f0-9]+):\s+cd [a-f0-9]{2} [a-f0-9]{2}\s+call\s+\$([a-f0-9]+)$",listing,re.M)
    sites = {}
    for key, fragment in functions.items():
        address, = [int(a,16) for a, kind, name in lines if kind.lower()=="t" and fragment in name]
        pcs = [int(pc,16) for pc,dest in calls if int(dest,16)==address]
        if not pcs or any(rom[p:p+3]!=b"\xcd"+address.to_bytes(2,"little") for p in pcs):
            raise ValueError("ELF calls disagree with ROM: "+key)
        sites[key] = [(0,p) for p in pcs]
    return sites


def c_sites(directory, rom):
    symbols = B02["C_BENCH"]["read_map"](directory/"rom.map")
    bank, wait = divmod(symbols["_room_wait"],65536)
    code = rom[bank*16384:(bank+1)*16384]
    def find(signature):
        if code.count(signature)!=1:
            raise ValueError("expected unique C call site")
        return [(bank, 0x4000+code.index(signature)+len(signature)-3)]
    def call(name):
        return b"\xcd"+(symbols[name]&65535).to_bytes(2,"little")
    start = symbols["_script_execute"]
    launch = bytes([0x1e,start>>16,0x21])+(start&65535).to_bytes(2,"little")
    return {"launch":find(launch+call("___sdcc_bcall_ehl")), "scheduler":find(call("_script_runner_update")),
            "wait":find(call("_room_wait")), "joy":find(call("_joypad"))}


class Calls:
    """Each run times one family of non-recursive calls including CALL and return."""
    def __init__(self, sites):
        self.sites = sites
        self.start = None
        self.total = self.count = 0
        self.error = None

    def arm(self, gb, clock=None):
        clock = clock or gb._cycles
        for bank, pc in self.sites:
            gb.hook_register(bank, pc, lambda _: self.enter(clock()), None)
            gb.hook_register(bank, pc+3, lambda _: self.leave(clock()), None)

    def enter(self, now):
        if self.start is not None:
            self.error = "overlapping calls of the same kind"
        self.start = now
        self.count += 1

    def leave(self, now):
        if self.start is not None:
            self.total += now-self.start
            self.start = None

    def sample(self, now):
        if self.error:
            raise ValueError(self.error)
        return {"cycles": self.total + (now-self.start if self.start is not None else 0), "calls": self.count}


class GameMeter(B02["FrameMeter"]):
    def arm(self, gb):
        super().arm(gb)
        self.past_idle = self.idle = 0
        self.samples = []
        self.probe.arm(gb, lambda: gb._cycles()-self.past_idle-self.idle)

    def begin(self, gb):
        self.past_idle += self.idle
        super().begin(gb)
        self.before = self.probe.sample(gb._cycles()-self.past_idle)

    def end(self, gb):
        super().end(gb)
        after = self.probe.sample(gb._cycles()-self.past_idle-self.idle)
        self.samples.append({k:v-self.before[k] for k,v in after.items()})


def game(directory, rust, llvm):
    path, layout, bank, wait, memory = B02["configuration"](directory,rust)
    rom = path.read_bytes()
    expected = read(J/"B02/demo.json")
    p01 = read(J/"P01/comparison.json")
    digest = hashlib.sha256(rom).hexdigest()
    pool = [expected["rust"]] if rust else expected["c_builds"].values()
    base, = [r for r in pool if r["rom_sha256"]==digest]
    if rust:
        sites = rust_sites(llvm, directory/"lantern-room.elf", rom, dict(FUNCTIONS,
            launch="___z80_memset_builtin",frame_io=">::end_frame",joy="rgb_target::read_joypad"))
    else:
        sites = c_sites(directory,rom)
    frames = {i:{"active":base["frames"][i]["active"]} for i in range(37,41)}
    for key, pcs in sites.items():
        meter = GameMeter(bank,wait,memory["static_end"],memory["initial_sp"],None)
        meter.probe = Calls(pcs)
        replay = B02["DEMO"]["replay"](path,layout,production=True,observer=meter)
        if replay["frames"] != [dict(f,state=None) for f in p01["frames"]] or meter.frames != base["frames"]:
            raise ValueError("a probe changed gameplay or frame timing: "+key)
        for i, row in frames.items():
            row[key] = meter.samples[i]
    return dict(rom_sha256=digest, frames=frames)


def intrinsic(directory, llvm):
    path = directory/"rgb-bench-rom.gb"
    ref = read(J/"B02/intrinsic.json")
    if hashlib.sha256(path.read_bytes()).hexdigest()!=ref["rom_sha256"]:
        raise ValueError("intrinsic cartridge differs from B02")
    sites = rust_sites(llvm,directory/"rgb-bench-rom.elf",path.read_bytes(),FUNCTIONS)
    result = {}
    for ix,(name,_) in enumerate(BENCH["CASES"]):
        base = ref["workloads"][name]
        profile = {}
        for key, pcs in sites.items():
            probe = Calls(pcs)
            passes = BENCH["measure"](path,read(directory/"symbols.json"),ix,name,base,None,profile=probe.arm)
            if passes != [{k:v for k,v in r.items() if k!="deepest_written"} for r in base["rust_passes"]]:
                raise ValueError("a probe changed workload results or timing: "+name)
            if probe.start is not None:
                raise ValueError("unfinished intrinsic call")
            profile[key] = probe.sample(0)
        result[name] = dict(rust_total=sum(base["frame_cycles"]["rust"]),c_total=sum(base["frame_cycles"]["c"]),
                            functions=profile)
    return result


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    for arg in ("llvm","rust_game","c_game","rust_benchmark","output"):
        p.add_argument(arg,type=Path)
    a = p.parse_args()
    B02["DEMO"]["INPUT"]["boot"]["check_emulator"]()
    result = dict(rust=game(a.rust_game,True,a.llvm),c=game(a.c_game,False,a.llvm),
                  workloads=intrinsic(a.rust_benchmark,a.llvm))
    a.output.write_text(json.dumps(result,indent=2)+"\n")
