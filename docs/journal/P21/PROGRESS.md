# P21 · RGB game studio

2026-12-25 06:45:18 UTC. Start from d16fd6d in an isolated checkout. Exercise release verification, world and pixel editing, reusable objects, dialogue, recorded tests, debugging and performance reports with a second substantial game. The hypothesis is that a single editable world compiled into fixed ROM data can change the game without editing Rust. Keep existing projects working and test on the pinned compiler, Rust emulator and independent PyBoy. Physical checks stay pending. The separate P15–P20 migration owns tool replacement.

06:46 UTC. The [source verification run](https://github.com/pmenglund/rgb/actions/runs/51742025745) completed on d16fd6d with publishing disabled. The downloaded archive matched its checksum. Fresh Mac and offline Linux installations used cached compiler inputs, built Ember Vault and replayed the original suite. This archive predates the Studio changes.

06:51 UTC. The first Beacon Shift cartridge booted. The editor and ROM build use the same Rust validation of object positions, doors, animation, sprites and dialogue. The world is a single file so a reader sees all changes together. The format is opt-in through the relay template. Existing project formats are unchanged.

06:53 UTC. A timing probe found that display-off transitions separate the Pocket picture counter from the PyBoy test clock. The recorder uses the existing test clock. The read-only debugger and production performance measurements use RGB Pocket's Rust core.

06:58 UTC. The local browser placed and deleted an extra deck, edited art, paused on the column breakpoint and saved two screenshot checkpoints. The Homebrew Node executable failed to load its llhttp library. The existing Node 22 installation worked.

07:00 UTC. The scripted route initially reused a screenshot name, then found a blocked path to the pickup and an unadvanced dialogue page. Separating the filenames, clearing the corridor and explicitly checking the second page fixed the route. Reference images were reviewed on the dock and at the lit beacon. The complete route passed with 214 steps and 2,982 ticks.

07:06 UTC. The original five-template test completed on Mac. The Linux run used the same pinned compiler revision and cached dependencies in an offline container. No cartridge was connected. The source release workflow was verified separately on the earlier main commit.

07:09 UTC. QA asked for the whole journey on both versions of the cartridge, real saves in the browser tests and more independent image checkpoints. Added the Sounding deck and the keeper's two-line exchange as reviewed references. The Rust recorder now limits each advance to 70,224 cycles. A display-off tick can finish before a new picture is ready. No emulator behavior or oracle expectations were relaxed.

07:13 UTC. The Pocket core reached all ten decks and the ending and restarted in 2,982 ticks. Both production and inspected cartridges matched PyBoy at the dock and at all captured route frames. The headless browser tests now exercise a world save, reopening the document, a breakpoint and a recorded checkpoint. The local security review found no blocking issue. A failed recording can leave orphaned new screenshots if the disk fills before the JSON is published.

07:16 UTC. The native thread finished its own commits. In a scratch directory, the new CLI ran both Beacon Shift scenarios against PyBoy. Its distribution list predated Studio and omitted the new compiler source. The original migration also passed 37 tests and a temporary install on offline Linux using the cached crate registry. An attempt to vendor every platform offline had required a missing Windows-only dependency.

07:18 UTC. Advanced this task branch to the completed native branch at 3eab65b before committing Studio. The two commands now share one Rust world compiler, one Pocket session implementation and one budget sampler. The Rust command adds its own recorder, save and HTTP adapters, with no Python process needed for ordinary replay or authoring. The original command remains available in the release workflow. No changes went to main or to the other thread's checkout.

07:22 UTC. The first native loopback run hit a macOS connection reset on an invalid request. The server now finishes its error response before closing a socket with unread bytes. Both editor formats passed the repeated native checks, including stale revisions and a linked Studio file. The installed native command also passed the real Chromium exercise. It saved the edited world, stopped on column three and replayed a two-checkpoint recording with PyBoy.

07:25 UTC. The native and original source packages both passed the full Beacon Shift exercise offline on x86-64 Linux. Security review identified a failure that could strand a recording when a later file could not be written. Both recorders now retain the identity of each file they created, roll back those files on failure, and sync the affected directories. A forced late collision preserves the existing file and allows a retry. A process crash or power loss in the middle of a multi-file save remains distinct from a reported write error.

07:26 UTC. QA requested a native regression check for all three new commands. The new offline test runs the real binary against a synthetic cartridge and a tiny ELF fixture. It checks a variable breakpoint, memory, a saved two-step route and both golden images, refusal to overwrite an occupied name, and JSON memory and timing reports. The reviewer confirmed all four coverage gaps are closed.

07:28 UTC. Repeating the Mac suite exposed an intermittent lock error on a second room save. A duplicated file descriptor demonstrated why closing just one descriptor can leave the file locked. The native editors and recorder now explicitly unlock their directories at the end of a save. The new test holds a duplicate descriptor open while the next save takes the lock.

07:30 UTC. The Linux rerun exposed an intermittent failure in the native partial serial read test. Its simulated peer could close as soon as it wrote the second fragment. Hold the peer until both fragments have been read, then close it explicitly before the disconnect assertion. This change only affects the test fixture. No USB access or hardware behavior changed.

07:31 UTC. All 41 native checks passed on both macOS and Linux, including the new directory lock test. The simulated partial serial read also passed ten more consecutive Linux runs. Both archived manifests match the local sources, with 173 inputs in the standard archive and 194 in the native one.

07:31 UTC. Local implementation bf346b5 passed the Mac and offline Linux checks. Both source formats were reproducible. The standard and native commands share the same game and reference images. The separate workflow check ran on the earlier main revision. Hosted branch CI, release authorization and physical verification remain pending.

[Run record](run.json) · [Token accounting](token-usage.json) · [Blog notes](BLOG.md) · [Release draft](RELEASE.md)

2026-12-25 18:35 UTC. Reviewed [PR #16](https://github.com/pmenglund/rgb/pull/16) at 2edcd5f. A review comment identified different startup modes for hybrid cartridges. The [Pocket contract](../../../compatibility/rgb-pocket/README.md#game-boy-color) and `pocket/session/src/worker.rs` both specify DMG for dual-mode. With a fresh Beacon Shift hybrid project, the native smoke test differed at 5,643 pixels on the dock. Default PyBoy differed at all 23,040 pixels. Explicit DMG mode passed the same reference.

18:38 UTC. Shared the Studio machine loader with the native player and runner. New starters select the same mode for PyBoy playback and tests. The native suite passed 42 checks. The 214-step hybrid route, 23-step smoke test and two newly recorded checkpoints all passed `rgb test --compare`. The installed source CLI also passed the hybrid replay exercise. No golden image changed. Existing starters retain their local scripts.
