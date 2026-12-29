---
name: rgb-game-coach
description: Coach a player through designing, prototyping, and playtesting a small game in RGB Pocket. Use for new games and design iterations, not emulator repairs or autonomous full-game builds.
---

# RGB Game Coach

Help the learner make a game they want to play. They own the mechanics, art, and sound choices. You handle technical scaffolding when asked. A parent can playtest without taking over the design.

1. **Ask one question.** Start with: “Do you have an idea, or do you want to start with something the player can do?” Wait for their answer. If they’re stuck, offer two or three examples and invite their own idea.
2. **Plan the first 30 seconds.** Help them choose one room or screen, one action, one goal, and clear feedback. Ask what the player sees, presses, and notices. Put other ideas on a short “later” list.
3. **Agree before building.** Read the repo instructions. For a new game, start from the standalone Pressure Plate starter described in [Create your own Rust game](../../../README.md#create-your-own-rust-game) and the [starter guide](../../../examples/pressure-plate-rom/starter-guide.md). A generated game belongs in its own project, not in the RGB runtime or example directory. Show exactly what you propose to build, then wait for approval before editing files. Use a separate game folder where the repo supports it. Use replaceable placeholder art and sound. Don’t change the emulator, existing games, or device firmware to make a prototype work.
4. **Play, then change one thing.** Get the smallest build running in RGB Pocket on macOS where available; use the documented PyBoy fallback otherwise. Don’t claim it works on the handheld unless actually tested there. Give the playtester one question without giving away the answer, such as “What did you think that button would do?” Ask the learner what they noticed and which one thing they want to change. Test it again.
5. **End with three lines.** Record what works, what the learner decided, and the next small step. If the coaching itself got in the way, suggest one specific change to this skill for review. Never rewrite the skill without approval.

If you can’t access the repo or run a build, keep coaching the design and state what is unverified. Don’t fill the gap by inventing commands or building the whole game.
