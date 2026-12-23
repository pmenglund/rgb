"""Rebuild each profile and order in separate staging areas, without a player profile."""

from concurrent.futures import ThreadPoolExecutor
from itertools import permutations, product
import json
import os
from pathlib import Path
import runpy
import subprocess
import tempfile

PACKAGE = runpy.run_path("tools/package-multicart.py")
GAMES = ("lost-raven", "pressure-plate", "lantern-room")
ORDERS = [games for n in (2, 3) for games in permutations(GAMES, n)]


def build(root, games, inspect, save):
    name = "-".join(games) + f"-{int(inspect)}{int(save)}"
    root.mkdir(parents=True, exist_ok=True)
    out = root / name
    with (root / f"{name}.log").open("xb") as log:
        subprocess.run(["sh", "tools/build-multicart.sh", *games], check=True,
                       stdout=log, stderr=subprocess.STDOUT,
                       env=dict(os.environ, RGB_MULTICART_OUT=str(out),
                                RGB_MULTICART_INSPECT=str(int(inspect)), RGB_MULTICART_SAVE=str(int(save)),
                                RGB_ARCADE_TEST_MISSED_DOOR="0"))
    manifest, data = PACKAGE["read_build"](out)
    if (manifest["games"], manifest["inspect"], manifest["save"]) != (list(games), inspect, save):
        raise AssertionError("wrong order or profile")
    PACKAGE["validate"](data, games, save)
    PACKAGE["layout"](manifest["sections"], manifest["symbols"], games, data)
    return out, manifest


def repeat(case):
    a, b = (build(work / run, *case)[1] for run in ("first", "second"))
    if any(a.get(k) != b.get(k) for k in ("rom_sha256", "inspect_sha256", "sections", "header")):
        raise AssertionError(f"non-reproducible build {case}")
    print(a["rom_sha256"], case, flush=True)
    return {k: a.get(k) for k in ("games", "inspect", "save", "rom_sha256", "inspect_sha256", "sections")}


if __name__ == "__main__":
    root = Path(os.getenv("RGB_MULTICART_OUT", "target/multicart")).resolve() / "verification"
    root.mkdir(parents=True, exist_ok=True)
    work = Path(tempfile.mkdtemp(prefix="matrix.", dir=root))
    print(work, flush=True)
    with ThreadPoolExecutor(max_workers=3) as pool:
        results = list(pool.map(repeat, product(ORDERS, (False, True), (False, True))))
    (work / "matrix.json").write_text(json.dumps(results, indent=2) + "\n")
    print(f"Verified {len(results)} pairs of builds.")
