# Install RGB from source

Use Apple Silicon macOS with Xcode and the Rust version in
`pocket/rust-toolchain.toml`, or x86-64 Linux with Rust and Cargo 1.89+
and a native linker. Install Git. Linux playback and the optional independent
checks on macOS need Python 3.13 with venv support.

Check the SHA-256 against a trusted release checksum **before extracting**
into an empty directory. From inside the extracted `rgb/` directory, run

```sh
tools/rgb install
~/.local/bin/rgb setup
~/.local/bin/rgb doctor
```

The launcher builds the Rust CLI with locked dependencies. The installer
checks the bundle manifest and copies the tools into a private directory.
You can move or remove the extracted source after installation. The first
setup needs network access to download the pinned compiler, build cargo-gb
and cache the game dependencies. On macOS it also finds or builds RGB Pocket.
On Linux it installs PyBoy in a private environment.

## Upgrade an existing installation

Run `tools/rgb install --upgrade` from the new source in place of the install
command above. Then run setup and doctor again. The installer checks that the
existing command is a managed RGB symlink, stages the new version, switches the
link and prints the previous executable's path. Keep that path to run the old
version if needed. Games, saves and existing launchers stay in place.
For a custom installation use the same `--prefix DIR` on both installs.
If the command is a manual checkout link or an unrelated file, use a different
prefix. RGB leaves shell profiles alone.

Run `~/.local/bin/rgb doctor` to see the running native executable and whether
PATH selects it directly. A different path may be a wrapper or another install.
For a custom prefix, use that prefix’s `bin/rgb doctor`. For example, use
`export RGB_CLI="$HOME/.local/bin/rgb"` and `"$RGB_CLI" test --rules` to select
the exact command even when a login shell resets PATH. This variable also
selects the CLI for generated game launchers.

## Make a game

From a writable directory outside the extracted source, run

```sh
~/.local/bin/rgb new --template relay beacon
cd beacon
~/.local/bin/rgb test
./play
```

Use `~/.local/bin/rgb edit` to change the world and `~/.local/bin/rgb dev`
in another terminal to see changes. With `~/.local/bin/rgb record crossing`,
play a short route, add a checkpoint and save. Replay it in Rust with
`./play --test tests/crossing.json`. For an independent check, run
`~/.local/bin/rgb setup --pyboy` and `./play --test --compare tests/crossing.json`.
After setup, `~/.local/bin/rgb setup --offline` checks reuse of the local tools.
Only build games you trust. Cargo may execute project code.

New launchers use `~/.local/bin/rgb` or a command on PATH. Set `RGB_CLI` to
the full path of a custom command to select it explicitly. Inside an older game
use the new `rgb play` or `rgb test` to keep its original launcher intact.

See `THIRD_PARTY_NOTICES.md` and `LICENSES/` for component notices. Keep
generated cartridges and native bundles local while startup logo
redistribution remains unresolved.
