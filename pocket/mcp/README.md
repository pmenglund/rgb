# Inspect a Pocket session

Build from the checkout with `cargo build --manifest-path pocket/Cargo.toml --locked --release --bin rgb-pocket-mcp`.
Run the binary as a stdio MCP server. Standard output carries only JSON-RPC messages.
Configure one of these argument pairs in the trusted launcher.

- `--headless /absolute/path/to/project.json` opens a new runner. Files in the
  project are relative to that file or absolute. Only IDs are exposed as choices.
- `--observe /absolute/path/to/session` attaches to a console as a reader.
- `--control /absolute/path/to/session` consumes one invitation from the player.
  A new connection needs a fresh invitation. Reclaiming control pauses the game
  and clears held buttons. Observer disconnects leave the game alone.

A minimal read-only project opens the game paused.

```json
{
  "project": "plate",
  "roms": [{"id": "plate", "rom": "pressure-plate.gb"}],
  "start": "plate"
}
```

The `history_seconds` setting defaults to 10 and accepts 0 through 20. Zero
keeps the latest frame. The session caps the ring at 1,200 snapshots.
Add a `descriptor` path to the ROM entry for named objects. Set `control` to
`true` to permit input. With control, omit `start` to choose a cartridge from
the allowlist with the start tool. Use `sessions` to get the session and run
IDs. Use run `idle` only for start. Each control request needs a unique
`request_id` within its run. Retry a lost step response with the original ID
and budget. Release each pin after reading it. Use `history` to find frame
numbers and `capture` to pin one, including after a new observer connects.

Tool errors include `operation` and `reason`. For an authorized request
against an active session, `status` describes the current run. A failed
step that executed cycles includes its stopping state and `elapsed_cycles`.
A forbidden command or a request with a missing or incorrect session ID
does not return run state.

Keep configuration and the session directory under the owner's control.
Processes with the same OS account and access to these files are trusted.
Never paste invitation contents into a chat. The local socket has no network
listener. Requests including their newline are limited to 16 KiB. An oversized
or unterminated line closes the transport. Run `cargo xtask verify-pocket-mcp`
with prepared fixtures to exercise both transports without credentials.
