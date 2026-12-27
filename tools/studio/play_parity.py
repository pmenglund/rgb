"""Opt-in Mac check of Play and dev using the same newly created game and private Pocket copy."""
# SPDX-License-Identifier: MIT
import argparse
import hashlib
import os
import re
import runpy
from pathlib import Path
import shutil
import signal
import subprocess
import tempfile
import time

repo = Path(__file__).resolve().parents[2]
bridge = repo / "pocket/target/release/rgb-pocket-mcp"
api = runpy.run_path(str(repo / "tools/pocket/test-mcp.py"),init_globals={"BINARY":bridge})
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("pair", type=Path)
parser.add_argument("--template", choices=("blank", "relay-rules"), default="blank")
args = parser.parse_args()
pair = args.pair.resolve(strict=True)
cli = pair / "Tools/bin/rgb"
with tempfile.TemporaryDirectory() as tmp:
    work = Path(tmp).resolve()
    game = work / "single"
    pocket = work / "RGBPocket.app"
    shutil.copytree(pair / "RGBPocket.app", pocket)
    env = dict(os.environ, CARGO_NET_OFFLINE="true", RGB_POCKET_APP=str(pocket))
    subprocess.run([cli, "new", "--template", args.template, game], env=env, check=True)
    # Only close the copy started for this test. Never touch a pre-existing user's Pocket.
    check = r"""
import AppKit
let url = URL(fileURLWithPath:CommandLine.arguments[1]).resolvingSymlinksInPath()
func clients() -> [NSRunningApplication] {
  NSRunningApplication.runningApplications(withBundleIdentifier:"org.rgb.pocket").filter {
    $0.bundleURL?.resolvingSymlinksInPath().path == url.path
  }
}
let limit = Date().addingTimeInterval(15)
while !clients().contains(where:{$0.isFinishedLaunching}) && Date() < limit {
  RunLoop.current.run(until:Date().addingTimeInterval(0.1))
}
guard clients().count == 1, let test = clients().first, test.isFinishedLaunching else {exit(2)}
print(test.processIdentifier)
if CommandLine.arguments[2] == "close" {
  guard test.terminate() else {exit(3)}
  let deadline = Date().addingTimeInterval(10)
  while !test.isTerminated && Date() < deadline {RunLoop.current.run(until:Date().addingTimeInterval(0.1))}
  guard test.isTerminated else {exit(4)}
}
"""
    src = work / "launch.swift"
    src.write_text(check)
    observer = work / "observer"
    subprocess.run(["xcrun", "swiftc", src, "-o", observer], check=True)
    subprocess.run([cli, "play"], cwd=game, env=env, check=True, timeout=180)
    def check_loaded():
        # Query the existing read-only Pocket status API for the exact temporary
        # app instance. No discovery of other games or opening invitation files.
        pid = int(subprocess.check_output([observer, pocket, "check"], timeout=35))
        for _ in range(20):
            sockets = subprocess.run(["/usr/sbin/lsof", "-a", "-p", str(pid), "-U", "-Fn"],
                                     text=True, stdout=subprocess.PIPE, timeout=10).stdout
            paths = re.findall(r"(/tmp/rgb-[0-9A-Fa-f-]{36})/socket\b", sockets)
            if paths:
                break
            time.sleep(0.1)
        assert len(set(paths)) == 1, ("expected one Pocket observer socket on the test process",
                                      sockets.count("/tmp/rgb-"),sockets.count("socket"))
        with api["client"]("--observe", paths[0]) as reader:
            status = reader.info()["status"]
            assert status["rom_sha256"] == expected.hex() and status["fault"] is None
    rom, = (game / "target").glob("*.gb")
    expected = hashlib.sha256(rom.read_bytes()).digest()
    try:
        check_loaded()
    finally:
        subprocess.run([observer, pocket, "close"], check=True, timeout=35, stdout=subprocess.DEVNULL)
    rom.rename(work / "first.gb")
    with subprocess.Popen([cli, "dev"], cwd=game, env=env, stdout=subprocess.PIPE, text=True) as watcher:
        try:
            check_loaded()
            assert hashlib.sha256(rom.read_bytes()).digest() == expected
            print("Play and dev launched Pocket with identical preview bytes", expected.hex())
        finally:
            if watcher.poll() is None:
                watcher.send_signal(signal.SIGINT)
            assert watcher.wait(timeout=15) == 0
