"""Exercise cartridge lifetimes in two independent emulators using only the joypad."""

from hashlib import sha256
import io
import json
from pathlib import Path
import runpy
import sys
import zlib

game = runpy.run_path("tools/test-multicart.py")
names, Pocket, Py = (game[k] for k in ("NAMES", "Pocket", "Py"))
hold, tap, require = (game[k] for k in ("hold", "tap", "require"))
spec = game["LANTERN"]["SPEC"]
lamp_x, lamp_y = spec["lantern"]


def wait(core, predicate, label):
    for _ in range(100):
        core.tick()
        if predicate():
            hold(core, 0, 3)
            return
    raise AssertionError(f"timeout waiting for {label}")


def choose(core, row):
    core.game = names[row]
    for _ in range(row):
        tap(core, 8)
    game["check_menu"](core, names, row)
    hold(core, 16)
    game["check_menu"](core, names, row)


def prompt(core, title):
    wait(core, lambda: bytes(core.tiles()[13, 1:1 + len(title)]) == title, title)


def launch(core, row, resume=False):
    choose(core, row)
    if resume:
        prompt(core, b"A RESUME")
        hold(core, 16)
    if row == 0:
        mode = 2 if resume else 0
        wait(core, lambda: core.lcd == 0x97 and core.state[0] == mode and core.state[17] >= 2, "Raven")
        require(core.audio[0] & 0xf8 or core.audio[1] & 0x80, "Raven failed to restart audio")
    else:
        wait(core, lambda: core.lcd == 0x91 and core.tiles()[8, 6] == 2, names[row])
        game["neutral"](core)
        if row == 1:
            require(core.tiles()[8, 9] == (9 if resume else 8), "wrong latch")
            require(core.tiles()[9, 7] == (11 if resume else 10), "wrong switch")
        else:
            require(core.tiles()[lamp_y, lamp_x] == (5 if resume else 3), "wrong light")
    require(core.bank in (None, 1) and not core.panic, "failed launch")


def back(core):
    hold(core, 64, 2)  # Select-first must work even from pause.
    hold(core, 192, 36)
    hold(core, 128, 3)  # A human rarely releases both switches in the same sample.
    wait(core, lambda: core.lcd == 0x91 and core.tiles()[6, 1] == 1, "menu")
    game["check_menu"](core, names, 0)
    irq = core.irq
    hold(core, 0, 4)
    require(core.irq == irq and not core.panic and core.bank in (None, 1), "bad menu handoff")
    require(not core.peak and core.audio == bytes([0, 0x7f, 0, 0]), "stale audio")
    return sha256(core.screen().tobytes()).hexdigest()


def quest(core):
    for mode in (1, 2):
        hold(core, 128)
        wait(core, lambda: core.lcd == 0x97 and core.state[0] == mode, "Raven mode")


def switches(cls, rom, probe, out):
    with game["session"](cls, rom, probe, out) as core:
        game["boot"](core, names)
        menu = sha256(core.screen().tobytes()).hexdigest()
        order = ([0, 1, 2, 0, 2, 1, 0, 0, 1, 1, 2, 2] * 9)[:100 if cls == Pocket else 12]
        starts = {}
        for i, row in enumerate(order):
            launch(core, row)
            if row == 0:
                wait(core, lambda: core.state[17] == 16, "title animation")
            picture = sha256(core.screen().tobytes()).hexdigest()
            require(picture == starts.setdefault(row, picture), f"different restart picture {row} at {i}")
            if i == 0:
                hold(core, 192, 29)
                hold(core, 0, 4)
                require(core.lcd == 0x97 and core.state[0] == 0, "short chord escaped")
                quest(core)
                hold(core, 128)
                wait(core, lambda: core.state[0] == 3, "Start alone pauses")
            elif i == 2:
                for _ in range(3):
                    tap(core, 1)
                hold(core, 16, 1)
            require(back(core) == menu, "palette or menu differs from cold start")
            if i == 11:
                low = core.low
        require(core.low == low, "stack grew after the first complete cycle")
        return dict(returns=len(order), frames=core.frame, lowest_sp=core.low)


def generation(core):
    core.send("generation")
    return int(core.proc.stdout.readline())


def export(core):
    if isinstance(core, Pocket):
        core.send("save")
        return core.proc.stdout.read(8192)
    buf = io.BytesIO()
    core.gb.stop(ram_file=buf)
    return buf.getvalue()


def check_records(raw):
    require(len(raw) == 8192, f"wrong battery size {len(raw)}")
    for row in range(3):
        b = raw[row * 128:row * 128 + 64]
        require(b[:4] == bytes([82, 71, 1, row + 1]) and b[63] == 165, f"missing record {row}")
        require(zlib.crc32(b[:59]) == int.from_bytes(b[59:63], "little"), "CRC mismatch")


def raven_records(cls, rom, probe, out, raw):
    # Independently encode version-1 inputs for the hard-to-reach resume paths.
    path = out / f"{cls.__name__}-raven.ram"
    for realm, runes, lives, flags, mode in [
        (1, 15, 2, 1, 2),   # Checkpoint in the second realm.
        (1, 15, 0, 1, 5),   # One continue left.
        (1, 15, 0, 0, 5),   # Return to the menu from Game Over without continuing.
        (1, 3, 0, 2, 5),    # Continue already spent.
        (1, 3, 0, 10, 6),   # Exhausted.
        (2, 63, 2, 5, 7),   # Credits.
    ]:
        slot = bytearray(64)
        slot[:13] = bytes([82, 71, 1, 1, 1, 0, 0, 0, 4, realm, runes, lives, flags])
        slot[59:63] = zlib.crc32(slot[:59]).to_bytes(4, "little")
        slot[63] = 165
        path.write_bytes(slot + bytes([255]) * 64 + raw[128:])
        with game["session"](cls, rom, probe, out, path) as core:
            game["boot"](core, names)
            choose(core, 0)
            prompt(core, b"A RESUME")
            hold(core, 16)
            wait(core, lambda: core.lcd == 0x97 and core.state[0] == mode, "Raven checkpoint")
            require(list(core.state[1:3]) == [realm, 8 if flags & 1 else 0], "wrong realm or checkpoint")
            require(list(core.state[6:10]) == [lives, runes, flags & 1, (flags >> 1) & 1],
                    "lives, rune mask or continue changed")
            if mode == 5 and flags != 0:
                hold(core, 16)
                wait(core, lambda: core.state[0] == (6 if flags & 2 else 2), "continue decision")
                if not flags & 2:
                    require(list(core.state[6:10]) == [3, 3, 0, 1], "continue failed to clear current runes")
            back(core)
            require(export(core)[128:] == raw[128:], "Raven changed a different title")


def saves(cls, rom, probe, out):
    with game["session"](cls, rom, probe, out) as core:
        game["boot"](core, names)
        for row in range(3):
            if cls == Pocket:
                before = generation(core)
            launch(core, row)
            if row == 0:
                quest(core)
            elif row == 1:
                game["plate"](core)
            else:
                game["lantern"](core)
            back(core)
            if cls == Pocket:
                require(generation(core) > before, f"{names[row]} did not commit progress")
        if cls == Pocket:
            core.send("reset")
            game["boot"](core, names)
            launch(core, 1, True)
            back(core)
        raw = export(core)
    check_records(raw)
    raven_records(cls, rom, probe, out, raw)
    path = out / f"{cls.__name__}.ram"
    path.write_bytes(raw)
    # A different process, with no emulator snapshot, must reconstruct each game.
    with game["session"](cls, rom, probe, out, path) as core:
        game["boot"](core, names)
        for row in (2, 0, 1):
            launch(core, row, True)
            if row == 1:
                for _ in range(4):
                    tap(core, 1)
                require(core.tiles()[8, 10] == 2, "resumed passage blocked")
            back(core)
        choose(core, 1)
        prompt(core, b"A RESUME")
        hold(core, 32)
        prompt(core, b"REPLACE SAVE?")
        hold(core, 32)
        wait(core, lambda: core.tiles()[6, 1] == 1, "cancel")
        launch(core, 1, True)
        back(core)
        choose(core, 1)
        prompt(core, b"A RESUME")
        hold(core, 32)
        prompt(core, b"REPLACE SAVE?")
        hold(core, 16)
        wait(core, lambda: core.tiles()[8, 6] == 2, "new game")
        require(core.tiles()[8, 9] == 8, "new game inherited latch")
        back(core)
        launch(core, 1)
        back(core)
        after = export(core)
    require(raw[:128] == after[:128] and raw[256:] == after[256:], "cross-game save change")
    require(raw[128:256] != after[128:256], "new game failed to commit")
    for index, warning in [(130, b"NEW SAVE VERSION"), (137, b"SAVE UNREADABLE")]:
        damaged = bytearray(raw)
        damaged[index] ^= 4
        path.write_bytes(damaged)
        with game["session"](cls, rom, probe, out, path) as core:
            game["boot"](core, names)
            choose(core, 1)
            prompt(core, warning)
            hold(core, 16)
            wait(core, lambda: core.tiles()[8, 6] == 2, "read-only start")
            tap(core, 1)
            tap(core, 8)
            back(core)
            require(export(core) == damaged, "unrecognized data was overwritten")
    path.write_bytes(raw)
    return dict(reopened=3, raven_variants=6, sha256=sha256(raw).hexdigest(), warnings=2, lowest_sp=core.low)


if __name__ == "__main__":
    task, directory, image = sys.argv[1:]
    out = Path(directory)
    check = {"return": switches, "saves": saves}[task]
    report = {}
    for cls in (Pocket, Py):
        report[cls.__name__] = check(cls, Path(image), out / "pocket-run", out)
        print(cls.__name__, report[cls.__name__], flush=True)
    (out / f"{task}.json").write_text(json.dumps(report, indent=2) + "\n")
