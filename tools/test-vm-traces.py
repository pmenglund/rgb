"""Replay both committed reference fixtures and compare portable VM observations."""
import argparse
from copy import deepcopy
import json
import subprocess
import tempfile
from pathlib import Path


def replay(binary, fixture, origin=0):
    with tempfile.TemporaryDirectory() as tmp:
        program = Path(tmp) / "program.bin"
        program.write_bytes(bytes.fromhex(fixture["bytecode"]))
        samples = ",".join(map(str, fixture.get("joy0_by_frame", [0])))
        initial = [f"{i}={word}" for i, word in fixture.get("initial_globals", [])]
        if fixture.get("ui"):
            initial.append("--ui-rtl" if fixture["ui"] == "rtl" else "--ui")
        if fixture.get("music"):
            initial.append("--music=" + ",".join(map(str, fixture["music"])))
        if fixture.get("scene"):
            initial.append("--scene")
        if fixture.get("save"):
            initial.append("--save")
        if fixture.get("rtc"):
            initial.append("--rtc")
        if fixture.get("events"):
            initial.append("--events")
        if "actor" in fixture:
            initial.append(f"--actor={fixture['actor']}")
        if "update_tail" in fixture:
            initial.append(f"--update-tail={fixture['update_tail']}")
        if fixture.get("collision"):
            initial.append("--collision="+",".join(map(str,fixture["collision"])))
        if fixture.get("palette"):
            initial.append("--palette="+fixture["palette"])
        if "audio" in fixture:
            initial.append("--audio="+str(fixture["audio"]))
        if "dialog" in fixture:
            initial.append("--dialog="+",".join(map(str,fixture["dialog"])))
        if fixture.get("camera"):
            initial.append("--camera")
        if "projectile_tail" in fixture:
            initial.append("--projectile-tail="+str(fixture["projectile_tail"]))
        if "link" in fixture:
            initial.append("--link="+";".join(",".join(map(str,row)) for row in fixture["link"]))
        if fixture.get("sgb"):
            initial.append("--sgb")
        if fixture.get("serial"):
            initial.append("--serial")
        if fixture.get("video"):
            initial.append("--video="+fixture["video"])
        if fixture.get("tilemap"):
            initial.append("--tilemap="+",".join(map(str,fixture["tilemap"])))
        result = subprocess.run([binary, program, str(origin), samples, *initial],
                                capture_output=True, text=True, timeout=15)
        if result.returncode:
            raise ValueError(result.stderr.strip() or f"Rust trace exited with status {result.returncode}")
    return [json.loads(line) for line in result.stdout.splitlines()]


def compare(rust_events, c_events):
    if len(rust_events) != len(c_events):
        raise ValueError(f"event count: Rust {len(rust_events)}, C {len(c_events)}")
    for index, (rust, c) in enumerate(zip(rust_events, c_events)):
        fields = ["kind", "scheduler_pass", "logical_frame", "globals_changed"]
        if c["kind"] == "instruction":
            fields += ["pc", "opcode", "script_bank", "context", "lock", "joy0", "stack"]
            write = rust["write"]
            stores = []
            if write is not None:
                region, word, value = write
                stores = [[region, 2 * word, value & 255], [region, 2 * word + 1, value >> 8]]
            if stores != c["writes"]:
                raise ValueError(f"event {index} writes: Rust {stores}, C {c['writes']}")
        else:
            fields += ["result", "exception"]
        covered = set(fields) | {"emulator_frame"}
        if c["kind"] == "instruction":
            covered.add("writes")
        if set(c) != covered:
            raise ValueError(f"event {index} contains unrecognized or missing C trace fields")
        for key in fields:
            if rust[key] != c[key]:
                raise ValueError(f"event {index} {key}: Rust {rust[key]}, C {c[key]}")


def exercise_comparator(rust, reference):
    # Perturb each semantic field in a real recorded event. Leave reported
    # writes intact while corrupting committed memory to check their independence.
    samples = [next(i for i, event in enumerate(reference) if event["kind"] == kind)
               for kind in ("instruction", "scheduler")]
    for index in samples:
        for key, value in reference[index].items():
            if key == "emulator_frame":
                continue
            bad = deepcopy(reference)
            if isinstance(value, int):
                bad[index][key] = value + 1
            elif isinstance(value, list):
                bad[index][key] = value + [99]
            else:
                bad[index][key] = "corrupt"
            try:
                compare(rust, bad)
            except ValueError:
                continue
            raise ValueError(f"comparator accepted a corrupted {key}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    args = parser.parse_args()
    paths = sorted(Path("compatibility/fixtures").glob("*.json"))
    if not paths:
        raise ValueError("no reference fixtures found")
    for fixture_path in paths:
        fixture = json.loads(fixture_path.read_text())
        path = Path("docs/journal/R01") / (fixture["id"] + "-trace.json")
        reference = json.loads(path.read_text())
        if reference["bytecode"] != fixture["bytecode"]:
            raise ValueError(f"{path} was recorded with different bytecode")
        if reference["joy0_by_frame"] != fixture.get("joy0_by_frame", [0]) or reference["initial_globals"] != fixture.get("initial_globals", []):
            raise ValueError(f"{path} was recorded with different starting conditions")
        events = replay(args.binary.resolve(), fixture)
        compare(events, reference["events"])
        exercise_comparator(events, reference["events"])
        print(f"{fixture['id']}: {len(events)} matching C/Rust events")


if __name__ == "__main__":
    main()
