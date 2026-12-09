# RP07b · Live Pressure Plate diagnosis

## 2026-12-09 21:07:27 UTC

Baseline `5482aff` on Apple Silicon. The owner added the GitHub Actions
repository secret `OPENAI_API_KEY`. Keep the retry local. No push, remote
settings changes, or paid calls. Can the existing stdio server and replay
checker validate the diagnosis without retaining prompts or raw transcripts?

Exercise the selected Pressure Plate builds with real MCP calls and a local
stand-in for the model. Require a closed-to-open latch transition, a matching
diagnosis of the door pixels, real controls and deterministic replay. Reject
missing or inconsistent evidence. Stop before hosted testing. Live R5 remains
pending until the trusted merged revision runs with Codex on Linux and
replays on both Mac paths using identical fixtures.

## 2026-12-09 · Local verification

The [workflow](../../../.github/workflows/rgb-pocket-live.yml) targets private
pushes to main. A pinned Responses proxy takes the API key on stdin. Only
the model client talks to the proxy. The MCP server starts with an empty
environment and sees one cartridge under the name `plate`.

The [offline run](20261209T210727Z.json) used the real Linux CLI, proxy and
MCP server with a loopback model fixture. It made 42 calls per case.
Both builds opened the latch on frame 16. Only the faulty one kept the
bars visible. The checker rejected a deliberately wrong answer and kept
the two selected observations, images and replay. Both matching Linux
recordings passed headless and graphical Mac replay through frame 16.

QA review prompted a whole-frame comparison against P02, rejection of
extra manifest fields and fallback evidence for setup failures. A changed
pixel outside the door failed even with updated hashes. All five simulated
failure stages retained their status. Actionlint and the existing scripted
evidence regressions passed.

Security review flagged repository-wide access and the shared runner.
The workflow names `rgb-pocket-live`. The owner can restrict this environment
to main and move the key there before rollout. The trusted build stays on
the same disposable runner to keep cartridges out of inter-job artifacts.
No remote settings changed. The key, hosted retention, model access and
live replay remain unverified. See the [reproduction instructions](../../../compatibility/rgb-pocket/README.md#live-pressure-plate-diagnosis).
