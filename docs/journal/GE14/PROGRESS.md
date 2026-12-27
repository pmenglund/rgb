# RGB Studio follow-through

Started 2026-12-27 06:44:39 UTC on the isolated Studio checkout at `96572c95760d8742615c5cddc2319f9b4e1f8317`. Task GE14 on `task/GE14-codex-login` follows [GE13](../GE13/PROGRESS.md). The owner requested use of the existing Codex sign-in and completion of remaining Studio work. The accepted [plan](../../initiatives/rgb-studio/PLAN.md), intent and specification remain unchanged.

## First gate · R2 and R7

Both native clients must use an existing ChatGPT Codex login, refuse other providers and key billing, retain drafts across cancellation and send only on explicit approval. No project access or tools. Check a real handshake separately from synthetic offline protocol tests, live answer quality and attended UI. Hypothesis: the installed Codex App Server's isolated dynamic tools option with an empty tool list can maintain the review boundary. Dependencies include the authenticated CLI, the paired development installation, pinned synthetic games and Xcode on Apple silicon.

- Environment: macOS 27.3.1, Xcode 27.3 (27C47), Swift 6.4.4, Codex CLI 0.179.0. User and project worktrees checked. Main was left untouched. The SDLC execution skill was unavailable. Following the documented fallback.
- Read OpenAI's [authentication](https://developers.openai.com/codex/auth/) and [App Server](https://developers.openai.com/codex/app-server/) guides. Checked the installed CLI schema with `codex app-server generate-json-schema --experimental`, especially `ThreadStartParams.isolatedDynamicTools` and `ThreadStartResponse`. No upstream implementation copied.
- Codex reported a ChatGPT login. The initial process sandbox blocked startup. The local Mac probe confirmed an ephemeral read-only OpenAI thread with isolated tools, zero instruction sources and zero runtime roots. No model request in this probe.

Next: implement and independently review the shared adapter, run both clients and revisit the outstanding GE13 cases. Keep raw prompts, answers, pictures and account information private.

## Verified login delivery

- Removed the key field and direct Responses API client. Studio and Pocket now use the same local Codex adapter. The panel checks the workspace without sending a prompt. Each Send rechecks its opaque account binding around isolated thread setup. Only locally resolved, cited excerpts can open source. Cancellation and reconnect preserve the instruction.
- Reproduced with `python3 -B tools/studio/live.py "$HOME/Applications/RGB Studio Development" --check-login`. Real sign-in and isolated thread passed. Confirmed nine Swift package tests, nine Studio tests and eleven Pocket tests on the Mac. Initial fake-server checks failed because the temporary folder had two spellings. Checking the underlying directory identity fixed the test. No captured user input or model answer was logged.
- Security and architecture reviewers flagged account switches, child cleanup, optional routing updates and messages without phase labels. The adapter now verifies the separate process group at startup, checks opaque owner and workspace identity, and handles early, embedded and unclassified replies. The fake responder forks a helper. Both PIDs disappeared after successful completion, cancellation, timeout and malformed input. Both reviewers rechecked and closed their findings.
- The CLI and backend pin are intentional. An unrecognized version, account, destination or missing isolation guarantee disables Send. Account and model selection remain with Codex. There is no automatic login, logout, paid API fallback or model submission.
- Live scoring requires authorization for synthetic model usage. The independent Pocket paid job remains paused. Continue with the comparison and editor gaps from GE13 and repackage the Mac pair on the resulting branch. No merge, release, remote CI, hardware action or publication.
