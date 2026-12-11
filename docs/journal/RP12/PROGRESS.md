# RP12 · Shared Pocket engine performance

Compared with `7e87ffd`, the full headless session used **7.5–17.6% less process CPU time** and **16.6–48.1% less peak resident memory** across five games on an Apple Silicon Mac. The ROMs were identical in each comparison. [V05](../V05/PROGRESS.md) measures the separate GBVM change on the cartridge.

## Fixed-input replays

Each row reports medians of five alternating pairs of fresh release processes, 3,600 completed frames per run and ten seconds of history. CPU includes startup, controller requests, game execution, sound draining and history readback. Peak RSS covers the whole process. The last column gives a separate three-pair comparison that changes only `rgb-emulator` and keeps the old session. It isolates the effect of emulator changes on the same workload.

| Workload | CPU seconds before → after | Peak MiB before → after | Emulator changes alone, CPU saved |
| --- | ---: | ---: | ---: |
| Lantern Room | 0.889 → 0.793 | 7.69 → 6.33 | 9.9% |
| Pressure Plate | 0.901 → 0.808 | 7.45 → 6.22 | 9.1% |
| GB Pong | 1.106 → 0.912 | 24.08 → 12.50 | 13.2% |
| GBC Conway | 1.917 → 1.774 | 11.94 → 7.66 | 6.2% |
| Lost Raven | 1.226 → 1.121 | 24.14 → 13.84 | 4.2% |

The two room games follow a repeating square. Pong alternates up and down. Conway starts Gosper and runs without further input. Lost Raven follows the six-rune route. The harness hashes every picture, cycle count, CPU registers, interrupt flags, selected ROM bank, input, 18 bytes of state and stereo PCM. It also samples accessible ROM, video RAM, WRAM, the mirror, OAM and high RAM every 60 frames and at the end. Every retained picture is pinned, decoded and checked. All comparisons matched, including the retained counts of 595–598 frames.

Lost Raven's three-pair controls gave the following medians. Latest-only CPU dropped from 1.071 to 0.999 seconds, with a small peak increase from 4.86 to 4.94 MiB. At twenty seconds CPU dropped from 1.296 to 1.172 seconds and peak RSS fell from 36.53 to 20.53 MiB. One 54,000-frame return-route pair used 17.160 → 15.472 CPU seconds and 44.58 → 24.61 MiB. The driver generates fresh request IDs. Their retained digests contribute to long-run memory use.

## Where the savings came from

A three-second macOS sample at 1 ms intervals placed the hardware clock and instruction dispatch among the largest CPU costs on both Pong and Lost Raven. The emulator now handles an idle HALT cycle directly, isolates split instructions, keeps mixing and mapped reads out of the common path, skips inactive timer edge checks and fills blank tiles directly. Two image buffers suffice because no scanlines are drawn during VBlank. Interrupt and cancellation checks still run on the same boundaries. Inlining alone gave inconsistent results.

Pong's control heap had 597 allocations of 28 KiB. Small changes to the ball and paddles used to duplicate the compressed screen. History now shares identical eight-row bands. Each band keeps raw RGB or lossless runs, so a capture needs no older frames to decode it. The newest picture and existing pins remain complete. The heap sample showed fewer live bytes (20.1 → 6.4 MiB on Pong and 11.5 → 8.1 MiB on Lost Raven) and more small allocations. The samples were taken about 600 ms after launch and can land on different frames.

The band change alone barely helped Conway. Aligning memory snapshots to 512-byte pages lets each WRAM mirror reuse the current page, including changes in the selected bank. The last page still samples dynamic I/O byte by byte. This costs a larger table of references per snapshot.

## Console and verification

Three pairs of silent background Mac runs used the [RP11 presentation driver](../../initiatives/the-lost-raven/performance/mac/plan.md), 180 warmup frames and 600 scrolling frames. The same Swift sources linked each Rust library. All six picture digests and image-creation counts matched. Peak RSS fell from 66.94 to 62.09 MiB. Median CPU was 0.977 → 0.786 seconds, but the ranges overlapped (0.729–1.454 and 0.691–2.140). Treat the UI CPU result as inconclusive. Measurements exclude WindowServer and speaker playback.

The workspace, scripted Pocket checks, 498,000 CPU comparisons, 14 public compatibility cases, 82,317 Lost Raven updates, 279 RGB555 comparisons, native console and ten Xcode tests passed locally. QA review added a double-speed HALT test across HBlank DMA and VBlank, plus a raw-picture pin test through eviction. Both passed. A deliberate mismatch in each of the eight compared output fields was rejected. An initial Clippy warning in test code was corrected before rerunning verification.

## Reproduce

Use [the pinned ROMs](../../../compatibility/rgb-pocket/README.md) from the control revision, including the V04 Lantern Room image. Set `RGB_POCKET_FIXTURES` and `RGB_POCKET_COMPAT` to their local directories. Build the [Lost Raven inputs](../../../examples/lost-raven-rom/README.md) with `cargo xtask verify-lost-raven` and return to Rust 1.100.1. Run from the repository root.

```sh
set -eu
mkdir -p target
out=$(mktemp -d "$PWD/target/rp12.XXXXXXXX")
for name in before engine after; do
    mkdir "$out/$name"
    git archive 7e87ffd | tar -x -C "$out/$name"
    cp pocket/session/examples/perf.rs "$out/$name/pocket/session/examples/"
    if [ "$name" != before ]; then
        cp crates/rgb-emulator/src/*.rs "$out/$name/crates/rgb-emulator/src/"
    fi
    if [ "$name" = after ]; then
        cp pocket/session/src/history.rs pocket/session/src/snapshot.rs "$out/$name/pocket/session/src/"
    fi
    (cd "$out/$name" && cargo build --locked --offline --release --manifest-path pocket/Cargo.toml --example perf)
    cp "$out/$name/pocket/target/release/examples/perf" "$out/$name-perf"
done
before="$out/before-perf"
after="$out/after-perf"
python3 -B tools/pocket/measure-games.py "$before" "$after"
python3 -B tools/pocket/measure-games.py "$before" "$out/engine-perf" --trials 3
rom=target/lost-raven/lost-raven.gbc
python3 -B tools/pocket/measure.py "$before" "$after" "$rom" target/lost-raven/six.route --trials 3
python3 -B tools/pocket/measure.py "$before" "$after" "$rom" target/lost-raven/return.route --soak
```

Switch to the selected production fixtures before running `cargo xtask verify verify-pocket verify-pocket-cpu verify-pocket-compat`. See the [plan](../../initiatives/rgb-pocket/performance/plan.md) and [run record](run.json) for UTC times, machine details, input hashes and individual measurements. ROMs and raw profiles remain local. This work uses original Rust changes, with no new upstream logic or dependencies. Hosted CI, hardware and publication are pending.
