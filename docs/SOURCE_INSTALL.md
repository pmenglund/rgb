# RGB source release

Use Apple Silicon macOS with Xcode and the matching Rust version in
`pocket/rust-toolchain.toml`, or x86-64 Linux with Rust and Cargo 1.89+.
Install Git, a native linker, Python 3, jq, curl and shasum. Install Python
3.13 for PyBoy on Linux and for independent testing on either host.

Before extracting, compare the archive with the release checksum from the
trusted GitHub release. Extract in an empty directory. Inside `rgb/` run

```sh
python3 -IB install.py
~/.local/bin/rgb setup --pyboy
~/.local/bin/rgb doctor --pyboy
~/.local/bin/rgb new --template dungeon ember-vault
cd ember-vault
~/.local/bin/rgb test
./play
```

Use `~/.local/bin/rgb edit` to edit rooms. Run `~/.local/bin/rgb dev` in a
second terminal for live preview. Check the game README for controls.

For the world editor and dialogue tools, create a second project with
`~/.local/bin/rgb new --template relay beacon`. Inside it, try `rgb edit`,
`rgb record crossing`, `rgb test`, `rgb debug` and `rgb stats`. Prefix each
command with `~/.local/bin/` if necessary. Recording and debugging use RGB Pocket's
Rust core in a local browser. Test the recording independently with PyBoy.

The installer verifies the source manifest and builds the generator locally.
It refuses to overwrite an installation. Setup downloads the pinned compiler
and dependencies and builds cargo-gb locally. This archive includes original
art, source and notices. See THIRD_PARTY_NOTICES.md and LICENSES for external
components. Keep generated ROMs and native bundles local while the startup
logo question remains open.
