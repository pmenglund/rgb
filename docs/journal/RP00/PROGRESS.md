# RP00 · Baseline and inputs

Started 2026-12-09 02:41:29 UTC on `task/RP00-baseline-inputs` at
`c7efedbacbe38c590953150d9dab826e00bb7583` after plan acceptance and authorization.

The existing host, target, starter and inspection checks must pass. Both Cargo
workspaces must resolve offline after preparation. The root must still build
with Rust 1.75 and in the disposable fault-injection checkout. Fixture checks
must accept both production games and reject missing, swapped or damaged inputs.

The working hypothesis is that a separate host lockfile keeps the root offline
build independent. Comparing bytes with reviewed production digests should
catch a swap even if someone rewrites the manifest. The prerequisites are the
pinned reference archives, T01 compiler, packager and PyBoy environment, the
two production builds and a populated Cargo cache for the host workspace.

**02:45 UTC.** The original Mac checks passed. Lantern Room and Pressure Plate
matched the production hashes from V04 and P02. The starter reproduced both
the open door and the deliberately missed redraw. Only the production images
go into the [fixture manifest](../../../compatibility/rgb-pocket/production.json).

**02:50 UTC.** The older cached Linux image lacked Python. In the newer image
the root suite and disposable trace mutant built offline on Rust 1.75 with an
empty Cargo home. The host dependencies have their own lockfile. PNG and MCP
are test dependencies until the session and server need them.

**02:51 UTC.** The verifier rejected a single changed byte, a swap with the
original hashes and a swap with rewritten hashes. The JSON examples passed a
separate schema check. See the [reproduction steps](../../../compatibility/rgb-pocket/README.md).

**02:57 UTC.** QA and security review led to bounded file reads, staging
tests, pinned schema dependencies and checks for invalid layouts and input
ordering. RustSec flagged three advisories in the initial JSON dependency.
After updating to 1.0.157, the audit reported no vulnerabilities or warnings.
The clean offline Mac build passed all tests, including 13 fixture rejection
cases. The Linux foundation and mutant checks passed. CI and integration
remain pending. The [run record](20261209T024129Z.json) covers 959 seconds of
wall time. Active time and token counts were unavailable.
