# Native development tools

2026-12-25 06:45:56 UTC. Started on d16fd6d in an isolated worktree. Goal for P15 through P20 is an independently selectable Rust CLI. Preserve inspection, game assets, Swift, Python oracles and cartridge safeguards. Check pinned inputs and offline builds, unchanged scenarios and pixels, editor conflicts, packaging into a temporary home, player behavior and synthetic USB faults. Physical tests stay pending. The working hypothesis is that the existing Rust generator, ROM tools and emulator suffice. The first offline build lacked xattr, so the archive reader now skips that optional dependency. Extraction assigns explicit modes.

2026-12-25. Offline setup and JSON doctor passed with a private copy of the existing SM83 compiler, the host bundle packager, existing Pocket and pinned PyBoy 2.9.0. Length, digest, archive path, mode and receipt checks ran on synthetic data. The copied legacy installation was flagged as lacking a full native receipt.

The first offline build lacked xattr. Disabled optional archive metadata support because extraction assigns explicit permissions. A first Rust build also exposed the SHA library API mismatch, corrected with streamed hashing.

The [Linux follow-up](../P19/PROGRESS.md#local-linux-verification) verified a cold HTTPS download and offline reuse. Source bootstrap and Xcode rebuild remain untested. Legacy receipts do not cover target libraries. Use a separate trusted digest for migration.

[Run record](run.json) · [Draft and screenshots](../P15/BLOG.md) · [Provenance](../P15/PROVENANCE.md)
