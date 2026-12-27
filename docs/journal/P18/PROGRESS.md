# Native distribution

2026-12-25 06:55 UTC. Package the CLI, reviewed starter inputs, compatibility tools and notices. Exercise checksums, repeatable source archives, clean installation and collision handling in a disposable prefix. Keep all bundles local.

2026-12-25. Both the final source archive and arm64 macOS host archive installed locally. The host command built the same production ROM, previewed it and passed three independent comparisons. Source archives matched across two outputs. Tampering and duplicate installation were refused. See artifacts.json.

macOS initially kept the symlink in the executable path. Canonicalizing it before bundle lookup fixed the installed command. An offline metadata query for the entire external Rust-GB tools workspace lacked aligned. The pinned cargo-gb build succeeded and emitted the actual compiler artifact list.

No publication. Review number_prefix 0.4.0 MIT notice availability and the full distribution inventory before release. The [Linux follow-up](../P19/PROGRESS.md#local-linux-verification) verified the x86_64 release and source archives in disposable prefixes.

[Run record](run.json) · [Draft and screenshots](../P15/BLOG.md) · [Provenance](../P15/PROVENANCE.md)
