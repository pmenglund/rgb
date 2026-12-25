"""Power-cycle Ember Vault using only normal input and a private PyBoy RAM stream."""
# SPDX-License-Identifier: MIT
import io
import json
import os
import runpy
import subprocess
import tempfile
import time
from pathlib import Path
import sys

import numpy as np
from pyboy import PyBoy
from game_inspection import load_layout, read_state


def verify_saves(game, slug):
    path = game / "target/inspection" / (slug + ".gb")
    rom = path.read_bytes()
    assert rom[0x147:0x14a] == bytes([0x1b, 0, 2])
    layout = load_layout(path.with_suffix(".inspect.json"), rom)
    route = json.loads((game / "tests/smoke.json").read_bytes())

    def boot(battery):
        gb = PyBoy(io.BytesIO(rom), ram_file=io.BytesIO(battery), window="null",
                   sound_emulated=True, sound_volume=0, log_level="ERROR")
        for _ in range(600):
            gb.tick()
            if read_state(gb, layout):
                return gb
        raise ValueError("Checkpoint failed to boot")

    def power_off(gb):
        out = io.BytesIO()
        gb.stop(ram_file=out)
        assert len(out.getvalue()) == 8192
        return out.getvalue()

    def state(gb):
        return read_state(gb, layout)["state"]

    def play(gb, steps):
        peak = 0
        for step in steps:
            for button in step.get("buttons", []):
                gb.button_press(button)
            for _ in range(step["frames"]):
                gb.tick(1, True, True)
                peak = max(peak, int(np.abs(gb.sound.ndarray.astype(np.int16)).max(initial=0)))
            for button in step.get("buttons", []):
                gb.button_release(button)
        return peak

    gb = boot(bytes([255]) * 8192)
    assert play(gb, route[:5]) == 0
    pickup = play(gb, route[5:7])
    assert pickup > 0 and state(gb)["has_key"]
    assert play(gb, [{"buttons": ["select"], "frames": 6}, {"frames": 20}]) > 0
    saved = state(gb)
    key = power_off(gb)
    gb = boot(key)
    for field in ("room_id", "player_x", "player_y", "has_key", "hits"):
        assert state(gb)[field] == saved[field], field
    power_off(gb)

    gb = boot(key)
    # The bat restarts its patrol on boot. Wait for a safe crossing.
    play(gb, [{"frames": 12}])
    opened = play(gb, route[7:13])
    win = play(gb, route[13:15])
    assert opened and win and state(gb)["won"] and state(gb)["best"] == 9, state(gb)
    victory = power_off(gb)
    gb = boot(victory)
    assert state(gb)["won"] and state(gb)["best"] == 9
    play(gb, [{"buttons": ["b"], "frames": 6}])
    assert list(gb.memory[0x9805:0x980e]) == [11] * 9
    play(gb, [{"frames": 6}])
    assert list(gb.memory[0x9805:0x980e]) == [1] * 9
    play(gb, route[15:])
    gb = boot(power_off(gb))
    assert state(gb)["best"] == 9 and not state(gb)["won"] and state(gb)["room_id"] == 0
    power_off(gb)

    # Damage only the newer record. The earlier key checkpoint must survive.
    damaged = bytearray(victory)
    damaged[3] ^= 1
    gb = boot(damaged)
    assert state(gb)["has_key"] and not state(gb)["won"]
    power_off(gb)
    gb = boot(bytes(8192))
    ambush = json.loads((game / "tests/ambush.json").read_bytes())
    hit = play(gb, ambush)
    assert hit and state(gb)["hits"] == 1
    power_off(gb)
    print(f"Verified battery recovery, score and sound peaks {pickup}/{opened}/{win}/{hit}", flush=True)


def verify_player(game, slug):
    """Exercise the actual launcher, including a watcher stop and a normal quit."""
    driver = Path(__file__).resolve().with_name("test-live-screen.py")
    events = runpy.run_path(str(driver))
    pixels, send = events["screen_pixels"], events["send"]
    env = dict(os.environ, SDL_VIDEODRIVER="dummy", SDL_AUDIODRIVER="dummy")
    with tempfile.TemporaryDirectory() as tmp:
        rom = Path(tmp) / "game.gb"
        rom.write_bytes((game / "target/cartridge" / (slug + ".gb")).read_bytes())
        save = rom.with_suffix(".gb.ram")
        screen = Path(tmp) / "target/rgb-emulator/screen.png"
        player = (game / "tools/rgb_screen.py").resolve()
        cmd = [sys.executable, "-B", driver, "--drive", player, rom]
        hall = pixels(game / "tests/golden/hall.png")

        def wait(condition):
            deadline = time.monotonic() + 30
            while proc.poll() is None and time.monotonic() < deadline:
                if screen.exists() and condition(pixels(screen)):
                    return
                time.sleep(0.03)
            raise AssertionError("Timed out waiting for the battery game")

        for attempt in (1, 2):
            with subprocess.Popen(cmd, cwd=tmp, env=env, stdin=subprocess.PIPE, text=True) as proc:
                try:
                    if attempt == 1:
                        wait(lambda frame: np.array_equal(frame, hall))
                        send(proc, "press right")
                        wait(lambda frame: not np.array_equal(frame, hall))
                        send(proc, "release right")
                    else:
                        wait(lambda frame: np.array_equal(frame, saved_frame))
                    send(proc, "press backspace")
                    # The changed score strip confirms input was sampled.
                    send(proc, "press s")
                    wait(lambda frame: np.all(frame[:8, 40:112] == 255))
                    send(proc, "release s")
                    wait(lambda frame: np.array_equal(frame[:8], hall[:8]))
                    saved_frame = pixels(screen)
                    if attempt == 1:
                        proc.terminate()
                    else:
                        send(proc, "quit")
                    assert proc.wait(timeout=10) == 0
                finally:
                    if proc.poll() is None:
                        proc.kill()
            data = save.read_bytes()
            assert len(data) == 8192
            offset = 16 if attempt == 1 else 0
            assert data[offset:offset+3] == bytes([0xb6, 1, attempt])
            assert data[offset+4] > 72
        save.write_bytes(b"damaged")
        for _ in range(2):
            result = subprocess.run([sys.executable, "-B", player, rom], cwd=tmp, env=env,
                                    capture_output=True, timeout=10)
            assert result.returncode and b"8 KiB battery" in result.stderr
            assert save.read_bytes() == b"damaged"
            if not save.is_symlink():
                save.symlink_to(save.rename(Path(tmp) / "original"))
        assert save.is_symlink()
        print("Verified PyBoy save, relaunch, SIGTERM, quit and unsafe battery inputs", flush=True)


if __name__ == "__main__":
    verify_saves(Path(sys.argv[1]), sys.argv[2])
    verify_player(Path(sys.argv[1]), sys.argv[2])
