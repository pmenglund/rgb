"""Compare finished pictures with the named slots through both Pocket transports."""

from pathlib import Path
from types import SimpleNamespace
import json
import runpy
import shutil
import subprocess
import sys
import tempfile

import numpy as np
from arcade_agent import headless, named, require

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
matrix = runpy.run_path("tools/test-arcade-matrix.py")
play = runpy.run_path("tools/pocket/test-arcade-play.py")
games = play["MULTICART"]
order = matrix["GAMES"]
spec = games["LANTERN"]["SPEC"]


class Reader:
    def __init__(self, pocket, selected):
        self.pocket = pocket
        self.selected = selected
        self.mask = 0
        self.update = None
        self.current = None
        self.frames = 0

    def step(self, mask=0):
        if mask != self.mask:
            self.pocket.control("set_buttons", "input", buttons=mask)
            self.mask = mask
        if self.current:
            self.pocket.release(self.current)
        self.current = self.pocket.control("step_frame", "frame")
        self.frames += 1
        data = named(self.current)
        if data is None:
            require(self.frames == 1 and self.current["game"]["reason"] == "absent_publication",
                    f"unavailable game at {self.frames}: {self.current['game']}")
            return None
        update = self.current["game"]["game_update"]
        require(self.update is None or update == (self.update + 1) % 65536,
                f"skipped publication at {self.frames}")
        self.update = update
        menu = data["arcade"]
        row = menu["selected_index"]
        ident = order.index(self.selected[row]) + 1
        require(menu["selected_game"] == ident and menu["active_game"] in (0, ident), "wrong title")
        for key in ("raven", "plate", "lantern"):
            if not data[key]["active"]:
                require(not any(data[key].values()), "inactive payload retained values")
        self.data = data
        return data

    def picture(self):
        return self.pocket.screen(self.current)

    def repeat(self, mask, n=3):
        for _ in range(n):
            self.step(mask)

    def row(self, expected):
        require(self.data["arcade"]["selected_index"] == expected, "cursor shifted")
        rgb = np.frombuffer(play["rgb_pixels"](self.picture()), np.uint8).reshape(144, 160, 3)
        games["check_menu"](SimpleNamespace(screen=lambda: rgb), self.selected, expected)

    def select(self, game, phase=1):
        self.row(0)
        row = self.selected.index(game)
        for i in range(row):
            self.repeat(8)
            self.step()
            self.row(i + 1)
        self.repeat(16)
        self.row(row)
        self.repeat(0, 5)
        require(self.data["arcade"]["phase"] == phase, "wrong phase after release")

    def check_plate(self):
        closed, opened = play["known_tiles"]()
        first = None
        for mask in [0, 1, 1, 0, 8, 8, 0, 0]:
            plate = self.step(mask)["plate"]
            require(plate["on_switch"] == ((plate["x"], plate["y"]) == (7, 9)), "switch lag")
            if first is None and plate["door_open"]:
                require(plate["on_switch"], "unexpected first open")
                first = self.frames
            pixels = play["neutral_pixels"](self.picture())
            require(play["doorway"](pixels) == (opened if plate["door_open"] else closed), "door lag")
        require(first is not None, "door never opened")
        return first

    def check_lantern(self):
        initial = [0, *spec["player"], 0, 0, 0]
        for mask, expected in zip([s[0] for s in spec["replay"]] + [0, 0],
                                  [initial, initial, *spec["replay"]], strict=True):
            lamp = self.step(mask)["lantern"]
            fields = [lamp[k] for k in ("x", "y", "light", "script_active")]
            require(fields == [expected[i] for i in (1, 2, 4, 5)], f"Lantern lag at {self.frames}: {fields}")
            pixels = play["neutral_pixels"](self.picture())
            ref = games["LANTERN"]["picture"](games["LANTERN"]["background"](expected))
            require(np.array_equal(ref, pixels), "Lantern picture lag")

    def back(self):
        self.repeat(192, 34)
        self.repeat(0, 6)
        self.row(0)


def inspect(server, cart, folder, selected, save):
    with headless(server, *play["fixture"](cart), folder) as pocket:
        reader = Reader(pocket, selected)
        reader.repeat(0, 6)
        first = None
        for title in selected:
            reader.select(title)
            if title == "pressure-plate":
                first = reader.check_plate()
            elif title == "lantern-room":
                reader.check_lantern()
            else:
                for mode in (1, 2, 3, 2):
                    reader.repeat(128)
                    reader.repeat(0)
                    require(reader.data["raven"]["mode"] == mode, "Raven pause or scene mismatch")
            reader.back()
        if save:
            reader.select("pressure-plate", 2)
            reader.repeat(16)
            reader.repeat(0, 5)
            plate = reader.data["plate"]
            require(plate["active"] and plate["door_open"] and not plate["on_switch"]
                    and (plate["x"], plate["y"]) == (6, 8), "wrong resumed latch")
            require(play["doorway"](play["neutral_pixels"](reader.picture())) == play["known_tiles"]()[1],
                    "resumed door lag")
            for title in ("lantern-room", "lost-raven"):
                reader.back()
                reader.select(title, 2)
                reader.repeat(16)
                reader.repeat(0, 5)
                if title == "lantern-room":
                    lamp = reader.data["lantern"]
                    require(lamp["active"] and lamp["light"] == 2 and not lamp["script_active"], "lamp resume")
                else:
                    require(reader.data["raven"]["mode"] == 2, "Raven resume")
        return dict(games=selected, frames=reader.frames, first_open=first, save=save)


def observer(server, cart):
    api = runpy.run_path("tools/pocket/test-mcp.py", init_globals={"BINARY": server})
    with tempfile.TemporaryDirectory(dir="/tmp") as work:
        base = Path(work)
        path = base / "session"
        config = base / "cart.json"
        rom, descriptor = play["fixture"](cart)
        config.write_text(json.dumps(dict(project="arcade", control=False, start="cart",
            roms=[dict(id="cart", rom=str(rom), descriptor=str(descriptor))])))
        proc = api["launch"]("--local-host", config, path)
        try:
            require(proc.stdout.readline() == b"ready\n", "host failed")
            with api["client"]("--observe", path) as reader:
                reader.command("step_frame", error="forbidden")
                api["send"](proc, "grant")
                api["read"](proc)
                with api["client"]("--control", path) as driver:
                    active = set()
                    for mask in [0]*5 + [8]*3 + [0]*2 + [16]*3 + [0]*6 + [1, 0, 8, 0, 0]:
                        driver.command("set_buttons", buttons=mask)
                        pin = driver.command("step_frame")
                        copy = reader.command("capture", frame=pin["frame"])
                        require(copy["game"] == pin["game"] and copy["screen"] == pin["screen"],
                                "observer changed the captured frame")
                        if state := named(pin):
                            active.add(state["arcade"]["active_game"])
                        driver.release(pin)
                        reader.release(copy)
                    require(active == {0, 2} and state["plate"]["door_open"], "missing observed latch")
            api["send"](proc, "quit")
        finally:
            api["close"](proc)


def main(work, server):
    report = []
    for selected in matrix["ORDERS"] + [order]:
        save = len(report) == 12
        cart, manifest = matrix["build"](work, selected, True, save)
        row = inspect(server, cart, cart / "mcp", selected, save)
        row["rom_sha256"] = manifest["rom_sha256"]
        print(row, flush=True)
        if selected == order:
            observer(server, cart)
            rom, descriptor = play["fixture"](cart)
            base = json.loads(descriptor.read_text())["address"]
            row["timing"] = subprocess.check_output(
                [work / "timing", rom, str(base)], text=True, timeout=30
            ).splitlines()
        if not save:
            shutil.copyfile(work / "bare.route", cart / "bare.route")
            row["controls"] = games["play"](cart / "rgb-multicart.gbc", work / "pocket-run", cart, selected, False)
        report.append(row)
    (work / "inspection.json").write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main(Path(sys.argv[1]), Path(sys.argv[2]))
