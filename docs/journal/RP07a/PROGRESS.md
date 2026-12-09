# RP07a · Run the scripted player offline

Started 2026-12-09 05:21:29 UTC at `079eb12adc78016137255f1f123299c8d3159856`
on `task/RP07a-offline-verification`. The RP05 Linux protocol and RP06
Mac replay must agree on one sanitized timeline. Test whether a cold
provisioning job can prepare inputs for a network-disabled, read-only
checkout. Require explicit failures for missing fixtures, gameplay, replay
and authorization regressions. Check retained evidence for secrets, raw ROM
bytes and memory. Stop publication if access or retention cannot be verified.
The owner's live authentication decision remains deferred.

**05:30 UTC.** The first Linux run stopped during executable selection.
Debian jq 1.6 returned status 4 for a final Cargo event with no match.
Selecting from the full event array worked on macOS and Linux. From an
empty registry cache, the pinned host image fetched locked dependencies
and then passed the offline suite on a read-only checkout. A separate
fresh Mac target build reproduced all five cartridge roles byte for byte.
Linux used those same Mac-built fixtures. The cold Linux compiler bootstrap
and hosted pull request remain unverified.

**05:34 UTC.** The isolated runner selected 86 files and checked them
again after the writer exited. Both Mac replay modes verified all 20
frames of each Linux recording. The opening at frame 16 matched the latch
in both builds, with bars visible only in the missed redraw. Disposable
changes to memory, gameplay, observer outcomes, the file list and retention
failed their intended checks. A withheld faulty cartridge produced an
explicit input failure and a 30-day manifest. The repository reported
private visibility and a 90-day retention limit. No artifact was uploaded.

**05:40 UTC.** QA replaced a PNG and updated its file hash. The verifier
now decodes the RGB rows and checks them against the sibling observation.
A disposable frame swap with an updated manifest fails this check. Security
review prompted separate preparation and candidate checkouts. The workflow
pins [the reviewed scripts](../../../tools/pocket/ci.sh) at
`6822f2812b5424d8363720fb7d1fb32a958e24bc`. The networked containers see
only the compiler setup, manifests, locks and empty Cargo targets. The
offline verifier reads the finished recording from a read-only mount.

Both images rebuilt with checked package inventories and Rust component
digests. The Linux cargo-gb install and offline resolution of both target
lockfiles passed. The packager runs as a Cargo subcommand with its bin
directory on PATH and only accepts build, run and clean. An exploratory
help probe was unsupported. No cache is shared across workflow runs.

**05:41 UTC.** The pinned tooling checkout and separate candidate passed
the Linux verification and upload checks locally. The final Mac and Linux
runs each exercised 519 MCP calls. Compared every observation, excluding
volatile handles, and both input logs. Both console and headless replays
passed through frame 20 for each role. The [record](20261209T052129Z.json)
lists hashes, commands and limits. The workflow passed actionlint. The
hosted PR and the cold Linux compiler remain pending. RP07b stays deferred.
