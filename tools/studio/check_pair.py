"""Build disposable test peers with distinct app IDs. No automation entry point in the shipped apps."""
# SPDX-License-Identifier: MIT
import hashlib
import os
from pathlib import Path
import plistlib
import shutil
import subprocess
import sys
import tempfile

os.umask(0o077)
source, = (Path(sys.argv[1]) / "Builds").glob("aacf2bf63c*")
assert source.name == hashlib.sha256((source / "game.gb").read_bytes()).hexdigest()
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp).resolve() / "fixture"
    shutil.copytree(source, root, symlinks=True)
    checker = Path(tmp) / "checker"
    shared = Path("apps/StudioKit/Sources/StudioKit")
    subprocess.run(["xcrun", "swiftc", "-parse-as-library", "-D", "RGB_HANDOFF_TEST",
                    "-import-objc-header", "pocket/ffi/include/RGBPocket.h",
                    shared / "Selection.swift", shared / "Handoff.swift", "tools/studio/PairCheck.swift",
                    "pocket/target/debug/librgb_pocket_ffi.a", "-framework", "Security", "-o", checker], check=True)
    digest = hashlib.sha256(checker.read_bytes()).hexdigest()
    for role in ("Studio", "Pocket"):
        name = "RGB" + role
        contents = root / (name + ".app") / "Contents"
        (contents / "MacOS").mkdir(parents=True)
        (contents / "Resources").mkdir()
        (contents / "Info.plist").write_bytes(plistlib.dumps(dict(
            CFBundleIdentifier="org.rgb.handofftest." + role.lower(), CFBundleName=name, CFBundleVersion="1",
            CFBundleExecutable=name, CFBundlePackageType="APPL", LSUIElement=True)))
        shutil.copy(checker, contents / "MacOS" / name)
        (contents / "Resources/peer.sha256").write_text(digest)
    subprocess.run([root / "RGBPocket.app/Contents/MacOS/RGBPocket"], check=True, timeout=35)
