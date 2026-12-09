# RGB Pocket — a Game Boy emulator for interactive play and automated testing with Codex

| Review | Details |
| --- | --- |
| Status | accepted |
| Author | Unknown |
| Created and updated | 2026-12-08 |
| Accepted by | Martin Englund |
| Accepted on | 2026-12-08 |

## Why we want this

An RGB developer should be able to play a game and ask Codex, “I stepped on the switch. Why does the door still look closed?” Answering that question takes both the picture the player saw and the values the game used to draw it. Even one frame of difference can make a working game look broken.

Today, RGB launches PyBoy. Codex can read a [live screen image](../../journal/P04/PROGRESS.md), and a special build of Pressure Plate pairs an image with a few hand-picked values. The [publisher](../../../examples/pressure-plate-rom/src/inspection.rs) and [field definitions](../../../examples/pressure-plate-rom/inspect-fields.json) are specific to that game. RGB lacks its own handheld-style player and a common way for Codex to discover and inspect game objects during play.

## What we want to build

Build our own emulator for the original Game Boy and Game Boy Color. The long-term goal is full compatibility with both systems, including games developed outside RGB. The first playable release can start with Lantern Room and Pressure Plate while compatibility expands.

The app window should look and feel like a handheld inspired by the [ModRetro Chromatic](https://modretro.com/collections/chromatic-consoles). The screen sits inside a bezel above a D-pad, A and B buttons, Start and Select. The controls respond visibly as the player uses them. A developer can play with the debugger out of sight and ask questions from a local Codex chat without leaving the game.

Developers can also run the same emulator headlessly on macOS and Linux, including in CI. A headless game still produces complete frames, so Codex can check what a player would see without opening a window.

The emulator provides a Model Context Protocol (MCP) server with the same two levels of inspection in both modes.

- **For any supported ROM**, Codex can inspect the running emulator, including the game screen, CPU registers, memory and input state. This works without changes to the game.
- **For games built with the RGB Rust inspection library**, the developer chooses which objects and fields to expose. Codex can discover them by name and read typed values such as the player’s position and a door’s open flag without knowing RAM addresses or writing a decoder for each game.

A capture identifies the running game and the completed display frame. Its pixels, emulator state at that frame boundary and published game values stay together as play continues. A game update and a display frame can have different numbers. If matching game data is missing or belongs to another build, Codex can still inspect the emulator and report why named objects are unavailable.

MCP access is read-only by default. When a developer enables control for a session, Codex can start a game, press and release buttons, pause, resume and advance one frame at a time. It can play through a scenario independently and report the input sequence, screenshots and state needed to reproduce a failure.

## Scope and constraints

This is a separate initiative from the [RGB runtime pilot](../../../INTENT.md). The pilot’s GBVM runs game scripts. RGB Pocket emulates the hardware that runs the cartridge. Results from the emulator do not establish behavior on a physical Chromatic.

The preferred direction is a native SwiftUI console on macOS and a portable Rust engine shared by interactive and headless sessions. The working name is RGB Pocket. Direct memory editing remains outside the proposed initial scope.

Game-side inspection must fit RGB’s fixed-memory, `no_std` target. Developers can build a regular cartridge without publishing inspection data. Follow the project’s [licensing and provenance rules](../../LICENSING.md) for emulator code, games and artwork.

## How we’ll know it works

1. A player can open [Lantern Room](../../../examples/demo-rom/README.md), move with the D-pad and press A to light the lantern. The on-screen controls reflect the player’s input, and the game remains visible inside the console.
2. With a regular ROM running, Codex can report the screen and emulator state through MCP and accurately say that no named game objects are available.
3. With inspection enabled in [Pressure Plate](../../../examples/pressure-plate-rom/starter-guide.md), Codex can discover the player and door, report the player at `(7, 9)` and read the open latch after the player steps on the switch.
4. In the [missed-redraw experiment](../../journal/P05/PROGRESS.md), Codex can distinguish the working game from the faulty one. Both report an open door. Only the faulty game still shows bars. The comparison holds on the first frame reporting the open latch, even if the player has since moved.
5. With control enabled, Codex can run Pressure Plate headlessly in Linux CI, press Right then Down through MCP and check the latch and door image without human input. Replaying the same ROM and timed inputs in the console reproduces the same game state and pixels at the same frame.
6. In a read-only session, Codex can inspect a running game. Attempts to send input or control execution leave play undisturbed.

Beyond the first playable release, developers can run games built outside RGB for both systems, including games that require Game Boy Color hardware. Compatibility results identify which games and hardware behaviors have been verified on each system and where they still differ.
