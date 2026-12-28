"""Run the six frozen goals in order. Keep the results directory private."""
# SPDX-License-Identifier: MIT
import argparse
from datetime import datetime, timezone
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import stat
import subprocess
from tempfile import TemporaryDirectory
import time


def utc():
    return datetime.now(timezone.utc).isoformat(timespec="milliseconds")


def private_folder(path):
    info = path.lstat()
    if not stat.S_ISDIR(info.st_mode) or info.st_uid != os.getuid() or info.st_mode & 0o077:
        raise ValueError("Expected a private user-owned directory")


def author_env(cli, work):
    # Use the stored login. Keep API keys and unrelated process variables out of the trial.
    keys = ("HOME", "LANG", "TMPDIR", "CODEX_HOME", "RUSTUP_HOME", "DEVELOPER_DIR", "SDKROOT")
    env = {k: os.environ[k] for k in keys if k in os.environ}
    env.update(RGB_CLI=str(cli), PATH=str(cli.parent) + os.pathsep + os.environ["PATH"],
               CARGO_NET_OFFLINE="true", PIP_NO_INDEX="1", PWD=str(work))
    return env


def snapshot(folder):
    result = {}
    for path in sorted(folder.rglob("*")):
        name = path.relative_to(folder)
        if name.parts[0] in (".git", "target"):
            continue
        if path.is_symlink():
            raise ValueError("Unexpected symlink")
        if path.is_file():
            result[str(name)] = sha256(path.read_bytes()).hexdigest()
    return result


def attempt(game, prompt, out, cli):
    out.mkdir(mode=0o700)
    before = snapshot(game)
    with TemporaryDirectory() as root:
        work = Path(root) / "beacon"
        shutil.copytree(game, work, ignore=shutil.ignore_patterns("target", ".git"))
        env = author_env(cli, work)
        subprocess.run(["git", "init", "--quiet"], cwd=work, env=env, check=True)
        subprocess.run(["git", "add", "."], cwd=work, env=env, check=True)
        subprocess.run(["git", "-c", "user.name=Trial", "-c", "user.email=trial@example.invalid",
                        "commit", "-qm", "Initial game"], cwd=work, env=env, check=True)
        command = ["codex", "exec", "--ephemeral", "--no-subagents", "--ignore-user-config",
                   "--sandbox", "workspace-write", "--json", "--model", "gpt-6.3-astra",
                   "-c", 'model_reasoning_effort="high"', "-"]
        goal = ('Work only in this standalone game. Use "$RGB_CLI" for RGB commands, even if '
                'the login shell finds a different rgb. '
                "Do not inspect other projects or external sources. " + prompt)
        start = utc()
        clock = time.monotonic()
        with (out / "events.jsonl").open("xb") as events, (out / "launcher.log").open("xb") as log:
            run = subprocess.run(command, cwd=work, input=goal.encode(), env=env, stdout=events,
                                 stderr=log, timeout=720)
        elapsed = round(time.monotonic() - clock, 3)
        end = utc()
        turns = [json.loads(line) for line in (out / "events.jsonl").read_text().splitlines()]
        usage = [e["usage"] for e in turns if e["type"] == "turn.completed"]
        after = snapshot(work)
        changes = [k for k in sorted(before.keys() | after.keys()) if before.get(k) != after.get(k)]
        record = dict(started_at_utc=start, ended_at_utc=end, elapsed_seconds=elapsed,
                      returncode=run.returncode, usage=usage, changed=changes,
                      hashes={k: after.get(k) for k in changes})
        (out / "attempt.json").write_text(json.dumps(record, indent=2) + "\n")
        shutil.copytree(work, out / "submission", ignore=shutil.ignore_patterns(".git", "target"))
        assert snapshot(out / "submission") == after
        print(out.name, elapsed, run.returncode, changes, flush=True)
        if run.returncode or len(usage) != 1:
            raise RuntimeError("Incomplete trial. Inspect the private record.")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("suite", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("rgb", type=Path)
    p.add_argument("cases", nargs="*", type=int, choices=range(1, 7))
    p.add_argument("--repair-from", type=Path, help="Prior attempts. Supply review feedback on stdin.")
    args = p.parse_args()
    if not args.rgb.is_file() or not os.access(args.rgb, os.X_OK):
        p.error("Specify the installed native rgb executable")
    os.umask(0o077)
    args.output.mkdir(mode=0o700, exist_ok=True)
    private_folder(args.output)
    manifest = json.loads((args.suite / "manifest.json").read_bytes())
    feedback = " " + input().strip() if args.repair_from else ""
    for number in args.cases or range(1, 7):
        name = f"case-{number}"
        spec = manifest[name]
        assert snapshot(args.suite / name) == spec["before"]
        game = args.repair_from / name / "submission" if args.repair_from else args.suite / name
        attempt(game, spec["goal"] + feedback, args.output / name, args.rgb.absolute())
