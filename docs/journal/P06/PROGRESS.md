# P06 · Ask the game whether you have the key

P05 showed that game rules and pixels can be inspected together. P06 asks whether a starter author can expose a new rule with a Rust declaration. The acceptance game picks up a key one tile to the right of the player and keeps it when the player leaves. [Plan](plan.md)

A new starter's [Rust field list](../../../examples/pressure-plate-rom/src/inspect_fields.rs) now controls both the snapshot bytes and the field names in the cartridge. The build reads this declaration from fixed ROM and packages the existing v1 descriptor with the cartridge digest. The game samples the room before movement and publishes those values after display, so the reader sees the state for the completed frame. The ordinary starter reproduced the P02 cartridge and all 20 replay checkpoints.

A relocated starter added possession to its Rust game rules and one `has_key: bool = room.has_key,` entry to the field list. The test played this game through its own `./play --inspect` and queried its own `./tools/rgb-emulator --inspect`. All three images contain the reported state.

| Capture | Player tile | Has key | Door |
| --- | --- | --- | --- |
| [Start](before.png) | (6, 8) | No | Closed |
| [Pickup](pickup.png) | (7, 8) | Yes | Closed |
| [Back at start](return.png) | (6, 8) | Yes | Closed |

The start and return images have identical game pixels. Codex could distinguish them by the inventory field. A separate tick-by-tick replay put the first true value on emulator frame 123, the first completed picture of the player on the pickup tile. The original P05 control and skipped-redraw comparison also passed. [Captured values and cartridge digest](observation.json)

Reproduce the proof with `cargo xtask verify-game-state` or the full authoring regression with `cargo xtask verify-starter`, after applying the [T01 toolchain exports](../T01/BUILD.md). Local tests used the pinned SM83 rustc 1.101.0-nightly and PyBoy 2.9.0. Only the local emulator was used for these playthroughs.

Architecture review found the v1 descriptor and completed-frame contract compatible. QA requested coverage for a changing 16-bit field and durable proof that each archived image matches its observation. The relocated starter now also reads the values 4660 and 43981 from an author-declared `u16`, and an unsupported type fails the build with the field-type diagnostic. The evidence checker verifies each PNG digest and its embedded state. The final starter suite passed on Apple Silicon. The workspace verification passed on Apple Silicon and offline Linux x86-64. Hosted CI and physical Chromatic testing are pending.

Verification closed at 2026-12-09T22:47:28.808Z, 3,228 seconds after the task opened. Active time was unavailable. P06 used 7,537,068 measured tokens through this cutoff. [Usage record](token-usage.json)

## Manual key pickup playtest · December 9, 2026

The player used the visible PyBoy window. Codex read the starting inventory, then used the live inspection command again when the player asked “Do I have the key now?”

| Capture | Emulator frame | Player tile | Has key | Door |
| --- | ---: | --- | --- | --- |
| [Start](manual-playtest/start.png) | 321 | (6, 8) | No | Closed |
| [After pickup, back at start](manual-playtest/return.png) | 2623 | (6, 8) | Yes | Closed |

The two captures show identical game pixels. At the second check, the published inventory confirmed the player still had the key. Both captures identify the same cartridge as the automated playtest above. The manual checks sampled the start and return. The automated replay captured the pickup transition. [Frame records and hashes](manual-playtest/observation.json)

The launch and inventory question added 1,029,885 measured tokens, bringing the P06 subtotal to 8,566,953 (partial). [Manual usage record](manual-playtest/token-usage.json)
