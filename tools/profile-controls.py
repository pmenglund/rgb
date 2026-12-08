"""Run the two diagnostic source changes in fresh, disposable target workspaces."""
import json
import os
import runpy
import subprocess
import sys
from pathlib import Path

here = Path.cwd()
scratch, llvm = map(Path, sys.argv[1:3])
metering = runpy.run_path(str(here/"tools/benchmark-demo.py"))
benchmark = runpy.run_path(str(here/"tools/benchmark-target.py"))


def prepare(example):
    workspace = scratch / example
    subprocess.run(["sh", "tools/prepare-target-workspace.sh", example, workspace], check=True)
    return workspace


def replace(path, old, new):
    source = path.read_text()
    if source.count(old) != 1:
        raise ValueError(f"control source changed: {path.name}")
    path.write_text(source.replace(old, new))


def reset_control():
    workspace = prepare("demo-rom")
    replace(workspace/"crates/rgb-vm/src/lib.rs", "        self.globals.fill(0);\n        self.stack.fill(0);", "")
    build = scratch/"single-use"
    subprocess.run(["sh","tools/build-demo.sh",build,workspace],check=True,
                   env=dict(os.environ, RGB_REPLAY_STATE="0"))
    path, layout, bank, wait, memory = metering["configuration"](build,True)
    meter = metering["FrameMeter"](bank,wait,memory["static_end"],memory["initial_sp"],None)
    observed = metering["DEMO"]["replay"](path,layout,production=True,observer=meter)
    gold = json.loads((here/"docs/journal/P01/comparison.json").read_text())
    if observed["frames"] != [dict(row,state=None) for row in gold["frames"]]:
        raise ValueError("reset control changed gameplay")
    return dict(rom_sha256=observed["rom_sha256"],matched_frames=len(observed["frames"]),
                active_cycles=[row["active"] for row in meter.frames],
                worst_upper=max(row["upper"] for row in meter.frames))


def inline_control():
    workspace = prepare("bench-rom")
    for path, signature in [("crates/rgb-vm/src/lib.rs","    fn byte(&mut self)"),
                            ("crates/rgb-target/src/lib.rs","    fn read_rom(&mut self, location:")]:
        replace(workspace/path, signature, "    #[inline(always)]\n"+signature)
    example = workspace/"examples/bench-rom"
    subprocess.run(["cargo","gb","build"],cwd=example,check=True,
                   env=dict(os.environ,CARGO_TARGET_DIR=str(workspace/"target"),CARGO_NET_OFFLINE="true"))
    if (workspace/"Cargo.lock").read_bytes() != (here/"examples/bench-rom/Cargo.lock").read_bytes():
        raise ValueError("inline control lockfile differs")
    build = example/"target"
    subprocess.run([sys.executable,"tools/benchmark-symbols.py",llvm,build/"rgb-bench-rom.elf",
                    build/"symbols.json"],check=True)
    return benchmark["report"](build)


scratch.mkdir(parents=True)
result = {"omit_array_clears":reset_control(), "inline_byte_and_rom_read":inline_control()}
Path(sys.argv[3]).write_text(json.dumps(result, indent=2)+"\n")
