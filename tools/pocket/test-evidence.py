"""Exercise rejection paths against disposable copies of real scripted evidence."""
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time
from unittest.mock import patch

from evidence import collect, load, select, verify
import replay_pr


def rejected(directory, reason, status=0):
    try:
        verify(directory, status)
    except ValueError as error:
        if reason in str(error):
            return
        raise
    raise ValueError(f"expected rejection for {reason}")


def write(path, value):
    path.write_text(json.dumps(value) + "\n")


def check_pr_replay(work, source, dashboards):
    selected = work / "selected"
    selected.mkdir()
    select(source, 0, "success", selected, dashboards)
    report = selected / "manifest.json"
    original = load(report)
    original["platform"] = "Linux-x86_64"
    revision = original["revision"]
    fixtures = work / "fixtures"
    inspection = fixtures / "inspection"
    inspection.mkdir(parents=True)
    for role in ("named", "faulty"):
        for suffix in (".gb", ".inspect.json"):
            path = Path(os.environ["RGB_POCKET_FIXTURES"]) / "inspection" / (role + suffix)
            shutil.copyfile(path, inspection / path.name)

    def reject(reason, expected=revision):
        # The source archive has no .git directory. Stand in for Git and
        # record any attempt to launch a player, including before an error.
        with patch.object(replay_pr, "subprocess") as commands, \
                patch.dict(os.environ, RGB_POCKET_FIXTURES=str(fixtures)):
            commands.check_output.return_value = expected + "\n"
            try:
                replay_pr.main(selected)
            except ValueError as error:
                commands.run.assert_not_called()
                if reason in str(error):
                    return
                raise
            raise ValueError(f"PR replay should reject {reason}")

    write(report, original)
    replay_pr.check_recording(selected, revision, fixtures)
    reject("checked-out commit", "0" * 40 if revision != "0" * 40 else "1" * 40)
    write(report, dict(original, platform="Darwin-arm64"))
    reject("Linux PR recording")
    write(report, {k: v for k, v in original.items() if k != "compatibility"})
    reject("missing PR compatibility")
    write(report, dict(original, compatibility={}))
    reject("incomplete comparison")
    write(report, original)
    for role, other in (("named", "faulty"), ("faulty", "named")):
        for suffix in (".gb", ".inspect.json"):
            path = inspection / (role + suffix)
            saved = path.read_bytes()
            shutil.copyfile(inspection / (other + suffix), path)
            reject("wrong local " + path.name)
            path.write_bytes(saved)
    print("Checked PR revision, Linux results and both local inspection builds before replay.")


with tempfile.TemporaryDirectory() as tmp:
    work = Path(tmp)
    (work / "raw").mkdir()
    collect(work, "inputs", 1, int(time.time()))
    verify(work / "share", 1)
    rejected(work / "share", "incorrect retention")
    dest = work / "copy"
    sample = work / "sample"
    sample.mkdir()
    (sample / "raw").symlink_to(Path(sys.argv[1]).resolve() / "raw")
    collect(sample, "complete", 0, int(time.time()))
    verify(sample / "share", 0)
    failed = work / "failed"
    failed.mkdir()
    dashboards = work / "dashboards"
    for model in ("dmg", "cgb"):
        name = f"{model}-results"
        shutil.copytree(Path("compatibility/rgb-pocket") / name, dashboards / name)
    check_pr_replay(work, sample / "share", dashboards)
    dashboard = dashboards / "dmg-results/dashboard.json"
    value = load(dashboard)
    pong = next(row for row in value["cases"] if row["id"] == "gb-pong")
    pong.update(pocket="blocked", pyboy="blocked", comparison="missing or invalid fixture private-name.gb")
    case_file = dashboard.parent / "gb-pong.json"
    case = load(case_file)
    case.update(pocket={"status": "blocked"}, pyboy={"status": "blocked"}, comparison=pong["comparison"])
    write(case_file, case)
    pong["sha256"] = sha256(case_file.read_bytes()).hexdigest()
    write(dashboard, value)
    select(sample / "share", 0, "failure", failed, dashboards)
    report = load(failed / "manifest.json")
    result = report["compatibility"]["gb-pong"]
    if (report["stage"] != "compatibility" or report["retention_days"] != 30
            or result["verdict"] != "missing_input" or "private-name" in json.dumps(report)):
        raise ValueError("comparison failure was not retained")
    rejected(failed, "incorrect retention")
    result["details"] = "private"
    write(failed / "manifest.json", report)
    rejected(failed, "invalid comparison result", 1)
    del result["details"]
    (failed / "games.json").unlink()
    del report["files"]["games.json"]
    write(failed / "manifest.json", report)
    rejected(failed, "incomplete suite", 1)
    shutil.copytree(sample / "share", dest)
    extra = dest / "frame-5.bin"
    extra.write_bytes(b"private")
    rejected(dest, "unlisted")
    extra.unlink()
    report = dest / "manifest.json"
    original = load(report)
    write(report, {**original, "retention_days": 90})
    rejected(dest, "incorrect retention")
    write(report, original)
    mcp = dest / "mcp.json"
    saved = mcp.read_bytes()
    value = load(mcp)
    value["outcomes"][value["outcomes"].index(["step_frame", "forbidden"])][1] = "ok"
    write(mcp, value)
    rejected(dest, "corrupt mcp.json")
    changed = load(report)
    changed["files"]["mcp.json"] = sha256(mcp.read_bytes()).hexdigest()
    write(report, changed)
    rejected(dest, "missing authorization probe")
    mcp.write_bytes(saved)
    write(report, original)
    image = dest / "named/frame-5.png"
    saved = image.read_bytes()
    shutil.copyfile(dest / "named/frame-1.png", image)
    changed = load(report)
    changed["files"]["named/frame-5.png"] = sha256(image.read_bytes()).hexdigest()
    write(report, changed)
    rejected(dest, "picture differs from observation")
    image.write_bytes(saved)
    write(report, original)
    observation = dest / "named/frame-5.json"
    value = load(observation)
    actual_digest = value["machine"]["memory_sha256"]
    value["machine"]["memory_sha256"] = "0" * 64
    write(observation, value)
    before = {p.name: p.read_bytes() for p in observation.parent.iterdir()}
    evidence = work / "private"
    result = subprocess.run(["sh", "tools/pocket/replay.sh", "headless", dest / "named/replay.json"],
                            capture_output=True, text=True, env=dict(os.environ, RGB_POCKET_EVIDENCE=str(evidence)))
    if not result.returncode or "replay diverged at frame 5" not in result.stderr:
        raise ValueError("memory regression did not stop at frame 5")
    report, = evidence.glob("replay.*/divergence-*.json")
    difference = load(report)
    if (difference["frame"] != 5 or difference["expected"]["memory_sha256"] != "0" * 64
            or difference["actual"]["memory_sha256"] != actual_digest
            or report.stat().st_mode & 0o077 or str(report) not in result.stderr
            or before != {p.name: p.read_bytes() for p in observation.parent.iterdir()}):
        raise ValueError("replay did not retain the first difference privately")
    events = map(json.loads, (report.parent / "build.jsonl").read_text().splitlines())
    binary = next(event["executable"] for event in events
                  if event.get("executable") and event["target"]["name"] == "rgb-pocket-replay")
    fixtures = Path(os.environ.get("RGB_POCKET_FIXTURES", "target/rgb-pocket/fixtures")) / "inspection"
    result = subprocess.run([binary, observation.parent, fixtures / "named.gb", fixtures / "named.inspect.json"],
                            capture_output=True, text=True, env=dict(os.environ, RGB_POCKET_EVIDENCE=str(report)))
    if (not result.returncode or "replay diverged at frame 5" not in result.stderr
            or "Could not save comparison" not in result.stderr or load(report) != difference):
        raise ValueError("write failure lost the frame or damaged the previous report")
print("Rejected incorrect retention, extra files, tampering, observer control and a changed memory digest.")
