#!/usr/bin/env python3
"""Compile and measure the same redistributable scene at the DMG line limit."""
import json
import pathlib
import subprocess
import sys
import tempfile

rgb = pathlib.Path(sys.argv[1]).resolve(strict=True)
with tempfile.TemporaryDirectory() as folder:
    project = pathlib.Path(folder) / "crowd"
    subprocess.run([rgb, "new", "--template", "layers", project], check=True, stdout=sys.stderr)
    src = project / "src/game.rs"
    original = src.read_text()
    assert original.count("        screen.sprite(") == 1
    reports = []
    for n in (10, 11, 10):
        group = """
        for slot in 1..=%d {
            screen.sprite(slot, Some(Sprite {
                pos: Point::at(Cell(slot, 5)),
                tile: 36,
                flip_x: false,
            }));
        }
""" % n
        src.write_text(original.replace("        screen.sprite(", group+"        screen.sprite("))
        report = json.loads(subprocess.check_output(
            [rgb, "stats", "--scenario", "tests/smoke.json", "--json"], cwd=project))
        assert report["banks"][0] == {"index": 1, "used": 1152}
        sample = report["sample"]
        peak = sample["peak"]
        assert (sample["line"], sample["sprites"], peak["scanline"]) == (n, n+1, 40), sample
        assert peak["contributors"] == [
            {"slot": i, "tile": 36, "x": 8*i, "y": 40} for i in range(1, n+1)]
        reports.append(report)
    assert reports[0] == reports[2]
    assert reports[0]["route"] == reports[1]["route"]
    print(json.dumps(reports))
