"""Opt-in, attended GUI evaluation. No key handling or automatic model requests."""
# SPDX-License-Identifier: MIT
import argparse
import hashlib
import json
from pathlib import Path
import secrets
import subprocess
import tempfile

parser = argparse.ArgumentParser()
parser.add_argument("pair", type=Path, help="paired Mac installation directory")
parser.add_argument("--attended", action="store_true", help="open the native clients for human-reviewed requests")
parser.add_argument("--check-login", action="store_true", help="check Codex sign-in without sending game data")
opts = parser.parse_args()
support = Path.home() / "Library/Application Support/RGB Studio/Builds"
doors = []
for prefix in ("4698834cea", "aacf2bf63c"):
    path, = support.glob(prefix + "*")
    rom = path / "game.gb"
    assert path.name == hashlib.sha256(rom.read_bytes()).hexdigest()
    doors.append(rom)
pair = opts.pair.resolve(strict=True)
for app, peer in [("RGBPocket","RGBStudio"),("RGBStudio","RGBPocket")]:
    pin = (pair / (app+".app") / "Contents/Resources/peer.sha256").read_text().strip()
    binary = pair / (peer+".app") / "Contents/MacOS" / peer
    assert pin == hashlib.sha256(binary.read_bytes()).hexdigest()
print("Verified the paired installation and both synthetic examples.")
if opts.check_login or opts.attended:
    root = Path(__file__).resolve().parents[2]
    with tempfile.TemporaryDirectory() as work:
        helper = Path(work) / "login"
        shared = sorted((root / "apps/StudioKit/Sources/StudioKit").glob("*.swift"))
        subprocess.run(["xcrun", "swiftc", "-parse-as-library", *shared,
                        root / "tools/studio/Login.swift", "-o", helper], check=True)
        subprocess.run([helper], check=True)
if not opts.attended:
    raise SystemExit(0)

# Only the author can review and send from the app. Do not log replies or credentials.
secrets.SystemRandom().shuffle(doors)
scores = []
for index, rom in enumerate(doors):
    print("Case", index+1, "of 2. Step onto the switch, pause and inspect the door.")
    subprocess.run(["open", "-n", pair / "RGBPocket.app", "--args", "--rom", rom], check=True)
    print("Ask why the bars are still there. Review the request in Pocket and resume while waiting.")
    visible = input("Independent scorer, did the answer report clear or barred? [clear/barred/unknown] ")
    citations = input("Does the answer cite the correct frame, latch, visible result and relevant write? [yes/no] ")
    scores.append(citations == "yes" and visible == ("clear" if rom.parent.name.startswith("4698") else "barred"))
with tempfile.TemporaryDirectory() as work:
    game = Path(work) / "intake"
    cli = pair / "Tools/bin/rgb"
    subprocess.run([cli,"new","--template","relay",game],check=True)
    path = game / "assets/studio.json"
    expected = json.loads(path.read_bytes())
    assert expected["rooms"][1]["objects"][4]["x"] == 7
    expected["rooms"][1]["objects"][4]["x"] = 8
    subprocess.run(["open","-n",pair/"RGBStudio.app","--args","--project",game],check=True)
    input("Ask to move the Intake sentry one cell right. Review, apply, save and close the disposable game, then press Return. ")
    scoped = json.loads(path.read_bytes()) == expected
    if scoped:
        subprocess.run([cli,"test","tests/route.json"],cwd=game,check=True)
print(json.dumps({"door_answers":scores,"intake_move":scoped}))
raise SystemExit(0 if all(scores) and scoped else 1)
