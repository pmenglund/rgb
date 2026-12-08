# T02 · Graphics and input on the Rust target

## Local run plan

Started 2026-12-08 03:43:06 UTC from `ea28d62`. The owner approved using the verified local T01 compiler and emulator. Cloud verification stays open under T01. The physical Chromatic test is deferred until the owner has the device.

Build an original Rust cartridge twice and compare the ROM bytes. The hypothesis is that Rust can sample a directional button and update a visible tile during VBlank. Replay a fixed sequence of presses, holds and releases, observe the rendered pixels and verify when the cartridge writes to video memory. Preserve the ROM digest, the replay results and a command to reproduce them. A deliberate fault must be detected.

## What ran locally

The tile moves one square for each fresh left or right press, stays put while held and stops at both screen edges. The replay also presses an unrelated button. It checks the complete 160 × 144 image on every replay frame. When a press moves the tile, the cartridge erases the old map cell and fills the new one during the same VBlank. The next completed scanout shows the new location.

The two clean Rust builds produced identical 32 KiB cartridges. The test covered 69 frames and observed all 60 gameplay stores on scanline 144 in LCD mode 1. Removing the button-edge check and moving the writes one scanline early each caused the expected failure. Replaying the Mac-built cartridge on offline Linux produced the same report. The Chromatic run is deferred and T01 Cloud verification remains pending.

To reproduce, prepare the [T01 compiler and emulator](../T01/BUILD.md), then run `cargo xtask verify-input` from the repo root. The ROM, JSON frame trace and a screenshot land in `target/t02/`, or use `RGB_EVIDENCE_DIR` to select a directory. The tile pattern and Rust program are original to RGB. The cartridge links the same pinned `gb-rt` entry and startup as T01. [Dependency notice](../../../LICENSES/Rust-GB-MIT.txt)

[Frame trace](replay.json) · [Emulator screenshot](right.png) · [Local run record](local-input.json)

### Linux emulator replay

With the T01 Linux wheels in `WHEELS` and the Mac-built cartridge in `ROM` (both absolute paths), run this from the repository root. The container installs only the pinned local wheels and compares the full report to the Mac result.

```sh
docker run --rm --platform linux/amd64 --network none --read-only --cap-drop ALL \
  --security-opt no-new-privileges --user 65534:65534 --tmpfs /tmp:exec,mode=1777 \
  -w /rgb -v "$PWD:/rgb:ro" -v "$ROM:/input.gb:ro" -v "$WHEELS:/wheels:ro" \
  python:3.13-slim-bookworm@sha256:f0fa218d5b06f9b9235024fa061cde2cb141f726de52134471053d2d9b5324a3 \
  sh -ec 'python -m venv /tmp/emulator
    /tmp/emulator/bin/pip install --no-index --find-links=/wheels --require-hashes -r tools/emulator-requirements.txt
    /tmp/emulator/bin/python tools/test-input-rom.py /input.gb /tmp/replay.json
    cmp /tmp/replay.json docs/journal/T02/replay.json'
```

A clean checkout of `b8d19f7` reproduced the result. QA identified a missing check on the saved screenshot. Verification now compares each independent capture with the committed image. [Measured token usage](token-usage.json)
