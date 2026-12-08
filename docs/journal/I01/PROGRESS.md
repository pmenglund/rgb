# I01 · Local integration and publication

The evidence package brings together what the game does, which instructions were compared, and where the Rust build missed the CPU budget. The ROM, stills, measurements and task-level effort are intended for the owner's blog or video. [Plan](plan.md)

The local integration run rebuilt the game, exercised the host and emulator checks, and reproduced B02’s performance failure. Nine bytecodes have host comparisons and eight have SM83 emulator evidence. All 134 defined opcodes have individual dashboard rows. Nine broader runtime behaviors are tracked separately.

The package contains 66 gameplay frames captured from the production cartridge. Independently decoding the animated PNG reproduced every original pixel digest. A file manifest and license texts accompany the evidence. [Results and controls](RESULTS.md) · [Compatibility matrix](DASHBOARD.md) · [Effort by step](EFFORT.md) · [Run record](integration-run.json)

Architecture review identified Nintendo logo bytes in the pinned startup’s cartridge header. The evidence ZIP excludes cartridge binaries. The verified ROM is delivered separately for local play while the rights to redistribute its header remain unresolved.

QA requested a durable media and delivery record. The run manifest now records the independent FFmpeg decode, and the build emits an external receipt with the ZIP checksum and file count. Keeping the receipt outside the archive avoids making its checksum depend on itself.

A clean clone of `66f4cd7` reproduced the integrated candidate and its package. The external `delivery-receipt.json` identifies the archive after effort reconciliation. [Measured tokens](token-usage.json)
