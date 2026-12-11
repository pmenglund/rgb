# Cartridge and verification

Own examples/lost-raven-rom, packaging and route tests. Compile the fixed program with the T01 compiler and cargo-gb. Store each view’s tile map and attributes in aligned blocks. Load them with the LCD off and use hardware scrolling and sprites during play. Preserve paths in both directions until Up at the goal. Use the D-pad to run, A twice to jump, hold to glide, B to cast without affecting motion, and Start to pause.

Start with three lives of three hearts. A hit grants brief protection and a fall returns to a safe ledge. A death restores hearts at the activated midpoint or entrance with pickups intact. One continue resets only the current realm and restores three lives. Collect two optional runes per realm. Test all transitions with host Rust and emulator input. Capture ROM, state, screenshots and PCM under target/lost-raven. Run independent review and record acceptance in LR01.

## Outcome

The fixed program occupies 9,199 bytes. Each of 48 traversable views has six ledges, with 12 more views for the opening, pause, outcomes and credits. The [play guide](../../../../examples/lost-raven-rom/README.md) covers controls and reproduction. All four routes passed in both cores, including 200 ticks of sound-register checks immediately after continuing. See the [LR01 evidence](../../../journal/LR01/PROGRESS.md). The first-time player and physical acceptance checks remain open.
