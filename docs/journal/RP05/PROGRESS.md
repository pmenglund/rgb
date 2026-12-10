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

## Retrospective doorway history

Started 2026-12-09 19:09:45 UTC on `task/RP05-running-history` from
`d44021be8ef246497489b49cd3fdd4a9bfaa0e80`. RP03 supplies the held
inputs and history ring. RP04 supplies the named game and crossing
route. RP06 supplies the native host. Test whether an observer can
recover the two latch pictures after the player reaches (10, 8) while
play continues. Compare both pictures, machine and game values with
direct steps, then repeat with accelerated headless playback. Stop
on lost history, an input change, a pause or a changed capture.

**19:13 UTC.** The stepped route reached frame 53 but its original
export ended at frame 16, which dropped the later inputs. Included
the final checkpoint. All three instrumented variants now replay to
the far side with history on and off. The running native observer
read 52 published frames, let play advance, then matched the stepped
observations on frames 15 and 16 without changing the input log.
Both Mac runners replayed the Linux inspection route through frame
53. The first Mac compatibility invocation used the diagnostic root
for all files and correctly reported missing public inputs. Repeating
with separate public and diagnostic paths passed all 14 cases.

**19:15 UTC.** The aggregate on each host passed 685 MCP calls across
14 tools. The two hosts matched for all 40 scripted observations and
the nine private checkpoints, including their pictures and mapped
bytes. Both Mac modes also replayed both selected Linux recordings
through frame 20. The independent QA review found no actionable
issues. See the [run record](20261209T190945Z.json) for hashes and
commands. No private checkpoint data entered the CI selection.
Hosted PR and credentialed live evidence remain pending.

## 2026-12-10 06:25:15 UTC · Return state with authorized tool errors

At `21fa4c0` the stdio test reproduced a rejected button mask without
run state. Missing game objects also bypassed the worker status lookup.
Both now return the current state when authorized. Missing or wrong
required sessions and forbidden controls still return no status.

Security review found no issues. QA requested a retry after the game
moves. The client now times out after 4,000 cycles, advances to frame 2
and retries the original step. The response retains its exact stopping
point and the worker stays at frame 2. The final Mac and Linux protocol
tests passed 691 and 694 calls across all 14 tools. Both full aggregates
and the console exercise passed. Both Linux recordings matched through
frame 20 in both Mac players.

[Run record](20261210T062515Z.json) · Finished at 06:31:13 UTC after 358 seconds.
