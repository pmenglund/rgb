# RP11 · RGB Pocket CPU and memory

The reviewed Mac build used **58% less CPU time** and **39% less peak resident memory** while scrolling. The session without the UI used **48% less CPU time** and **76% less peak memory** on the six-rune route. The same cartridge still produces matching game states, pictures, stereo samples and cycle counts. The default history remains ten seconds.

## Final measurements

The review fixes passed all ten Mac tests and the full scripted suite. Three further Mac trials matched all input counters and image digests. The scrolling median was 0.872 CPU seconds over ten seconds, down from 2.097. The individual times were 0.734, 0.872 and 1.903 seconds, so CPU savings vary. Median peak RSS fell from 109.8 to 66.7 MiB. The Mac benchmark ran in a silent background window. It excludes WindowServer and speaker playback.

In three further pairs of session runs, the default window used 1.297 CPU seconds and 24.1 MiB, down from 2.493 seconds and 100.0 MiB. A second 54,000-frame pair used 17.420 CPU seconds and 44.7 MiB, down from 35.802 seconds and 128.2 MiB. All four short workloads and the long run matched their original frame, state, cycle, PCM and history checks. See `post_review` in [run.json](run.json).

## Initial measurements before review

The control is the local game merge `16e97fe`. The [plan](../../initiatives/the-lost-raven/performance/plan.md) began at 03:45:39 UTC on 2026-12-11. All measurements used the same Apple Silicon Mac, macOS 27.2.1 and Rust 1.100.1. CPU seconds measure process user plus system time. RSS is the process high-water mark, including startup, in MiB. Smaller is better.

| Workload | CPU seconds before → after | Peak MiB before → after | Retained frames |
| --- | ---: | ---: | ---: |
| Mac, 600 scrolling frames | 2.097 → 0.762 | 109.8 → 66.9 | 10 s setting |
| Session, six-rune route, 10 s | 2.412 → 1.267 | 99.4 → 24.0 | 595 |
| Session, title, 10 s | 2.149 → 1.010 | 36.7 → 11.9 | 598 |
| Session, six-rune route, latest only | 2.358 → 1.083 | 5.2 → 5.1 | 1 |
| Session, six-rune route, 20 s | 2.425 → 1.284 | 115.6 → 36.5 | 1,191 |
| Session, return route plus idle, 54,000 frames | 35.710 → 16.888 | 130.0 → 44.6 | 598 |

The [Mac test](../../initiatives/the-lost-raven/performance/mac/plan.md) used three fresh processes per build and workload. It draws and hashes each picture in a background window at 60 steps per second. Playback through the speakers is excluded. Across ten seconds of scrolling, median CPU usage was equivalent to 21.0% → 7.6% of one core. WindowServer runs in another process. The Mac peak missed the experimental 50% memory goal. The same app peaked at 57.5 MiB even on the static pause test.

Each short session row reports five alternating pairs of 3,600 frames. The benchmark drains audio and reads game state every frame. It pins, checks and releases every picture left in the history after playback. These costs are included in the CPU measurement. The ten-second control varied from 56.9 to 101.5 MiB across processes. The optimized build stayed near 24 MiB. History expires by emulated cycle, so the count varies with LCD-off time during room changes.

The last row is a single longer pair. It covers 40,308 recorded game updates and then releases the controls through frame 54,000, about 15 minutes of emulated time. The optimized process peaked at 44.6 MiB. A separate sampled run rose in steps, stayed near 40 MiB late in play and reached 44.4 MiB at the last sample. The harness issues a unique step request per frame. The worker keeps request digests to reject duplicates. This differs from normal live play and the experiment does not establish constant memory over arbitrary run lengths.

## Changes and tradeoffs

A sample of the existing Mac preview pointed to LCD ticking, bus reads and whole-console SwiftUI updates. The [emulator work](../../initiatives/the-lost-raven/performance/core/plan.md) schedules LCD and oscillator events, decodes visible tile spans once and caches palette colors. ROM fetches still use bus arbitration during DMA.

Snapshots borrow contiguous mapped pages, compare bytes with the preceding frame and copy only changes. Bank boundaries and dynamic I/O fall back to individual reads. Older pictures use lossless RGB runs if they fit within the raw picture size. Repeated pictures share the encoding. The newest frame stays immediately available. Reconstructing a historical picture now costs a decode. Existing pins keep their original bytes, even after eviction.

Only the LCD subscribes to picture changes. Identical pictures reuse the prior CGImage. The command `cargo xtask pocket <rom>` builds the Release configuration. Xcode still supports Debug for development.

## Reproduce

Use the [Pocket host dependencies](../../../compatibility/rgb-pocket/README.md) and [Lost Raven toolchain](../../../examples/lost-raven-rom/README.md). Generate the ROM and routes with `cargo xtask verify-lost-raven`, then return to the host toolchain. From the repository root, build the identical benchmark against the archived control and the candidate.

```sh
set -eu
out="$PWD/target/rp11"
mkdir -p "$out"
base=$(mktemp -d "$out/base.XXXXXXXX")
git archive 16e97fe | tar -x -C "$base"
mkdir -p "$base/pocket/session/examples"
cp pocket/session/examples/perf.rs "$base/pocket/session/examples/"
for tree in "$base" "$PWD"; do
    CARGO_TARGET_DIR="$tree/pocket/target" cargo build --release --locked --offline \
      --manifest-path "$tree/pocket/Cargo.toml" --example perf
done
before="$base/pocket/target/release/examples/perf"
after="$PWD/pocket/target/release/examples/perf"
rom=target/lost-raven/lost-raven.gbc
python3 tools/pocket/measure.py "$before" "$after" "$rom" \
  target/lost-raven/six.route > "$out/paired.json"
python3 tools/pocket/measure.py "$before" "$after" "$rom" \
  target/lost-raven/return.route --soak > "$out/soak.json"
```

## Validation

- `cargo xtask verify` passed the workspace and pinned GBVM reference build.
- `cargo xtask verify-pocket` passed formatting, tests and Clippy in both workspaces, contracts, games, session, inspection, MCP, FFI, replay and evidence checks.
- `cargo xtask verify-pocket-cpu` passed all 498,000 register, memory and cycle comparisons. `cargo xtask verify-pocket-compat` passed 14 public cases.
- `cargo xtask verify-lost-raven` matched 82,317 game updates and 279 selected RGB555 frames against PyBoy. The rebuilt cartridge, four routes and all four Pocket audio clips retained their original SHA-256 hashes.
- `sh tools/pocket/verify-console.sh` and all ten final Xcode tests passed. Xcode still warns that opening a cartridge can make the main thread wait for a lower-priority worker. The launcher built the Release app and a local test double verified the actual app path and ROM arguments without launching an extra window.

The first measurement used a restricted system counter, so paired runs use per-process wait4 data. The example needed explicit SHA-256 hex formatting and two Clippy fixes. The console verification runs as a shell script. A launcher check initially compared equivalent paths as strings and now compares their filesystem identities.

## Independent review

QA found no actionable regressions. Architecture review identified two fragile assumptions. The worker now reads frame numbers, cycle counts and frame summaries without receiving an archived snapshot with detached pixels. Access to the newest full image checks its byte length. The console now observes cartridge changes directly so its Open button updates independently of unrelated status changes. The added native test checks open and close notifications.

[Machine-readable record](run.json). Large logs and private recordings stay in `target/rp11`. No new upstream source, dependencies, public uploads, physical hardware tests or changes to the cartridge.
