# Running RGB tasks through Cargo

On 2026-12-08, the project moved its 13 Make targets to `cargo xtask`. Developers can build Lantern Room with `cargo xtask demo` and list every task with `cargo xtask --help`. The upstream GBVM test cartridge still builds with its own Makefile.

Local verification on Apple Silicon used the pinned compiler, emulator and C reference archives. The host checks passed, the boot cartridge answered the emulator challenges, and the playable Rust ROM matched the recorded P01 SHA-256. The full pilot replay matched all 66 frames and rebuilt the evidence ZIP with the Cargo runner sources. The profile check reproduced the timing measurements twice, including the existing lantern CPU budget miss.

## Launch RGB Pocket from Cargo

On 2026-12-09, `cargo xtask pocket target/rgb-pocket/fixtures/lantern-room.gb`
built the shared Xcode scheme and started a new process with the requested
ROM. An incremental build from `crates/xtask` passed with the native Mac
architecture selected explicitly. A stand-in for `open` checked the bundle
and arguments on that second run. Missing inputs and build failures stopped
before launch. Relative and absolute paths with spaces passed after the
test accounted for the Mac’s `/var` alias. Formatting and Clippy passed.

```json
{"task_id":"xtask","run_id":"20261209T211642Z","baseline":"5482afff2b21040e2b833e2784d2007c92a86ce5","start_utc":"2026-12-09T21:16:42Z","end_utc":"2026-12-09T21:20:27Z","elapsed_seconds":225,"active_seconds":null,"tokens":null,"cost":null,"rustc":"1.100.1","xcode":"27.2","platform":"macOS arm64","rom_sha256":"9fb9d6be478bee387fa641ca354dedbd763262355ba746084186755e641ceb42","result":"passed"}
```

## 2026-12-11 UTC · Verify the launcher from the primary checkout

The primary checkout lacked the local launcher and the sample cartridges.
The earlier Lantern Room build had a different digest. Left that build
intact and prepared verified copies from the PR 8 build under the ignored
fixture directory. All 10 files matched, including the inspection inputs
and descriptors. The launcher and documentation remain local edits.

The exact Cargo command opened Lantern Room. A read-only MCP observer
confirmed the reviewed ROM digest and 30 frames of progress in half a
second without a fault. Formatting and Clippy passed. The xtask test
target contained no tests. Keep recordings and session credentials private.

```json
{"task_id":"xtask","run_id":"20261211T003035Z","baseline_commit":"6c8f29d23adaa72e8f44d8836146eff289c56ed1","result_commit":null,"agent":"Codex","start_utc":"2026-12-11T00:30:35+00:00","end_utc":"2026-12-11T00:33:57+00:00","elapsed_seconds":202,"active_seconds":null,"queue_seconds":null,"tokens":null,"cost":null,"platform":"macOS arm64","rustc":"1.100.1","xcode":"27.2","rom_sha256":"9fb9d6be478bee387fa641ca354dedbd763262355ba746084186755e641ceb42","frames":[5315,5345],"fault":null,"result":"passed","commands":["cargo xtask --help","cargo xtask pocket target/rgb-pocket/fixtures/lantern-room.gb","cargo fmt -p xtask --check","cargo test --offline --locked -p xtask","cargo clippy --offline --locked -p xtask --all-targets -- -D warnings","rgb-pocket-mcp --observe <session>"],"human_interventions":["Reported the missing pocket command in the main checkout."]}
```
