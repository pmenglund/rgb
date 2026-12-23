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

For an inspected collection, build with `cargo xtask multicart --inspect lost-raven pressure-plate lantern-room`. Save this example as `project.json` beside the generated image in `target/multicart/inspect` to start a disposable, paused runner.

```json
{
  "project": "arcade",
  "roms": [{
    "id": "arcade",
    "rom": "rgb-multicart.gbc",
    "descriptor": "rgb-multicart.inspect.json"
  }],
  "control": true
}
```

Call `start` with ROM ID `arcade`, then use `step_frame` until a complete publication is available. For a running Mac game use `--observe` and the private session path instead. Read `arcade.active_game` and the matching object on the same capture. A Plate observation at (7, 9) with `door_open=true` should show an unobstructed doorway at pixel (72, 64). Compare `screen` on that pin before releasing it. See the [object reference](../../examples/multicart-rom/README.md). The headless runner has no access to a player's battery file. MCP does not expose save import, export or raw battery reads. Attached observers and controllers receive no initial save fingerprint or derived starting state digest. When the cartridge maps its battery RAM, the attached capture also omits the full memory digest. Use [private replay export](../../apps/RGBPocket/README.md#arcade-saves-and-private-replays) in the Mac app if you need to bind a recording to the exact starting save.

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
