"""Prepare fresh anonymous projects and grade local edits from the checkout root."""
# SPDX-License-Identifier: MIT
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = Path.cwd()
RGB = ROOT / "tools/rgb"
TEMPLATES = ROOT / "examples/pressure-plate-rom/templates"
WORLD = "assets/studio.json"
VARIANTS = ("relay", "relay-rules")
ENV = dict(os.environ, CARGO_NET_OFFLINE="true", PIP_NO_INDEX="1")


def run(game, *args):
    subprocess.run(args, cwd=game, env=ENV, check=True, timeout=300)


def snapshot(game):
    result = {}
    for path in sorted(game.rglob("*")):
        name = path.relative_to(game)
        if name.parts[0] in (".git", "target"):
            continue
        if path.is_symlink():
            raise ValueError(f"Unexpected symlink {name}")
        if path.is_file():
            result[str(name)] = sha256(path.read_bytes()).hexdigest()
    return result


def prepare(folder):
    tasks = json.loads((ROOT / "docs/journal/DSL01/tasks.json").read_bytes())["cases"]
    folder.mkdir(mode=0o700)
    manifest = {}
    with TemporaryDirectory() as tmp:
        for variant in VARIANTS:
            base = Path(tmp) / variant
            run(tmp, RGB, "new", "--name", "beacon", "--template", variant, base)
            run(base, RGB, "build")
        for task in tasks:
            for variant in sorted(VARIANTS, key=lambda v: v != task["first"]):
                code = f"case-{len(manifest) + 1}"
                game = folder / code
                shutil.copytree(Path(tmp) / variant, game,
                                ignore=shutil.ignore_patterns("target", "host", "lens.patch"))
                shutil.copyfile(TEMPLATES / "relay/README.md", game / "README.md")
                if task["id"] == "link":
                    doc = game / WORLD
                    data = doc.read_bytes()
                    if data.count(b'"target": "Crown"') != 1:
                        raise ValueError("Unexpected Crown link count")
                    doc.write_bytes(data.replace(b'"target": "Crown"', b'"target": "Crowm"'))
                manifest[code] = dict(task=task["id"], goal=task["goal"], variant=variant,
                                      before=snapshot(game))
                print(code, task["goal"])
    (folder / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")


def score(game):
    spec = json.loads((game.parent / "manifest.json").read_bytes())[game.name]
    before, after = spec["before"], snapshot(game)
    task = spec["task"]
    changed = sorted(k for k in before.keys() | after.keys() if before.get(k) != after.get(k))
    expected = WORLD if task == "link" else (
        "src/rules.rs" if spec["variant"] == "relay-rules" else "src/interaction.rs")
    extra = [p for p in changed if p != expected]
    print(json.dumps(dict(case=game.name, task=task, variant=spec["variant"],
                          changed=changed, outside_primary_file=extra)), flush=True)
    if task == "link" and changed != [WORLD]:
        raise ValueError("Only the broken link should change")
    if (game / WORLD).read_bytes() != (TEMPLATES / "relay" / WORLD).read_bytes():
        raise ValueError("World differs from the reviewed game")
    if task != "link":
        # New test files can accompany a change. Classify extra paths manually.
        for path in changed:
            if path.startswith("src/"):
                continue
            if path not in before and path.startswith(("tests/", "host/")) and not path.startswith("tests/golden/"):
                continue
            raise ValueError(f"Protected project input changed: {path}")

    # Grade a private copy. Never give the participant the sound oracle or a
    # worked patch, and never trust stale build output in the submission.
    with TemporaryDirectory() as tmp:
        copy = Path(tmp) / "beacon"
        shutil.copytree(game, copy, ignore=shutil.ignore_patterns("target", ".git", "host"))
        run(copy, RGB, "build")
        host = copy / "host"
        shutil.copytree(TEMPLATES / "relay-rules/host", host,
                        ignore=shutil.ignore_patterns("target"))
        if task == "door":
            quest = host / "quest.rs"
            prefix, found, _ = quest.read_text().partition("#[test]\nfn dock_tones_")
            if not found:
                raise ValueError("Host harness changed")
            quest.write_text(prefix + (HERE / "door.rs").read_text())
        features = ("--features", "chime") if task == "chime" else ()
        run(copy, "cargo", "test", "--offline", "--locked", "--manifest-path",
            "host/Cargo.toml", *features)
        run(copy, RGB, "test", "--compare", "tests/smoke.json", "tests/route.json")
    print(json.dumps(dict(case=game.name, automated_checks="passed",
                          needs_diagnosis_review=task == "link")))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["prepare", "score"])
    parser.add_argument("path", type=Path)
    args = parser.parse_args()
    (prepare if args.action == "prepare" else score)(args.path.resolve())
