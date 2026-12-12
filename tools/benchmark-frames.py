"""Profile both production games using emulator hooks on the linked code."""
import hashlib
import json
import runpy
import subprocess
import sys
import tempfile
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
BENCH = runpy.run_path(str(TOOLS / "benchmark-demo.py"))
PLATE = runpy.run_path(str(TOOLS / "test-pressure-plate.py"))


class Profile(BENCH["FrameMeter"]):
    def __init__(self, elf, llvm, marker):
        def inspect(tool, option):
            return subprocess.check_output([llvm / tool, option, elf], text=True).splitlines()

        self.symbols = {f[2]: int(f[0], 16) for line in inspect("llvm-nm", "-n")
                        if len(f := line.split()) == 3}
        sections = {f[0]: (int(f[2]), int(f[1])) for line in inspect("llvm-size", "-A")
                    if len(f := line.split()) == 3 and f[1].isdigit() and f[2].isdigit()}
        self.rom = elf.with_suffix(".gb").read_bytes()
        loop = bytes.fromhex("f044fe9030faf044fe9038fa")
        if self.rom.count(loop) != 1 or self.rom[0x151:0x155] != bytes.fromhex("f33100e0"):
            raise ValueError("unexpected startup or frame poll")
        self.fixed = max(a+n for a, n in sections.values() if a < 0x4000)
        self.wram = sum(n for a, n in sections.values() if 0xc000 <= a < 0xe000)
        end = max(a+n for a, n in sections.values() if 0xc000 <= a < 0xe000)
        super().__init__(0, self.rom.index(loop), end, 0xe000, marker)
        self.costs = {}
        self.starts = {}
        self.stores = []
        self.errors = []

    def arm(self, gb):
        super().arm(gb)
        if self.marker is None:
            return

        def symbol(fragment):
            [address] = [a for name, a in self.symbols.items() if fragment in name]
            return address

        def mark(key):
            self.starts[key] = gb._cycles()

        def finish(key):
            if key not in self.starts:
                self.errors.append(key)
                return
            self.costs[key] = self.costs.get(key, 0) + gb._cycles() - self.starts.pop(key)

        # Frame boundaries fall inside the poll. Count active work from its
        # exit through the write loop, including the call to read_joypad.
        gb.hook_register(0, self.pc + 12, mark, "video_loop")

        def start(key):
            if key == "joypad":
                finish("video_loop")
            mark(key)

        def measure(key, fragment):
            address = symbol(fragment)
            gb.hook_register(0, address, start, key)
            call = b"\xcd" + address.to_bytes(2, "little")
            for i in range(self.fixed - 3):
                if self.rom.startswith(call, i):
                    gb.hook_register(0, i + 3, finish, key)

        measure("joypad", "11read_joypad")
        if any("11move_player" in name for name in self.symbols):
            measure("movement_and_collision", "11move_player")
        else:
            measure("tile_lookups", "4tile")
            measure("script", "10fixed_pass")

        def store(_):
            r = gb.register_file
            if not 144 <= gb.memory[0xff44] <= 153 or gb.memory[0xff41] & 3 != 1:
                self.errors.append("production store outside VBlank")
            self.stores.append([len(self.frames), r.D << 8 | r.E, r.A])

        gb.hook_register(0, symbol("_rgb_dmg_store_video"), store, None)


def measure(llvm, game, elf, production):
    results = []
    for marker in (None, 0xa5, 0x5a):
        meter = Profile(elf, llvm, marker)
        rom = elf.with_suffix(".gb")
        if game == "lantern":
            layout = json.loads((elf.parent / "layout.json").read_text())
            result = BENCH["DEMO"]["replay"](rom, layout, production=True, observer=meter)
            frames = result.pop("frames")
            expected = json.loads(Path("docs/journal/P01/comparison.json").read_text())["frames"]
            if frames != [dict(row, state=None) for row in expected]:
                raise ValueError("Lantern replay changed")
        else:
            with tempfile.TemporaryDirectory() as tmp:
                PLATE["replay"](rom, Path(tmp), observer=meter)
                result = json.loads((Path(tmp) / "replay.json").read_text())
                original = json.loads(Path("docs/journal/P02/replay.json").read_text())
                if result.pop("checks") != original["checks"] or result.pop("directions") != original["directions"]:
                    raise ValueError("Pressure Plate replay changed")
        if result != production or meter.errors or meter.starts:
            raise ValueError(f"{game}: image or probe mismatch {result}, {meter.errors}, {meter.starts}")
        results.append(meter)
    control, a, b = results
    if not control.frames == a.frames == b.frames or (a.deepest, a.costs, a.stores) != (b.deepest, b.costs, b.stores):
        raise ValueError(f"{game}: probes changed timing or markers disagree")
    if a.costs.get("joypad", 0) <= 0 or a.costs.get("video_loop", 0) <= 0:
        raise ValueError(f"{game}: missing I/O timing hooks")
    active = [r["active"] for r in a.frames]
    return dict(**production, frames=len(active), active=sum(active), peak=max(active), costs=a.costs,
                polling=sum(r["idle"] for r in a.frames), fixed=a.fixed, wram=a.wram,
                stack=a.stack_top - a.deepest, stores=len(a.stores),
                store_sequence_sha256=hashlib.sha256(json.dumps(a.stores).encode()).hexdigest())


if __name__ == "__main__":
    llvm, lantern, plate, output = map(Path, sys.argv[1:5])
    journal = Path("docs/journal")
    control = "--v08" in sys.argv
    revision = "V08" if control else Path("reference/vm-revision").read_text().strip()
    room = json.loads((journal / revision / "roms.json").read_text())["game"]
    build = json.loads((journal / "V09/plate.json").read_text())["production"]
    if control:
        original = json.loads((journal / "P02/replay.json").read_text())
        build = {k: original[k] for k in ("rom_sha256", "boot_frame")}
    results = {"lantern": measure(llvm, "lantern", lantern, room),
               "plate": measure(llvm, "plate", plate, build)}
    if not control:
        baseline = json.loads((journal / "V09/control.json").read_text())
        for game, row in results.items():
            old = baseline[game]
            if any(row[k] != old[k] for k in ("store_sequence_sha256", "frames", "stores")):
                raise ValueError(f"{game}: frame or physical write sequence changed")
            if row["active"] >= old["active"] or row["peak"] > old["peak"] or row["wram"] > old["wram"]:
                raise ValueError(f"{game}: frame or memory regression")
    output.write_text(json.dumps(results, indent=2) + "\n")
