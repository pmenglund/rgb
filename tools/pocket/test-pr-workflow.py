"""Exercise the actual PR failure script with no checkout and untrusted partial output."""
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import textwrap


workflow = Path(".github/workflows/rgb-pocket.yml").read_text()
# Only reviewed preparation can fetch the archive. The untrusted checkout
# arrives after preparation, and its offline build gets no Actions credential.
prepare = workflow.split("        id: prepare\n", 1)[1].split("      - name:", 1)[0]
if (prepare != r"""        env:
          GH_TOKEN: ${{ github.repository == 'pmenglund/rgb' && github.event.repository.private && github.token || '' }}
        run: |
          if [ -n "$GH_TOKEN" ]; then
            exec sh tools/pocket/prepare-pr.sh "$RUNNER_TEMP/pocket"
          fi
          unset GH_TOKEN
          archive="$RUNNER_TEMP/sm83-linux-amd64.tar.gz"
          curl -q -fsSL --proto '=https' --proto-redir '=https' --retry 3 --max-time 600 --max-filesize 281305230 \
            -o "$archive" https://github.com/pmenglund/rgb/releases/download/pocket-sm83-linux-09f8570-v1/sm83-linux-amd64.tar.gz
          # The reviewed restore checks the input key and SHA-256 before extraction.
          sh tools/pocket/ci.sh prepare "$RUNNER_TEMP/pocket" "$archive"
""" or workflow.count("github.token") != 1 or workflow.count("GH_TOKEN") != 3
        or "permissions:\n  contents: read\njobs:" not in workflow
        or not re.search(r"ref: [a-f0-9]{40}\n          path: reviewed\n          persist-credentials: false", workflow)):
    raise ValueError("compiler download must stay in reviewed, read-only preparation")

snapshot = workflow.split('cat > "$RUNNER_TEMP/snapshot" <<\'SH\'\n', 1)[1].split('          SH\n', 1)[0]
snapshot = "".join(line[10:] for line in snapshot.splitlines(True))
if snapshot not in Path("tools/pocket/ci.sh").read_text() or workflow.index("RUNNER_TEMP/snapshot") > workflow.index("id: prepare"):
    raise ValueError("PR snapshot must match local preparation before checkout")
with tempfile.TemporaryDirectory() as tmp:
    image = Path(tmp) / "image/tools/pocket/Dockerfile"
    image.parent.mkdir(parents=True)
    subprocess.run(["sh", "-ec", snapshot], env=dict(os.environ, work=tmp), check=True)
    original = Path("tools/pocket/Dockerfile").read_text()
    rendered = image.read_text()
    if (rendered.count("https://snapshot.debian.org/archive/") != 2
            or rendered.count("20261209T000000Z") != 2
            or re.sub(r"^RUN sed -i .*debian.sources\n", "", rendered, flags=re.M).replace(
                "apt-get -o Acquire::Check-Valid-Until=false update", "apt-get update") != original):
        raise ValueError("snapshot must preserve both full dpkg checks and base images")

cache = workflow.split("        id: rom_cache\n", 1)[1].split("      - name:", 1)[0]
if (workflow.index("id: rom_cache") > workflow.index("id: candidate")
        or "candidate" in cache or "RGB_POCKET_SOURCE" in cache
        or 'pocket/inputs:/rgb:ro' not in cache
        or "cargo fetch --locked --manifest-path pocket/Cargo.toml" not in cache):
    raise ValueError("ROM tool preparation must use only pinned inputs before checkout")

# Check the complete download and verification commands before any PR code runs.
for crate, version, checksum in (
    ("foldhash", "0.2.0", "77ce24cb58228fbb8aa041425bb1050850ac19177686ea6e0f41a70416f56fdb"),
    ("document-features", "0.2.12", "d4b8a88685455ed29a21542a33abd9cb6510b6b129abadabdcef0f4c55bc8f61"),
    ("litrs", "1.0.0", "11d3d7f243d5c5a8b9bb5d6dd2b1602c0cb0b9db1621bafc7ed66e35ff9fe092"),
):
    commands = rf"""              cargo info --registry crates-io {crate}@{version} >/dev/null
              printf "%s  %s\n" {checksum} \
                /cache/registry/cache/*/{crate}-{version}.crate | sha256sum -c -
"""
    if cache.count(commands) != 1:
        raise ValueError(f"missing verified cache input for {crate}@{version}")

steps, fallback = workflow.split("        id: failure_record\n")
record, upload = fallback.split("      - name: ", 1)
config, script = record.split("        run: |\n")
stages = re.findall(r"^        id: (\w+)$", steps, re.M)
bindings = re.findall(r"^          (\w+): \$\{\{ steps\.(\w+)\.outcome \}\}$", config, re.M)
if stages != "space reviewed prepare rom_cache candidate fixtures checks compatibility evidence recording".split() or (
        bindings != [(stage.upper(), stage) for stage in stages]):
    raise ValueError("missing or miswired PR stage")
# Check both branches explicitly. A verified failure recording already
# carries 30-day retention and must suppress the separate failure record.
if ("if: always() && github.event.repository.private && steps.evidence.outcome == 'success'\n" not in steps
        or "if: failure() && github.event.repository.private && steps.recording.outcome != 'success'\n" not in config):
    raise ValueError("only a successful verified upload may suppress the failure record")
if ("working-directory: ${{ runner.temp }}" not in config
        or "if: failure() && github.event.repository.private && steps.failure_record.outcome == 'success'" not in upload
        or "path: ${{ steps.failure_record.outputs.manifest }}\n" not in upload
        or "retention-days: 30\n" not in upload):
    raise ValueError("failure upload must be private, manifest-only and retained for 30 days")

# Only the workflow-owned summary from the isolated, read-only build mount
# may leave the runner. Exercise the exact script against a synthetic ROM.
fixtures = steps.split("        id: fixtures\n", 1)[1].split("        id: checks\n", 1)[0]
smoke, summary = fixtures.split("rgb-pocket-host python3 -I -c '")
code, upload = summary.split("' > \"$RUNNER_TEMP/pocket/multicart.json\"")
if ("sh tools/pocket/verify-authoring.sh" not in smoke or "pocket/tools:/tools:ro" not in smoke
        or "RGB_EMULATOR_PYTHON=/tmp/emu/bin/python" not in smoke):
    raise ValueError("authoring must use the offline compiler and pinned PyBoy")
if (smoke.count("--network none") != 2 or "sh tools/verify-multicart.sh --ci" not in smoke
        or "tools/test-arcade-switch.py saves /tmp/saves /builds/pocket/arcade/rgb-multicart.gbc" not in smoke
        or "if: github.event.repository.private && steps.fixtures.outcome == 'success'" not in upload
        or "path: ${{ runner.temp }}/pocket/multicart.json\n" not in upload
        or "retention-days: 14\n" not in upload):
    raise ValueError("multicart verification must remain offline and the upload private")
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    rom = root / "pocket/multicart/rgb-multicart.gbc"
    rom.parent.mkdir(parents=True)
    rom.write_bytes(bytes(524288))
    code = textwrap.dedent(code).replace("/builds/", f"{root}/")
    cmd = ["python3", "-I", "-c", code]
    env = dict(os.environ, RGB_POCKET_REVISION="b"*40)
    actual = json.loads(subprocess.check_output(cmd, env=env))
    if actual != dict(revision="b"*40, mode="smoke", result="passed",
                      rom_sha256=hashlib.sha256(rom.read_bytes()).hexdigest(),
                      games=["lost-raven", "pressure-plate", "lantern-room"],
                      emulators=["PyBoy", "Pocket"]):
        raise ValueError("unexpected multicart summary")
    rom.write_bytes(b"incomplete")
    if not subprocess.run(cmd, env=env, capture_output=True).returncode:
        raise ValueError("short multicart accepted")

for failed in stages:
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp).resolve()
        partial = root / "pocket/verified"
        partial.mkdir(parents=True)
        (partial / "manifest.json").write_text("unverified")
        (partial / "private.gb").write_bytes(b"private")
        output = root / "output"
        outcomes = {s: "success" if i < stages.index(failed) else "skipped"
                    for i, s in enumerate(stages)}
        outcomes[failed] = "failure"
        if failed in ("checks", "compatibility"):
            outcomes["evidence"] = "failure"
        env = dict(PATH=os.environ["PATH"], RUNNER_TEMP=str(root), GITHUB_OUTPUT=str(output),
                   RGB_POCKET_REVISION="a" * 40, UNRELATED="private")
        env.update({s.upper(): value for s, value in outcomes.items()})
        subprocess.run(["bash", "-e", "-c", textwrap.dedent(script)], cwd=root, env=env, check=True)
        key, value = output.read_text().strip().split("=", 1)
        path = Path(value)
        if (key != "manifest" or path.name != "manifest.json" or path.resolve().parent.parent != root
                or list(path.parent.iterdir()) != [path] or path.is_symlink()):
            raise ValueError("failure file was not isolated")
        if json.loads(path.read_bytes()) != dict(revision="a" * 40, result="failed",
                                                retention_days=30, stages=outcomes):
            raise ValueError(f"incorrect failure evidence for {failed}")
print("Verified private failure manifests for all ten PR stages without a checkout.")
