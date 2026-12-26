"""Exercise the shipped command in an empty home, outside the checkout."""
# SPDX-License-Identifier: MIT
from contextlib import contextmanager
import hashlib
from http.client import HTTPConnection
import json
import os
from pathlib import Path
import platform
from select import select
import subprocess
import sys
from tempfile import TemporaryDirectory


@contextmanager
def session(rgb, game, env, *args):
    # Keep the per-session secret out of workflow logs.
    with subprocess.Popen([rgb, *args, "--no-open"], env=env, cwd=game,
                          stdout=subprocess.PIPE, text=True) as child:
        try:
            if not select([child.stdout], [], [], 300)[0]:
                raise TimeoutError("Waiting for local RGB session")
            url = child.stdout.readline().strip()
            if not url.startswith("http://127.0.0.1:"):
                raise RuntimeError("Missing local RGB session")
            host, key = url[len("http://"):].split("/#")

            def request(endpoint, data=None):
                conn = HTTPConnection(host, timeout=30)
                try:
                    conn.request("GET" if data is None else "POST", endpoint,
                                 None if data is None else json.dumps(data).encode(),
                                 {"Origin": "http://" + host, "X-RGB": key,
                                  "Content-Type": "application/json"})
                    reply = conn.getresponse()
                    body = json.loads(reply.read())
                    if reply.status != 200:
                        raise RuntimeError(f"{endpoint} failed with {reply.status}")
                    return body
                finally:
                    conn.close()
            yield request
        finally:
            child.kill()


def smoke(archive, root):
    home = root / "home"
    home.mkdir(mode=0o700)
    # Preserve the host compiler and linker, never reuse RGB, Cargo or pip caches.
    env = {k: os.environ[k] for k in ("PATH", "TMPDIR", "LANG", "DEVELOPER_DIR",
                                      "SDKROOT", "LD_LIBRARY_PATH") if k in os.environ}
    env.update(HOME=str(home), CARGO_HOME=str(home / ".cargo"),
               RUSTUP_HOME=os.environ.get("RUSTUP_HOME", str(Path.home() / ".rustup")),
               PIP_CONFIG_FILE=os.devnull, PIP_NO_CACHE_DIR="1", PIP_DISABLE_PIP_VERSION_CHECK="1",
               XDG_CACHE_HOME=str(home / "cache"))

    def run(*args, cwd=root, capture=False):
        return subprocess.run(args, cwd=cwd, env=env, check=True, timeout=1200,
                              stdout=subprocess.PIPE if capture else None).stdout

    run("tar", "-xzf", archive)
    source = root / "rgb"
    run("./tools/rgb", "install", cwd=source)
    rgb = home / ".local/bin/rgb"
    assert rgb.resolve().relative_to(home).parts[-2:] == ("bin", "rgb")
    source.rename(root / "moved source")
    run(rgb, "setup")
    run(rgb, "doctor")
    if sys.platform == "darwin":
        run(rgb, "setup", "--pyboy")
    env.update(CARGO_NET_OFFLINE="true", PIP_NO_INDEX="1")
    run(rgb, "setup", "--offline", "--pyboy")
    report = json.loads(run(rgb, "doctor", "--json", "--pyboy", capture=True))
    assert report["ready"] and report["checks"]["Compiler tree"]["ok"]
    assert report["checks"]["PyBoy"]["ok"]
    if sys.platform == "darwin":
        assert report["checks"]["RGB Pocket"]["ok"]

    evidence = {"system": platform.system(), "arch": platform.machine(),
                "archive": hashlib.sha256(archive.read_bytes()).hexdigest(), "roms": {}}
    for name in ("blank", "top-down", "platformer", "dungeon", "relay"):
        game = root / ("game " + name)
        run(rgb, "new", "--template", name, game)
        run(rgb, "build", cwd=game)
        rom, = (game / "target/cartridge").glob("*.gb*")
        evidence["roms"][name] = hashlib.sha256(rom.read_bytes()).hexdigest()
        run(game / "play", "--test")
    # Change the visible spawn in Studio and check the rebuilt game observes it.
    with session(rgb, game, env, "edit") as edit:
        doc = edit("/world")
        assert doc["world"]["rooms"][0]["spawn"] == [2, 9]
        doc["world"]["rooms"][0]["spawn"] = [4, 9]
        edit("/world", doc)
    with session(rgb, game, env, "record", "arrival") as record:
        record("/frame", {"frames": 6})
        record("/frame", {"action": "mark"})
        record("/frame", {"frames": 11, "mask": 1})
        saved = record("/frame", {"action": "save"})
        assert saved == {"saved": True, "checkpoints": 2}
    script = game / "tests/arrival.json"
    steps = json.loads(script.read_bytes())
    assert steps[0]["expect"]["column"] == 4
    for step in steps:
        png = game / "tests/golden" / (step["expect_screenshot"] + ".png")
        assert png.read_bytes().startswith(b"\x89PNG")
    run(rgb, "test", "--compare", script, cwd=game)
    assert hashlib.sha256(rom.read_bytes()).hexdigest() == evidence["roms"]["relay"]
    print(json.dumps(dict(evidence, checkpoints=2, offline=True), sort_keys=True))


if __name__ == "__main__":
    with TemporaryDirectory() as work:
        smoke(Path(sys.argv[1]).resolve(strict=True), Path(work).resolve())
