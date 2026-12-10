"""Run the published pilot or profile with its original game and measurement tools."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile


REVISIONS = {
    # The B02 control predates both the script launch and operand fetch changes.
    "tools/verify-demo.sh": "33f71157d9109ea63645d009ee110355e17cf103",
    "tools/verify-viability.sh": "33f71157d9109ea63645d009ee110355e17cf103",
    "tools/verify-pilot.sh": "3e55a6237506f59e2a255b8d6ab6d6d569e45a06",
    "tools/verify-vm-profile.sh": "f41e3082d1ec5c8aaec22db2f73f8a47606e6602",
}
script, = sys.argv[1:]
if script not in REVISIONS:
    raise SystemExit("Unknown historical pilot task")

# Keep caller-relative paths and virtualenv executable symlinks valid in the snapshot.
env = os.environ.copy()
env["RGB_EVIDENCE_DIR"] = env.get("RGB_EVIDENCE_DIR") or "target/i01"
for key in ("RGB_EVIDENCE_DIR", "RGB_ARCHIVE_DIR", "RGB_ORACLE_DIR", "RGB_GAME_C_DIR",
            "RGB_DEMO_C_DIR", "RGB_BENCHMARK_DIR", "RGB_HOST_BIN", "RGB_LLVM_BIN",
            "RGB_TRACE_BINARY", "RGB_MUTANT_BINARY", "CARGO_TARGET_DIR"):
    if env.get(key):
        env[key] = os.path.abspath(env[key])
if "/" in env.get("RGB_EMULATOR_PYTHON", ""):
    env["RGB_EMULATOR_PYTHON"] = os.path.abspath(env["RGB_EMULATOR_PYTHON"])

with tempfile.TemporaryDirectory() as directory:
    archive = Path(directory) / "pilot.tar"
    revision = REVISIONS[script]
    print(f"Reproducing {script} from local Git commit {revision[:7]}", flush=True)
    result = subprocess.run(["git", "archive", "--format=tar", "-o", archive, revision])
    if result.returncode:
        raise SystemExit(f"Could not archive {revision}. Use a checkout containing the pilot history.")
    subprocess.run(["tar", "-xf", archive, "-C", directory], check=True)
    subprocess.run(["sh", script], cwd=directory, env=env, check=True)
    if script == "tools/verify-pilot.sh":
        receipt = "delivery-receipt.json"
        expected = Path(directory) / "docs/journal/I01" / receipt
        actual = Path(env["RGB_EVIDENCE_DIR"]) / receipt
        if actual.read_bytes() != expected.read_bytes():
            raise SystemExit("Historical package differs from the published I01 receipt")
