# Game tests in Rust

2026-12-25 06:51 UTC. P15 built Ember Vault. Reuse that project and its inspection ABI. Compare all asserted states and exact RGB pixels against the unmodified scenarios and independent PyBoy runner. Keep failing images and count changed pixels.

2026-12-25. All six scenarios in four templates passed --compare. The standalone --pyboy patrol also passed. The deliberate mismatch detected 3,556 pixels at frame 37 and left both PNGs. See replay.json and evidence/.

The negative fixture intentionally asked for win at the initial hall. Golden expectations in all projects were left untouched.

Only the existing templates were compared. The optional Python runner retains its own tool dependencies.

[Run record](run.json) · [Draft and screenshots](../P15/BLOG.md) · [Provenance](../P15/PROVENANCE.md)
