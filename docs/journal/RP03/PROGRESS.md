# RP03 · Own the machine and replay observations

Started 2026-12-09 04:22:54 UTC on `task/RP03-session` from
`7aa5ec71b1b7c7c72bc760538fb325b5983905f1`. RP02 supplies cycle-bounded
execution, frozen pixels and the two production cartridges. The hypothesis
is that a single worker can serialize commands and publish immutable pages
while clients encode images independently. Verify paused startup, held input,
cancellation, retry safety, history and pin lifetime. Measure memory through
ring wrap and compare paced and accelerated replays with history on and off.
Stop if the first differing checkpoint cannot be identified or timing changes.

**04:28 UTC.** An inherited CDPATH printed directory names twice inside a
shell substitution. Clearing it for each directory lookup fixed fixture
resolution. The Mac sandbox denied process memory queries. Repeating the
verifier with access to `ps` yielded RSS samples at frames 1, 300, 600,
900 and 1,300. The default ten seconds retained 598 observations at steady
state. The first wrap run used 8,176 KiB at frame 600 and 8,192 KiB at
frame 1,300. Input changes and request IDs are separate from the frame ring.

All 24 production observations and two replay files validated against the
RP00 schema. Both 12-frame routes matched in paced and accelerated execution
with history set to zero and ten seconds. Changing Right to Left first
diverged at frame 5 for each game. Binary memory and pictures stay in the
private evidence directory. The original RP02 routes also passed through
the same worker.

**04:33 UTC.** QA extended the verifier across 129 input changes, checking
mapped bytes on both sides of eviction against a run without history.
The verifier now checks all four replays and 28 observations against the
file contracts. Architecture review added a controller handoff replay,
a portable source and build-input digest, and recoverable step replies.
A retry returns the same live pin. The worker keeps 128 recent control
responses and remembers up to 2,100,000 unique requests per run. Older
retries fail closed. A reset starts a new run and clears the limit.
A cancelled step recorded 36 executed cycles before resuming.

Use the RP00 schema environment and fixtures, then run
`cargo xtask verify-pocket-games verify-pocket-session`. On macOS the
verifier needs `ps` for RSS measurements. See the [run record](20261209T042254Z.json).
The saved memory pages are local debugging evidence and include cartridge
bytes. Keep them out of publication and CI uploads.

## 2026-12-09 18:53:04 UTC · Retain replay differences

Started from `b8db27045410117b07ba0949ecb84c75367b8fe1` on
`task/RP03-replay-evidence`. The session returns the first expected
and actual observations, but only its test saves them. Check whether
the headless runner and RP06 console can retain that comparison without
modifying imported recordings or exporting private data. Require a
frame-5 mismatch in both modes, successful playback without a report,
no overwritten files and a useful error if storage fails. Stop if a
recording can select the output path or if successful replays differ.

**19:00 UTC.** Both Mac runners stopped at the altered memory digest
on frame 5. They saved identical owner-only JSON with both observations
and left the imported files unchanged. An unwritable destination
preserved the frame number in the error. The first console exercise
missed the first key press after resuming. Replaced the fixed delay
with a bounded wait for manual play and each effective input. All eight
keys, the 66 Lantern frames, 14 color frames, MCP reconnection and the
new failure checks passed. Xcode passed three tests and repeated the
existing thread priority warning during cartridge opening. A separate
invocation of the evidence test needed the revision normally set by
the aggregate runner. It passed with the baseline revision supplied.

**19:09 UTC.** Local Mac and isolated offline Linux checks passed.
Both Mac players matched the two Linux recordings through all 20
checkpoints each. The 14 compatibility cases matched on both hosts.
Only the engine digest and dependent report hashes differ from the
archived results, which retain their original identity. Security review
found no actionable issues. QA requested direct C bridge coverage.
The native rerun passed successful playback, first divergence and
overwrite refusal. The [run record](20261209T185304Z.json) identifies
private artifacts and the baseline used with the working changes.
Hosted PR and live checks remain pending.
