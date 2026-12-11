"""Compare two release builds of the session perf example on macOS or Linux."""
import argparse
import hashlib
import json
import os
from pathlib import Path
from statistics import median
import subprocess
import sys
import tempfile


def measure(binary, rom, route, history, frames, buttons=None):
    # wait4 reports a fresh process's peak, unlike the maximum across all
    # children. Include setup and historical readback in process CPU time.
    command = [binary, rom, route, str(history), str(frames)]
    if buttons is not None:
        command.append(buttons)
    with tempfile.TemporaryFile() as output:
        with subprocess.Popen(command, stdout=output) as child:
            _, status, usage = os.wait4(child.pid, 0)
            child.returncode = os.waitstatus_to_exitcode(status)
            if child.returncode:
                raise subprocess.CalledProcessError(child.returncode, child.args)
        output.seek(0)
        result = json.load(output)
    metrics = {
        "cpu_s": usage.ru_utime + usage.ru_stime,
        "peak_bytes": usage.ru_maxrss * (1 if sys.platform == "darwin" else 1024),
        "play_s": result.pop("seconds"),
    }
    return result, metrics


def compare(args, route, history, frames, repetitions, buttons=None):
    runs = {"before": [], "after": []}
    reference = None
    for trial in range(repetitions):
        order = list(runs) if trial % 2 == 0 else list(reversed(runs))
        for label in order:
            result, metrics = measure(
                getattr(args, label).resolve(), args.rom, route, history, frames, buttons
            )
            if reference is None:
                reference = result
            if result != reference:
                raise RuntimeError(f"{label} trial {trial} diverged: {result} vs {reference}")
            runs[label].append(metrics)
    medians = {
        label: {key: median(row[key] for row in rows) for key in rows[0]}
        for label, rows in runs.items()
    }
    print(f"{route} {history}s {frames} frames: {medians}", file=sys.stderr, flush=True)
    return {"history_s": history, "output": reference, "median": medians, "runs": runs}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument("rom", type=Path)
    parser.add_argument("route", type=Path)
    parser.add_argument("--trials", type=int, default=5)
    parser.add_argument("--frames", type=int, default=3600)
    parser.add_argument("--soak", action="store_true", help="one pair of 54,000-frame runs")
    args = parser.parse_args()
    if sys.platform not in ("darwin", "linux") or args.frames <= 0 or args.trials <= 0:
        parser.error("requires macOS or Linux and positive frames and trials")
    report = {"sha256": {
        label: hashlib.sha256(getattr(args, label).read_bytes()).hexdigest()
        for label in ("before", "after", "rom", "route")
    }}
    if args.soak:
        report["soak"] = compare(args, args.route, 10, 54000, 1)
    else:
        for name, route, history in [
            ("play", args.route, 10), ("title", "-", 10),
            ("no_history", args.route, 0), ("max_history", args.route, 20)
        ]:
            report[name] = compare(args, route, history, args.frames, args.trials)
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
