# When a frame isn't a picture

At the dock in *Beacon Shift*, the engineer starts in column two. I held Right and asked the debugger to stop at column three. RGB Pocket stopped four pictures into the run. The game had published its new position, the registers were visible, and I could look at the bytes behind it.

![Pocket stopped on column three with the register values and memory visible](debug.png)

The two emulators initially agreed on every observation in a short route. Then I pressed A on the lift. The cartridge turned off the display to replace its map. Pocket counted completed pictures. The PyBoy test clock kept advancing while the room was dark. After the transition I could ask for the same number of frames and get different game update counters.

That changed how I built the recorder. The debugger steps the Pocket core. The Rust recorder starts at the first published state and advances to the next picture or a limit of 70,224 CPU cycles, whichever comes first. A dark interval can use a tick without producing a picture. A checkpoint records the state and every pixel. The first browser recording saved two checkpoints, then replayed both through the ordinary test command.

## A map that changes the rules

![The dock, its keeper, the status lights and the keeper's two dialogue branches](editor.png)

In Ember Vault the position of a door lived in Rust. In Beacon Shift the door names its destination and lists the lights it needs. A relay toggles a mask, and a character can grant a light. On the ninth deck the keeper checks the circuit before handing over the lens. The final lift checks for that extra light. The entire quest fits in one byte of flags.

![Editing a walk frame in the sprite bank](art.png)

A test route found a wall between the player and a spare cell. The game was still perfectly capable of drawing the puzzle. It just couldn't be solved along the intended path. After moving the wall, the 2,982-tick route reached the crown and restarted. The [route](../../../examples/pressure-plate-rom/templates/relay/tests/route.json) includes checks for each deck and the [victory picture](../../../examples/pressure-plate-rom/templates/relay/tests/golden/lit.png).

The same recording now works in both command-line tools. The native Rust command can play it back on its own. I used `rgb test --compare` to ask PyBoy for a second opinion. I also replayed the route on the production cartridge, which has no inspection fields, and compared its pixels with the inspected build and PyBoy. Both builds matched the dock and all thirteen captures along the route.

The [performance report](stats.json) samples 120 idle frames. The linked production image reaches byte offset 12,916 of the fixed 16,384-byte bank. The 12 bytes of static work RAM leave out the stack. Those numbers describe this build and the idle scene. They say nothing about physical playback, which remains untested.
