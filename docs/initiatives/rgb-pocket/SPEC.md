# RGB Pocket specification

| Review | Details |
| --- | --- |
| Status | accepted |
| Author | Codex |
| Created and updated | 2026-12-08 |
| Accepted by | Martin Englund |
| Accepted on | 2026-12-08 |
| Source | [RGB Pocket intent](INTENT.md), accepted by Martin Englund on 2026-12-08 |

## Scope

RGB Pocket runs Game Boy cartridges in a handheld-style Mac app and in a windowless process on macOS and Linux. Codex can examine the same running game the player sees. With explicit permission, it can also drive a session and produce a reproducible failure report. The question that ties these capabilities together is “Why does the door still look closed when the game says it is open?”

The first playable scope covers the Rust builds of Lantern Room and Pressure Plate, including the latter’s inspection and missed-redraw variants. Full compatibility with the original Game Boy (DMG) and Game Boy Color (CGB), including third-party cartridges, remains the long-term goal. The two examples establish only the behaviors they exercise. Audio output, persistent saves, other cartridge controllers and CGB execution are outside the first demonstration. Direct memory editing is excluded.

## What exists today

- The [workspace](../../../Cargo.toml) contains a script VM, a hardware abstraction, a [host test adapter](../../../crates/rgb-host/src/lib.rs) and a [target adapter](../../../crates/rgb-target/src/lib.rs). The host supplies scripted input and records writes. It does not execute SM83 cartridge instructions.
- The [starter](../../../examples/pressure-plate-rom/starter-guide.md) launches [PyBoy 2.9.0](../../../tools/emulator-requirements.txt). Its [screen adapter](../../../tools/rgb_screen.py) samples at most ten times per second and atomically publishes a PNG. Explicit captures retain the image and its embedded state. Sampling can miss the first frame of a transition.
- Pressure Plate [publishes](../../../examples/pressure-plate-rom/src/inspection.rs) a counter, two coordinates and a latch in 11 bytes of work RAM. Its [packager and reader](../../../tools/game_inspection.py) resolve a linked symbol, bind the layout to a ROM digest and decode the selected slot. The [game loop](../../../examples/pressure-plate-rom/src/lib.rs) publishes the previous position and latch because the latest video writes affect the next picture. This is a game-specific precedent for the proposed library.

## Requirements and acceptance

The intent column refers to the numbered success criteria in the [accepted intent](INTENT.md). The following checks describe required outcomes. The design below selects how to achieve them.

| ID | Intent | Observable acceptance |
| --- | --- | --- |
| R1 · Play | 1 | Open a local ROM on macOS. The window itself presents the handheld, with a recessed screen, bezel, D-pad, A, B, Start and Select visible together. Pointer and keyboard presses visibly depress and release the corresponding controls. Move beside the lantern and press A to see it light. No debugger or Codex connection is required. |
| R2 · Inspect a cartridge | 2, 6 | In either mode, a local MCP client can identify the running ROM, see its screen, inspect registers, input and a requested memory range, and receive a specific reason when named game data is unavailable. A regular ROM requires no instrumentation. Inspection leaves execution and input unchanged. |
| R3 · Inspect objects | 3 | In an inspection build, Codex discovers objects and field types by name. After Right, release, then Down, it reads player coordinates (7, 9) and an open door. A game author can expose another named field without adding game-specific logic to the emulator or MCP server. A regular build omits the publisher and its storage. |
| R4 · Explain a disagreement | 4 | Compare the first frame reporting an open latch in both Pressure Plate variants. Only the faulty variant still shows bars. Reading that capture after the player moves returns the original pixels, machine state and object values. |
| R5 · Automate and replay | 5 | With control enabled, Codex starts the game headlessly in Linux CI, drives the switch interaction through MCP, pauses, advances one frame and resumes. Replaying the recorded inputs with the same starting conditions in the Mac console and headless macOS yields the same frame numbers, pixels and game values. |
| R6 · Protect the player | 6 | An observer cannot start, pause, resume, step or inject input, even by calling a tool directly. A rejected request has no effect on the next frame. A second controller or a stale request cannot take over a session. |
| R7 · Validate compatibility | Beyond first play and subsequent compatibility decision | Demonstrate games built outside RGB on DMG and CGB, including a CGB-only title exercising color hardware. For each tested behavior, show RGB Pocket’s result against the test expectation, the independent emulator result and separate device observations where available. Identify unverified behavior and explain differences. A successful launch alone establishes only boot behavior. |
| R8 · Inspect recent play | 4, 5 and subsequent history decision | After the player walks through the door, Codex can look back through recent frames, find the first open latch and inspect its picture, registers, inputs and published game objects without pausing or replaying the game. The same query works headlessly. |

## Proposed design

### One engine, two ways to play

A portable Rust library executes the cartridge. A session owns one machine and serializes all execution and input changes. The macOS app embeds the library through a small C interface with opaque session handles, explicit buffer ownership and errors. SwiftUI draws the enclosure and controls. AppKit handles the window and focus. The headless runner links the same library and needs no window server, graphics device or audio device. The engine has no dependency on Swift, MCP, PyBoy or a host display clock. This keeps the existing GBVM and target runtime independent of the emulator.

The console uses original RGB artwork inspired by the [Chromatic](https://modretro.com/collections/chromatic-consoles). Preserve the 160 × 144 screen aspect ratio, use nearest-neighbor scaling at integer device-pixel multiples and resize the enclosure around it. A player can move and close the window, operate every button by keyboard, and identify controls by accessible name. Keep debugger controls off the play surface. Display pressed state from the effective input, including automated input. Release local buttons on focus loss or pointer cancellation.

The engine produces complete frames even when the host skips presenting one. Interactive pacing follows emulated time. A headless run can proceed without waiting for the display. In both cases, emulated cycles determine CPU, timer, interrupt, joypad and pixel timing. A slow inspector never holds the machine lock while encoding images or writing a response.

### Cartridge and timing contract

- Hash the actual loaded bytes with SHA-256. Validate header length, declared capacity, mapper, requested hardware mode and supported RAM configuration before replacing a running game. [Pressure Plate](../../../tools/test-pressure-plate.py) uses a flat 32 KiB cartridge. The [Rust Lantern packager](../../../tools/package-demo.py) produces a 128 KiB, eight-bank MBC5 cartridge (type `0x19`) without external RAM. Implement bank selection and mapped reads. Never branch on a game title, known hash or expected screen to simulate gameplay.
- For this scope use a deterministic, versioned DMG startup profile at cartridge entry. Record the initial register, memory, mapper and timing assumptions with the profile. No proprietary boot image is required. A reset starts a new run. Reject unsupported profiles and invalid cartridges with a reason. Unsupported execution must surface a fault with the last frame and program counter rather than silently skipping an operation.
- Execute the SM83 and memory bus, including interrupt delivery, LCD enable/disable, scanline and VBlank behavior, tile data, scrolling, palettes and joypad selection used by the ROMs. Test the behaviors independently of the games. Report limitations for unverified instructions, graphics modes, peripherals and timing. CGB mode will need its own startup, bank, speed and color behavior before it can be selected. Never treat a CGB-only game as DMG.
- Use the end of the vertical blanking interval after a completed picture as the session boundary. Freeze the rendered pixels when the visible scanlines finish. Allow the game its VBlank work, then sample the CPU, mapped memory, input and publication before the next visible scanline begins. Video memory may already describe the next picture. Never reconstruct the previous screen from it. This distinction follows the [LCD rendering model](https://github.com/gbdev/pandocs/blob/master/src/Rendering.md) and the [Lantern replay](../../../tools/test-demo.py).
- Count completed pictures monotonically within a run, starting at one. Do not count disabled-LCD time as completed pictures. While the display is off, the machine can execute and turn it back on. Report the display condition separately from the last completed frame. A step waiting for a frame has a finite emulated-cycle budget and supports cancellation. On exhaustion, pause and return `no_completed_frame` with elapsed cycles and the last valid frame, if any. Do not invent a successful step or silently roll the machine back.

### Captures and named game objects

The session publishes an immutable observation at each boundary. A capture pins one observation so that later queries reference exactly the same data. A concurrent reader gets either the previous complete observation or the new one. The display and headless inspector share the same source pixels.

| Part | Contract |
| --- | --- |
| Identity | Session ID, run ID, ROM SHA-256, engine revision, hardware and startup profile, completed frame number, emulated cycle count and opaque capture ID. Run identity changes on restart or cartridge replacement, even for identical bytes. |
| Screen | Raw, row-major RGB pixels before scaling or decoration, their SHA-256 and a lossless PNG for the client. The initial DMG palette uses channel values 255, 170, 85 and 0 to match the fixtures. |
| Machine | CPU register pairs AF, BC, DE and HL, PC, SP, interrupt state, selected banks, applied button mask and a side-effect-free view of the mapped address space at the boundary. Reads cannot execute device operations. Report unavailable regions explicitly. |
| Game | Availability, schema identity, typed objects and the game’s update counter when published. The update counter can wrap or differ from the frame index. It never identifies a capture. |

**Rolling history.** Keep completed observations in a bounded ring in host memory for the current run. The developer can configure the duration. The proposed default is 10 seconds of emulated time, so a pause preserves history and headless execution retains the same frames at any speed. A zero duration keeps only the latest observation available for new captures. Store every completed picture in the window, including unchanged pictures and frames with unavailable game data. Share immutable data where possible. History consumes no additional cartridge RAM.

History queries return a bounded page of frame numbers, cycle counts, applied inputs and game data availability, with optional named field values. Return the earliest and latest available frame numbers so clients can detect eviction. Pinning a requested frame is atomic with respect to eviction. If it has aged out, return `frame_evicted` with the current range. Never substitute another frame. Looking back is read-only and cannot restore or rewind the running machine.

Keep a bounded set of pinned captures per client. An existing pin survives eviction from the ring. If the set is full, refuse another pin until the client releases one. Releasing a capture or disconnecting invalidates that client’s handle. Ending a run clears its history and invalidates all its handles. Return `capture_expired` on later use and `not_ready` before the first completed frame. Persisted evidence contains its own image and values so that diagnosis does not depend on a live handle.

**Game author contract.** A reusable `no_std` Rust library lets a developer declare named objects and fields and publish a complete set of values for the picture that just finished. For example, Pressure Plate declares `player.x` and `player.y` as unsigned bytes and `door.open` as a Boolean. The game supplies the values that correspond to that picture, including on an update where nothing changed. The emulator cannot infer that relationship from an arbitrary Rust struct. A game that draws across multiple frames must withhold values for any picture it cannot describe accurately.

**Build and wire format.** Keep the existing two fixed slots and one-byte commit selector. Serialize fields explicitly in declaration order using the [existing layout types](../../../examples/pressure-plate-rom/inspect-fields.json) `u8`, `u16le` and `bool`. A single writer fills the inactive slot, then stores `0xa0` or `0xa1` last. An inspection build generates a versioned `.inspect.json` companion file from the same declarations, adding object names and field mappings to the existing flat description. The packager resolves the linked address and size and records the final ROM digest. Names and decoding stay on the host. A normal build excludes the publication code, slots and descriptor.

Keep version 1 flat layouts readable under a generic `game` object with their original field names. Use a new descriptor version for named groups and retain the byte layout. Keep the existing PyBoy version 1 artifacts separate from new builds. Never infer object names by splitting arbitrary field names. The new Pressure Plate build must exercise named groups.

**Validation.** Check the schema version, ROM digest, unique names, field encodings and non-overlapping offsets before decoding. Apply the [existing bounds](../../../tools/game_inspection.py) of 1–255 bytes per slot with selector and both slots entirely in fixed work RAM from `0xc000` through `0xcfff`. Reject overflow, invalid selectors and Boolean bytes other than zero or one. Track writes to the declared slots and selector on the emulated bus. Accept a single commit during that picture’s VBlank only after all declared bytes in the selected slot have been written since the preceding boundary. With no fresh commit, an ambiguous commit or a partial update, report unavailable state instead of reusing old values. A missing descriptor, digest mismatch, unsupported schema, invalid layout or absent publication yields a distinct reason. None prevents ordinary cartridge inspection.

### Local MCP interface and session ownership

Use a Rust MCP server launched by [Codex](https://developers.openai.com/codex/mcp/) over [stdio](https://modelcontextprotocol.io/specification/latest/basic/transports). In headless mode it can own the runner directly. For an already open console, it connects to the selected session through a user-private Unix domain socket. This keeps the game running when a chat closes and avoids a network listener. Keep protocol output separate from logs. Use [MCP tool results](https://modelcontextprotocol.io/specification/latest/server/tools) with structured values and an image block for a requested screenshot.

A developer selects the project, available ROMs and access mode through trusted local launch settings or the console. The server can target only those sessions and cartridges. Use per-session credentials with separate observer and controller rights, protect discovery files and sockets with owner-only permissions, and never include credentials in outputs or replay records. A tool argument cannot grant control or supply an arbitrary host path, program or command. Treat ROMs, descriptors and object labels as untrusted data. Bound request sizes, validate ranges before allocation and expose only emulated memory.

| Proposed tool | Inputs and result |
| --- | --- |
| `sessions` | List authorized session IDs, running or paused status, active run, cartridge identity, display status, available ROM IDs and granted capabilities. No implicit choice between sessions. |
| `history` | Given session, run, optional frame range and field names, list retained observations in frame order. Page by absolute frame number and report any lost part of the requested range. |
| `capture` | Given session and run, pin an exact retained frame or the latest completed observation if no frame was specified. Return identity, registers, input, game availability and typed values, with an optional PNG. Reading a capture never advances the game. |
| `screen`, `read_memory` | Given a capture ID, return its PNG or a contiguous mapped range. Require a 16-bit start and positive bounded length with no address wrap. Return bytes with address and mapping information. |
| `list_objects`, `get_object`, `release_capture` | Discover names and types, read one named object or release a client’s pin. Distinguish unknown object from unavailable game state. |
| `replay_log` | Return the current run’s input history and starting conditions in bounded pages. Each page identifies the run and the last included cycle. |
| `start` | With control, start a permitted ROM in an idle session and return a new run ID, paused before execution with all buttons released. Never replace a live run implicitly. |
| `set_buttons`, `pause`, `step_frame`, `resume` | With control, set the complete held-button set, pause at a boundary, advance exactly one completed picture while paused or resume normal execution. Return the effective boundary and resulting state. A successful step returns a pinned capture of that frame. |

Enforce permissions in the session owner at execution time. One controller can drive a session while multiple observers inspect it. The player explicitly hands over input in the console and can reclaim it. During automation, local gameplay input cannot silently mix with the replay. On revocation or controller loss, cancel pending controls, clear automated buttons and leave the controlled run paused for the owner. Losing a read-only client never pauses the machine. An owned headless process exits on transport closure.

Every control request identifies the session, expected run (or idle for start) and a unique request ID. Serialize requests, reject stale runs and invalid transitions, and deduplicate retries within a run so a lost reply cannot advance twice. Reserve capture capacity before stepping. Report a rejected operation without changing input or execution. An interrupted operation that already executed cycles must report its actual stopping point. Errors include the operation, reason and current run state when authorized.

### Input and replay

Bits zero through seven follow the [existing button order](../../../tools/test-demo.py) of Right, Left, Up, Down, A, B, Select and Start. A set bit means pressed. Queue a replacement mask for the next interval. Apply it after freezing the current observation and before the first cycle of the next picture, or before initial execution. While paused, a change takes effect on the next advance. Hold it until replaced. Acknowledgements name the effective interval. For deterministic automation, set the mask while paused, step, then release with an empty set and step again. Record the mask the machine actually received, including any held input during startup. The console uses the same path.

The run owner records a versioned replay with the ROM and optional descriptor digests, engine build, startup profile, system, initial state identity, and ordered input changes indexed by emulated boundary and cycle. If a game keeps the LCD off, process pending pause and input requests at a bounded cycle checkpoint without incrementing the frame counter. Record the effective cycle. Export the replay and selected captures to the developer’s chosen evidence destination. Replaying starts from the same initial state with outside input disabled. Reject a mismatched ROM, descriptor or startup profile before replay. If the replay diverges, identify the first differing checkpoint and retain expected and actual observations. Compare canonical pixels, machine fields and published values, excluding session IDs, wall time and PNG encoding.

## Validation and release evidence

**Existing references.** Keep the current PyBoy launcher, starter and independent oracle checks usable. RGB Pocket is a separate selectable runner. Use the original expectations unchanged. Align reference runs at the existing room-ready condition because startup profiles can differ. Report boot results separately. Do not shift individual frames to hide discrepancies.

- **R1 and R7.** Exercise the console by keyboard and pointer, including held input, release outside the window and focus loss. Compare Lantern Room against the [66-frame record](../../journal/P01/comparison.json) using its [test’s distinct map and pixel expectations](../../../tools/test-demo.py). Check the production Pressure Plate [20 checkpoints](../../journal/P02/replay.json), including blocked movement, plate activation and crossing. Use the fixtures’ grayscale hash convention for those checks. Test bank switching with distinct contents, invalid headers, LCD-off initialization and a game that never completes a frame.
- **R2–R4.** Use a regular ROM, the [inspection contract cases](../../../tools/test-inspection-contract.py) and a generated named-object build. Exercise counter rollover, an interrupted write, missing or swapped descriptors, malformed offsets and an unknown schema. Distinguish an unavailable object from a closed door. Verify simultaneous readers, pin exhaustion, continued play and invalidation after restart. Confirm a regular build has no publication symbol or writes.
- **R4 and R5.** Replay the [missed-redraw test](../../../tools/test-game-state.py) one picture at a time, including the transition. Compare the doorway at tile (9, 8) against the known closed and open tiles, and compare all pixels outside it. Both builds must report the player at (7, 9) and the latch open. The faulty build must be identified from the mismatch without seeing its label. Preserve the first differing capture and the input trace. Compare the same build across hosts, never conflate two different ROM hashes.
- **R5 and R6 on every pull request.** Run a scripted MCP client against the real stdio server offline in Linux CI. Exercise the switch interaction, unauthorized calls, wrong sessions, duplicate steps, disconnects, revocation, invalid ranges and simultaneous controllers. Compare a read-only run to an untouched replay. These checks require no model credentials.
- **R5 after every merge to `main`.** Run a separate trusted Linux CI job against the merged revision. Codex starts Pressure Plate, drives it through MCP and reports whether the door image matches the latch. Record the revision, client and server versions, tool outcomes and replay artifacts. Use the recorded inputs for the Mac replay check. A missing credential or unavailable runner leaves that revision’s live acceptance pending. An offline pass cannot establish live acceptance.

- **R8.** After crossing the doorway, find the latch transition in history and compare both adjacent frames with captures taken while stepping. Repeat in a running console and accelerated headless replay. Check a paused window, disabled history, eviction during pagination, pin survival and reset. Measure host memory as the ring fills and wraps. Verify that enabling history leaves the replay unchanged.

### R7 · Independent tests and hardware comparisons

Maintain a compatibility dashboard with separate DMG and CGB views. Each row identifies a test, the behavior it exercises, the applicable hardware model or revision and the expected outcome. Show separate results for RGB Pocket, an independent emulator, the Chromatic and original Nintendo hardware. Link each result to its evidence. Include failures and untested cases in the dashboard.

Use independent test ROMs alongside game replays. Candidates are [Mooneye acceptance tests](https://github.com/Gekkio/mooneye-test-suite) for hardware behavior and [dmg-acid2](https://github.com/mattcurrie/dmg-acid2) and [cgb-acid2](https://github.com/mattcurrie/cgb-acid2) for rendering. Pin and review the applicable tests, expected images and licenses before adoption. A matching reference image establishes the rendering cases it exercises. Timing claims require separate timing tests.

Automate comparisons wherever the targets support them. Run the same ROM bytes with equivalent initial conditions and timed inputs in RGB Pocket and an independent emulator, starting with the pinned PyBoy for supported cases. Record the ROM digest, test revision, system mode, emulator versions or device model and firmware, inputs and observed result. Use the test’s own pass signal or compare observable checkpoints at the same logical frame. Record any differences in startup or input delivery that limit comparison.

Follow the [hardware workflow](../../workstreams/HARDWARE.md) for trusted device runs. Only write to an owner-allowlisted cartridge. Record manual interventions and distinguish physical button input from injected input. Use observable test signals or identified frames from the device. Video timestamps alone cannot establish cycle timing. While a device is unavailable, mark its checks `pending` and continue emulator development. Only direct device evidence supports a verified result for that device.

When results disagree, preserve the first differing checkpoint, input trace and relevant images or test output. Report which target showed each behavior. Agreement between emulators cannot settle a hardware discrepancy. Keep the affected claim unresolved until the cause is established. If the Chromatic and original hardware differ, document the target behavior and rationale. Any intentional divergence requires an architecture decision record and explicit owner approval.

Record machine-readable results by system, ROM digest, behavior, platform and evidence link. Use the [compatibility reporting conventions](../../COMPATIBILITY.md) of `pending`, `pass`, `fail`, `blocked` and `not_applicable` with a reason. Keep emulator results separate from GBVM coverage and physical Chromatic or original-hardware observations. Follow [publication guidance](../../PUBLICATION.md) for private evidence and approved artifacts. A failing candidate leaves the existing workflow available.

## Constraints and review concerns

The [accepted intent](INTENT.md) requires fixed-memory, allocation-free game instrumentation and regular cartridges without inspection. The [project licensing policy](../../LICENSING.md) requires provenance and review before reuse. Keep the new engine independent of PyBoy’s implementation. Pin and review dependencies and test assets, preserve notices and exclude proprietary firmware, cartridges and artwork from distributions. The [existing notices](../../../THIRD_PARTY_NOTICES.md) flag unresolved startup-logo rights. Build test ROMs in authorized environments and exclude them from published evidence.

Both intent questions are resolved. The following concerns remain for review.

| Concern | Proposed disposition and impact | Owner |
| --- | --- | --- |
| Live CI credentials and evidence | Keep credentials out of the [pull request workflow](../../../.github/workflows/foundation.yml). Before enabling the post-merge job, select its credential source and decide which sanitized artifacts it may retain. | Repository owner |
| Timing of game publication | The [P05 result](../../journal/P05/PROGRESS.md) establishes agreement at PyBoy tick boundaries. The exact VBlank commit window for the new engine and generated publisher remains unverified. A missed commit blocks R4 and R5. Report it and resolve the timing before claiming parity. | Emulator and inspection implementers |
| Compatibility evidence | Select and license-check the exact suite revisions and third-party games before adoption. Verify device availability and capture capabilities before claiming hardware coverage. Neither blocks work on the two example games. | Repository owner |

The CI schedule, configurable frame history and hardware validation strategy are settled. Martin Englund accepted the specification on 2026-12-08.

## Provenance

Requested by the project owner using the `sdlc-spec` skill. The accepted local [intent](INTENT.md) has SHA-256 `bdad695b0102daf44cef45a27614191088133c9b3700ded326b27eef9a8e6838`. It was untracked at review. The repository baseline was `b62cd30408e35a3a8e18588dd052025c2b8ea77f`. [Agent instructions](../../../AGENTS.md), the [pilot architecture](../../../ARCHITECTURE.md), [pilot scope](../../../INTENT.md) and the linked project policies informed the design. The MCP references describe the proposed transport and tool contract. The linked project evidence predates RGB Pocket. No emulator implementation was built or run for this draft.
