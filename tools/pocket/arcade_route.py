"""Verify an arbitrary, unassisted Raven input log after the controller exits.

Run in the trusted grader only. Neither the route generator nor the raw state
probe is available to the player. The final picture must be a replay checkpoint.
"""

from hashlib import sha256
import json
from pathlib import Path
import runpy
import subprocess
import sys

import numpy as np

from arcade_agent import MAX_FRAMES, require


def verify(bundle, rom, work, *, complete=True):
    play = runpy.run_path(str(Path(__file__).with_name("test-arcade-play.py")))
    game = play["MULTICART"]
    manifest = json.loads((bundle / "replay.json").read_text())
    final = manifest["checkpoints"][-1]["frame"]
    require(1 <= final <= MAX_FRAMES, "invalid final checkpoint")
    ticks = []
    previous = bytes(18)
    pocket = game["Pocket"](rom, work / "pocket-run")
    try:
        with (bundle / "frames.jsonl").open() as stream:
            for frame, line in enumerate(stream, 1):
                item = json.loads(line)
                mask = item["buttons"]
                require(item["frame"] == frame <= final and type(mask) is int and 0 <= mask <= 255,
                        "incomplete or invalid applied frame")
                pocket.tick(mask)
                state = item["state"]
                if not state or not state["raven"]["active"]:
                    require(not ticks and (not state or state["arcade"]["phase"] == 0),
                            "unexpected game or lost observation")
                    continue
                require(mask != 192 and not pocket.panic, "return chord or cartridge fault")
                if pocket.state[17] == previous[17]:
                    require(previous == pocket.state, "partial game tick")
                    continue
                require(pocket.state[17] == (previous[17] + 1) % 256, "missed game tick")
                ticks.append((mask, pocket.state, item))
                previous = pocket.state
        require(ticks and ticks[-1][2]["frame"] == final, "missing final tick")
        png = (bundle / f"frame-{final}.png").read_bytes()
        pixels = play["rgb_pixels"](png)
        require(sha256(pixels).hexdigest() == ticks[-1][2]["rgb_sha256"]
                and pocket.screen().tobytes() == pixels, "final observation differs")
    finally:
        pocket.close()

    # Feed the actual tick sequence through the native Rust rules from a cold start.
    expected = subprocess.check_output([work / "routes", "--inputs"],
                                       input=bytes(t[0] for t in ticks), timeout=30)
    require(len(expected) == 18 * len(ticks), "incomplete host trace")
    py = game["Py"](rom, None)
    states = []
    try:
        game["boot"](py, game["NAMES"])
        game["hold"](py, 16)
        for _ in range(90):
            py.tick()
            if py.state[17]:
                break
        for i, (mask, raw, item) in enumerate(ticks):
            require(expected[18*i:18*i+18] == bytes([mask]) + raw[:17], f"host tick {i} differs")
            if i:
                for _ in range(8):
                    py.tick(mask)
                    if py.state[17] == raw[17]:
                        break
            require(py.state == raw and not py.panic, f"PyBoy tick {i} differs")
            current = play["route_state"](raw[:17])
            visible = current
            if states and all(current[k] == states[-1][k] for k in ("mode", "realm", "room")):
                visible = states[-1]
            named = item["state"]["raven"]
            require(all(named[k] == visible[k] for k in named if k not in ("active", "score")),
                    f"named picture {i} differs from host")
            states.append(current)
        require(np.array_equal(py.screen().ravel() >> 3, np.frombuffer(pixels, np.uint8) >> 3),
                "PyBoy final picture differs")
    finally:
        py.close()
    if complete:
        result = play["raven_outcome"](states)
    else:
        require(states[-1]["mode"] == 2 and states[-1]["room"] == 1, "unexpected simulated finish")
        result = {"room": 1}
    return dict(result, ticks=len(ticks), final_frame=final, picture_sha256=sha256(pixels).hexdigest())


if __name__ == "__main__":
    bundle, rom, work = map(Path, sys.argv[1:])
    print(json.dumps(verify(bundle, rom, work)))
