# RP05 · Give Codex private access to a running session

Started 2026-12-09 04:42:53 UTC on `task/RP05-local-mcp` at
`d72fab9cdd3d1813c2da0162e55eb5a0b2e098f9`. Use RP03 ownership and RP04
typed snapshots. The hypothesis is that an authenticated local bridge
can enforce controller grants at execution while keeping reads independent.
Require real stdio requests, owner-only attachment, safe revocation,
reconnects, stale and duplicate controls, ordinary ROM reads and both
P05 diagnoses. Stop on secret exposure or unapproved machine mutation.
Live authentication remains deferred to RP07b.

**04:50 UTC.** Headless requests worked on the first run. The sandbox
prevented private socket binding. With socket access, the first attached
observer lost its connection after authentication. Accepted sockets on this
Mac inherited nonblocking mode. Explicit blocking reads fixed the failure.

**04:53 UTC.** Both workspaces passed tests, formatting and Clippy. The
scripted run exercised all 14 tools, including two clients racing for one
invitation and a stalled observer. Both returned images matched the P05
captures byte for byte after decoding. The local advisory database reported
an xattr warning on rustix 1.1.5. Pinning 1.1.6 cleared the warning.

**04:56 UTC.** Independent review led to a synchronized controller race,
mid-step cancellation and history tests through MCP. The session now rejects
windows over 20 seconds and caps the ring at 1,200 frames. The launcher
checks opened files without following final symlinks. All local checks
passed again. See the [run record](20261209T044253Z.json) and
[launcher guide](../../../pocket/mcp/README.md). CI and live R5 remain pending.
