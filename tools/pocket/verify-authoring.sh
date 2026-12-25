#!/bin/sh
# Run only in the disposable offline Linux host after installing the pinned wheels.
set -eu
work=$(mktemp -d)
export HOME="$work/home" CARGO_HOME=/tools/cargo CARGO_TARGET_DIR="$work/build" CARGO_NET_OFFLINE=true
mkdir -m 700 "$HOME"
# The slim host can lack the Perl shasum frontend. Use the same SHA-256
# verification via coreutils, rejecting every other invocation.
if ! command -v shasum >/dev/null; then
    cat > "$work/shasum" <<'SH'
#!/bin/sh
set -eu
test "$*" = "-a 256 -c -"
exec sha256sum -c -
SH
    chmod 700 "$work/shasum"
    export PATH="$work:$PATH"
fi
# Prove that the public source bundle installs on a clean host without a
# bundled packager. Keep the native package check independent.
(
    export HOME="$work/source-home"
    mkdir -m 700 "$HOME"
    python3 -B tools/package-rgb.py --source "$work/source"
    python3 -B tools/package-rgb.py --source "$work/repeat"
    cmp "$work/source/rgb-source.tar.gz" "$work/repeat/rgb-source.tar.gz"
    tar -xzf "$work/source/rgb-source.tar.gz" -C "$work/source"
    python3 -IB "$work/source/rgb/install.py"
    base="$HOME/.local/share/rgb/sm83"
    mkdir -m 700 "$base"
    cp -R /tools/rust-z80 "$base/"
    "$HOME/.local/bin/rgb" setup --offline
    "$HOME/.local/bin/rgb" doctor --pyboy
    "$HOME/.local/bin/rgb" new --template dungeon "$work/source-game"
    cd "$work/source-game"
    unset CARGO_TARGET_DIR
    "$HOME/.local/bin/rgb" test
)
python3 -B tools/package-rgb.py "$work/dist"
tar -xzf "$work/dist/rgb-x86_64-unknown-linux-gnu.tar.gz" -C "$work"
python3 -IB "$work/rgb/install.py"
# Simulate the cached compiler without fetching or mutating the reviewed files.
base="$HOME/.local/share/rgb/sm83"
mkdir -m 700 "$base"
cp -R /tools/rust-z80 "$base/"
rgb="$HOME/.local/bin/rgb"
"$rgb" setup --offline
"$rgb" doctor --pyboy
# Use the locked Pocket workspace already cached by the offline host preparation.
cargo build --locked --offline --release --manifest-path pocket/Cargo.toml --bin rgb-pocket
"$RGB_EMULATOR_PYTHON" -B tools/test-authoring.py "$rgb" "$CARGO_TARGET_DIR/release/rgb-pocket"
