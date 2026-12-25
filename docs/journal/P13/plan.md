# P13 · Build Ember Vault with the Rust SDK

Start at 2026-12-25 04:41:14 UTC on d4ad4ad. The question is whether the existing frame adapter can support an adventure with pixel movement, independently animated hardware sprites and room changes on an allocation-free SM83 cartridge.

- Keep hardware addresses and sprite offsets in the SDK. Verify collisions, input edges, animation and frame writes with host tests.
- Generate a relocatable dungeon, visit the key room, return, unlock the vault and complete the adventure. Check inventory across a round trip, walls, locked exits and sprite movement. Preserve all three P12 starters.
- Compare actual emulator pixels with reviewed PNGs. Prove a deliberately wrong picture fails even with matching state. Keep failure images and raw measurements separate from accepted references.
- Use the pinned target toolchain, PyBoy, existing Pocket support and offline previews. Physical verification is deferred. Keep ROMs local.
