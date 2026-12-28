"""Grade reviewed local attempts from the checkout root. Keep raw logs private."""
# SPDX-License-Identifier: MIT
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
FROZEN = HERE.parent / "DSL06/trials.py"
trial = runpy.run_path(str(FROZEN))
RGB = trial["RGB"]
VISUAL = "dock_drawing_and_activation_agree"
private_folder = runpy.run_path(str(HERE / "authors.py"))["private_folder"]


def grader_env(home):
    private_folder(home)
    if home.resolve() == Path.home().resolve() or (home / ".cargo").is_symlink():
        raise ValueError("Use a disposable grader home")
    keys = ("PATH", "TMPDIR", "LANG", "DEVELOPER_DIR", "SDKROOT", "LD_LIBRARY_PATH")
    env = {k: os.environ[k] for k in keys if k in os.environ}
    env.update(HOME=str(home), CARGO_HOME=str(home / ".cargo"),
               RUSTUP_HOME=os.environ.get("RUSTUP_HOME", str(Path.home() / ".rustup")),
               PIP_CONFIG_FILE=os.devnull, PIP_NO_CACHE_DIR="1", PIP_DISABLE_PIP_VERSION_CHECK="1",
               XDG_CACHE_HOME=str(home / "cache"))
    return env


def grade(suite, folder, env):
    private_folder(folder)
    name = folder.name
    game = folder / "submission"
    if game.is_symlink() or not game.is_dir():
        raise ValueError("Expected an ordinary submission directory")
    manifest = suite / "manifest.json"
    spec = json.loads(manifest.read_bytes())[name]
    before, after = spec["before"], trial["snapshot"](game)
    changed = sorted(k for k in before.keys() | after.keys() if before.get(k) != after.get(k))
    result = dict(changed=changed, hashes={k: after.get(k) for k in changed})

    def run(label, cwd, *args):
        with (folder / (label + ".log")).open("xb") as log:
            proc = subprocess.run(args, cwd=cwd, env=env, capture_output=True, timeout=360)
            log.write(proc.stdout + proc.stderr)
        return proc

    with TemporaryDirectory() as tmp:
        copy = Path(tmp) / name
        shutil.copyfile(manifest, copy.parent / manifest.name)
        shutil.copytree(game, copy, ignore=shutil.ignore_patterns("target", ".git"))
        command = (sys.executable, "-IB", FROZEN, "score", copy)
        result["frozen"] = run("frozen", Path.cwd(), *command).returncode == 0
        if not result["frozen"] and "PROGRESS.md" in changed and "PROGRESS.md" not in before:
            # Diagnostic only. Keep the original, strict score and count each repair.
            (copy / "PROGRESS.md").unlink()
            result["without_log"] = run("diagnostic", Path.cwd(), *command).returncode == 0
        check = run("rules", copy, RGB, "test", "--rules", "--json")
        report = json.loads(check.stdout) if check.stdout else {}
        result["rules"] = (check.returncode == 0 and report.get("passed") is True
                           and report.get("checks") == 9216 and report.get("doors") == 18)
        build = run("build", copy, RGB, "build")
        if build.returncode == 0:
            rom = copy / "target/cartridge/beacon.gb"
            result["rom_sha256"] = sha256(rom.read_bytes()).hexdigest()
        if spec["task"] == "door":
            host = copy / "host"
            if host.exists():
                host.rename(copy.parent / "submitted-host")
            shutil.copytree(trial["TEMPLATES"] / "relay-rules/host", host,
                            ignore=shutil.ignore_patterns("target"))
            with (host / "quest.rs").open("a") as file:
                file.write((HERE.parent / "GE17/door-visual.rs").read_text())
            visual = run("dock", copy, "cargo", "test", "--locked", "--offline",
                         "--manifest-path", "host/Cargo.toml", VISUAL, "--", "--exact", "--nocapture")
            result["dock_512"] = (visual.returncode == 0 and
                                  b"1 passed" in visual.stdout and
                                  visual.stderr.count(b": 0 differences") == 2)
    with (folder / "grade.json").open("x") as report_file:
        report_file.write(json.dumps(result, indent=2) + "\n")
    print(name, {k: v for k, v in result.items() if k != "hashes"}, flush=True)
    return (result["frozen"] and result["rules"] and result.get("dock_512", True)
            and "rom_sha256" in result)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("suite", type=Path)
    p.add_argument("attempts", nargs="*", type=Path)
    p.add_argument("--setup", action="store_true", help="Prepare the disposable grader home once")
    args = p.parse_args()
    os.umask(0o077)
    home = args.suite.absolute().parent / "grader-home"
    if args.setup:
        if args.attempts:
            p.error("Review submissions separately after setup")
        home.mkdir(mode=0o700)
        subprocess.run([RGB, "setup", "--pyboy"], env=grader_env(home), check=True, timeout=1200)
        sys.exit(0)
    if not args.attempts:
        p.error("Specify one or more reviewed attempts")
    env = dict(grader_env(home), CARGO_NET_OFFLINE="true", PIP_NO_INDEX="1")
    scores = [grade(args.suite, path, env) for path in args.attempts]
    sys.exit(0 if all(scores) else 1)
