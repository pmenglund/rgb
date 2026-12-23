"""Drive both emulators through the real menu. Read only completed frames."""

from contextlib import contextmanager
from hashlib import sha256
from collections import Counter
import json
from pathlib import Path
import runpy
import subprocess
import sys

import numpy as np
from pyboy import PyBoy

ROOT = Path(__file__).resolve().parents[1]
PLATE = runpy.run_path(str(ROOT / "tools/test-pressure-plate.py"))
LANTERN = runpy.run_path(str(ROOT / "tools/test-demo.py"))
RAVEN = runpy.run_path(str(ROOT / "examples/lost-raven-rom/tests/replay.py"))
BUTTONS = RAVEN["BUTTONS"]
sys.path.insert(0, str(ROOT / "examples/lost-raven-rom"))
FONT = runpy.run_path(str(ROOT / "examples/lost-raven-rom/pack.py"))["FONT"]
NAMES = ("lost-raven", "pressure-plate", "lantern-room")


def require(ok, reason):
    if not ok:
        raise AssertionError(reason)


class Pocket:
    def __init__(self, rom, probe, save=None):
        args = [probe, rom] if save is None else [probe, rom, save]
        self.proc = subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        self.frame = self.cycles = self.irq = 0
        self.bank = self.low = None

    def send(self, command):
        self.proc.stdin.write(f"{command}\n".encode())
        self.proc.stdin.flush()

    def tick(self, mask=0):
        self.last = mask
        self.send(mask)
        line = self.proc.stdout.readline()
        require(line, "Pocket stopped")
        (
            self.frame,
            self.cycles,
            self.pc,
            self.low,
            self.bank,
            self.irq,
            self.peak,
            self.lcd,
            self.panic,
        ) = map(int, line.split())
        self.state = self.proc.stdout.read(18)
        self.audio = self.proc.stdout.read(4)

    def screen(self):
        self.send("screen")
        return np.frombuffer(self.proc.stdout.read(160 * 144 * 3), np.uint8).reshape(144, 160, 3)

    def tiles(self):
        self.send("map")
        return np.frombuffer(self.proc.stdout.read(360), np.uint8).reshape(18, 20)

    def close(self):
        self.proc.stdin.close()
        require(self.proc.wait(timeout=5) == 0, "Pocket probe failed")


class Py:
    def __init__(self, rom, _, save=None):
        import io
        self.gb = PyBoy(
            str(rom),
            ram_file=io.BytesIO(save.read_bytes()) if save else None,
            window="null",
            cgb=True,
            sound_emulated=True,
            sound_volume=0,
            log_level="ERROR",
        )
        self.gb.set_emulation_speed(0)
        self.frame = self.mask = self.irq = 0
        self.cycles = self.bank = self.low = None

    def interrupt(self, _):
        require(144 <= self.gb.memory[0xFF44] <= 153, "late VBlank interrupt")
        self.irq += 1

    def tick(self, mask=0):
        self.last = mask
        for i, button in enumerate(BUTTONS):
            if (mask ^ self.mask) & (1 << i):
                (self.gb.button_press if mask & (1 << i) else self.gb.button_release)(button)
        self.mask = mask
        self.gb.tick(1, True, True)
        self.frame += 1
        self.pc = self.gb.register_file.PC
        mem = self.gb.memory
        self.lcd, self.panic = mem[0xFF40], mem[0xC9FF]
        self.state = bytes(mem[0xC900:0xC912])
        self.audio = bytes(mem[a] for a in (0xFF12, 0xFF1A, 0xFF17, 0xFF21))
        self.peak = int(np.abs(self.gb.sound.ndarray.astype(np.int16)).max(initial=0))

    def screen(self):
        return self.gb.screen.ndarray[:, :, :3]

    def tiles(self):
        return np.array(
            [self.gb.memory[0x9800 + y * 32 : 0x9800 + y * 32 + 20] for y in range(18)], np.uint8
        )

    def close(self):
        self.gb.stop(False)


@contextmanager
def session(cls, rom, probe, out, save=None):
    core = cls(rom, probe, save)
    try:
        yield core
    except Exception:
        report = {
            k: getattr(core, k, None)
            for k in ("frame", "pc", "bank", "cycles", "low", "game", "last", "lcd", "panic")
        }
        report.update(
            rom_sha256=sha256(rom.read_bytes()).hexdigest(),
            emulator=cls.__name__,
            state=list(getattr(core, "state", b"")),
            failure=str(sys.exc_info()[1]),
        )
        (out / "failure.json").write_text(json.dumps(report, indent=2) + "\n")
        print(
            out.name,
            cls.__name__,
            "failed on frame",
            core.frame,
            "PC",
            hex(getattr(core, "pc", 0)),
            "bank",
            core.bank,
            file=sys.stderr,
        )
        if core.frame and (cls == Py or core.proc.poll() is None):
            RAVEN["png"](out / "failed.png", core.screen())
        raise
    finally:
        core.close()


def hold(core, mask, count=4):
    for _ in range(count):
        core.tick(mask)


def tap(core, mask):
    hold(core, mask)
    hold(core, 0)


LABELS = {
    "lost-raven": "THE LOST RAVEN",
    "pressure-plate": "PRESSURE PLATE",
    "lantern-room": "LANTERN ROOM",
}


def check_menu(core, games, selected):
    # Independently compare the visible glyph pixels, including empty rows.
    screen = core.screen() >> 3
    expected = np.zeros((144, 160), bool)
    for i, game in enumerate(games):
        for j, letter in enumerate(LABELS[game]):
            bitmap = bytes.fromhex(FONT[letter])
            for y, row in enumerate(bitmap):
                for x in range(5):
                    expected[48 + 16 * i + y, 25 + 8 * j + x] = bool(row & (16 >> x))
    actual = np.all(screen >= 28, axis=2)
    require(np.array_equal(actual[48:88, 16:], expected[48:88, 16:]), f"labels differ: {games}")
    cursor = (screen[48:88, 8:16, 0] >= 28) & (screen[48:88, 8:16, 2] < 16)
    rows = np.flatnonzero(cursor.any(axis=1))
    require(rows.tolist() == list(range(selected * 16, selected * 16 + 7)), f"cursor {rows}")


def boot(core, games):
    for _ in range(240):
        core.tick(128)
        if core.lcd == 0x91 and core.tiles()[6, 1] == 1:
            break
    else:
        raise AssertionError("no menu")
    hold(core, 128)
    hold(core, 0)
    check_menu(core, games, 0)


def select(core, games, game, out, confirm=128):
    core.game = game
    boot(core, games)
    RAVEN["png"](out / f"menu-{type(core).__name__}.png", core.screen())
    for mixed in (12, 8 | 16, 4 | 128):
        hold(core, mixed)
        hold(core, mixed & 12)
        hold(core, 0)
        check_menu(core, games, 0)
    hold(core, 4, 9)
    check_menu(core, games, len(games) - 1)
    hold(core, 0)
    tap(core, 8)
    check_menu(core, games, 0)
    for index in range(games.index(game)):
        tap(core, 8)
        check_menu(core, games, index + 1)
    hold(core, confirm, 6)
    check_menu(core, games, games.index(game))
    for _ in range(90):
        core.tick()
        if game == "lost-raven":
            if core.lcd == 0x97 and core.state[17] >= 2:
                break
        elif (
            core.lcd == 0x91
            and core.tiles()[8, 6] == 2
            and core.tiles()[8, 9] == (8 if game == "pressure-plate" else 0)
        ):
            break
    else:
        raise AssertionError(f"{game} did not start")
    hold(core, 0, 3)
    require(core.bank in (1, None) and not core.panic, "failed handoff")


def neutral(core):
    rgb = core.screen() >> 3
    require(np.all(rgb == rgb[:, :, :1]), "non-neutral shade")
    shades = rgb[:, :, 0]
    levels = [0, 10, 21, 31]
    require(np.isin(shades, levels).all(), "wrong CGB palette")
    return (np.searchsorted(levels, shades) * 85).astype(np.uint8)


def plate(core):
    room = PLATE["ROOM"]
    checks = json.loads((ROOT / "docs/journal/P02/replay.json").read_text())["checks"]
    route = [(None, (6, 8), False, "start"), *PLATE["ROUTE"]]
    require(len(checks) == len(route) == 20, "incomplete Pressure Plate reference")
    for (button, (x, y), opened, label), ref in zip(route, checks):
        expected = np.array([[room["legend"][c] for c in row] for row in room["map"]])
        expected[:, 9] = 1
        expected[8, 9] = 9 if opened else 8
        expected[9, 7] = 11 if opened else 10
        expected[y, x] = 2
        require(
            [label, [x, y], opened] == [ref["checkpoint"], ref["player"], ref["door_open"]],
            "checkpoint metadata differs",
        )
        for mask, count in [(1 << BUTTONS.index(button), 5), (0, 3)] if button else [(0, 0)]:
            hold(core, mask, count)
            require(np.array_equal(core.tiles(), expected), f"plate map {label} mask {mask}")
            require(
                sha256(neutral(core).tobytes()).hexdigest() == ref["screen_sha256"],
                f"plate picture {label} mask {mask}",
            )
    return {"checkpoints": len(checks)}


def lantern(core):
    spec = LANTERN["SPEC"]
    initial = [0, *spec["player"], 0, 0, 0]
    last = spec["replay"][-1]
    states = [initial, initial, *spec["replay"], [0, last[1], last[2], 0, last[4], 0]]
    masks = [s[0] for s in spec["replay"]] + [0, 0]
    require(len(masks) == 66, "incomplete Lantern reference")
    if isinstance(core, Py):
        core.gb.hook_register(0, 0x40, core.interrupt, None)
    for i, mask in enumerate(masks):
        irq = core.irq
        core.tick(mask)
        require(core.irq == irq + 1, f"Lantern VBlank {i} {irq}->{core.irq}")
        expected = LANTERN["background"](states[i + 1])
        actual = core.tiles()
        require(
            np.array_equal(actual, expected),
            f"Lantern map {i} at {np.argwhere(actual != expected)}",
        )
        pixels = LANTERN["picture"](LANTERN["background"](states[i]))
        require(np.array_equal(neutral(core), pixels), f"Lantern picture {i}")
    return {"vblanks": len(masks)}


def raven(core, out, name, short=False):
    for _ in range(100):
        require(core.state[0] == 0, "held Start skipped title")
        if core.state[17] == 82:
            break
        core.tick()
    else:
        raise AssertionError("title timing")
    route = (out / f"{name}.route").read_bytes()
    require(len(route) and len(route) % 18 == 0, "invalid Raven route")
    ref = out / "target/lost-raven" / name
    counts, peaks, samples = Counter(), Counter(), Counter()
    matches = reset = 0

    def compare(label):
        expected = np.frombuffer((ref / f"{label}.rgb").read_bytes(), np.uint8)
        require(
            np.array_equal(core.screen().ravel() >> 3, expected >> 3), f"{name} picture {label}"
        )

    if not short:
        compare("title")
    for i in range(0, len(route), 18):
        mask, *expected = route[i : i + 18]
        seq = core.state[17]
        for _ in range(6):
            core.tick(mask)
            if core.state[17] != seq:
                break
        require(
            core.state == bytes([*expected, (seq + 1) & 255]) and not core.panic,
            f"{name} tick {i // 18} expected {expected}, got {list(core.state)}, prev seq {seq}",
        )
        require(core.bank in (None, 1), "mapper not restored")
        mode, realm, room = expected[:3]
        if short:
            if mode == 2 and room == 1:
                return {"room": 1, "ticks": i // 18 + 1}
            continue
        parts = ((expected[7] >> (2 * realm)) & 3).bit_count()
        label = f"{mode}-{realm}-{room}-{parts}"
        counts[label] += 1
        if counts[label] == {1: 12, 3: 8, 4: 157}.get(mode, 40):
            compare(label)
            matches += 1
        if mode == 2 and expected[9] and reset < 200:
            pulse, wave, harmony, drums = core.audio
            require(pulse & 0xF8 and wave & 0x80 and not (harmony or drums), "stale music on retry")
            reset += 1
        key = f"{mode}-{realm}-{parts}"
        if mode in (2, 4) and samples[key] < 220:
            samples[key] += 1
            peaks[key] = max(peaks[key], core.peak)
        if mode == 3 and counts[label] > 3:
            require(not core.peak, "music during pause")
    require(not short and reset == (200 if name == "retry" else 0), "incomplete Raven route")
    reference = json.loads((ref / "pyboy.json").read_text())
    require(
        matches + 1 == len(list(ref.glob("*.rgb")))
        and matches
        and min(peaks.values()) > 0
        and reference["ticks"] == len(route) // 18,
        f"missing scene or audio {name}",
    )
    return {
        "ticks": len(route) // 18,
        "pictures": matches + 1,
        "continue_checks": reset,
        "peaks": peaks,
    }


def gameplay(core, game, out, route="bare", full=False):
    if game == "lost-raven":
        return raven(core, out, route, not full)
    if game == "pressure-plate":
        return plate(core)
    return lantern(core)


def play(rom, probe, out, games, full):
    results = []
    for game in games:
        routes = ["six", "bare", "return", "retry"] if full and game == "lost-raven" else ["bare"]
        for route in routes:
            for cls in (Py, Pocket):
                with session(cls, rom, probe, out) as core:
                    select(core, games, game, out, 16 if game == "pressure-plate" else 128)
                    stem = (
                        f"{game}-{route}-{cls.__name__}"
                        if game == "lost-raven"
                        else f"{game}-{cls.__name__}"
                    )
                    RAVEN["png"](out / f"{stem}-start.png", core.screen())
                    begin, start_cycles = core.frame, core.cycles
                    result = gameplay(core, game, out, route, full)
                    require(not core.panic, "panic after launch")
                    RAVEN["png"](out / f"{stem}.png", core.screen())
                    result.update(
                        game=game,
                        emulator=cls.__name__,
                        start=begin,
                        frames=core.frame - begin,
                        cycles=core.cycles - start_cycles if core.cycles else None,
                        lowest_sp=core.low,
                        final_bank=core.bank,
                        screenshot=f"{stem}.png",
                    )
                    if game == "lost-raven":
                        result["route"] = route
                    results.append(result)
                    print(stem, core.frame - begin, core.low, flush=True)
                    if cls == Pocket:
                        # Keep this same machine. Across the six ordered pairs
                        # this exercises every transition in both directions.
                        other = games[(games.index(game) + 1) % len(games)]
                        core.send("reset")
                        select(core, games, other, out)
                        check = gameplay(core, other, out)
                        require(core.bank == 1 and not core.panic, f"reset from {game} to {other}")
                        result["reset"] = dict(
                            game=other, lowest_sp=core.low, final_bank=core.bank, **check
                        )
    return results
