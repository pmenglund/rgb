#!/bin/sh
# Invoked from the repository root by cargo xtask verify.
set -eu

destination=''
mode=reference
color=0
replay=0
if [ "$#" -ne 0 ]; then
    if [ "$#" -ne 2 ] || [ -z "$2" ]; then
        echo "Usage: sh tools/verify-reference.sh [--fetch-only DIRECTORY | --build-oracle DIRECTORY | --build-color-oracle DIRECTORY | --build-benchmark DIRECTORY | --build-demo DIRECTORY | --build-game DIRECTORY]" >&2
        exit 2
    fi
    case "$1" in
        --fetch-only) mode=fetch ;;
        --build-oracle) mode=oracle ;;
        --build-color-oracle) mode=oracle; color=1 ;;
        --build-benchmark) mode=benchmark ;;
        --build-demo) mode=demo; replay=1 ;;
        --build-game) mode=demo ;;
        *) echo "Unknown reference build option: $1" >&2; exit 2 ;;
    esac
    destination=$2
fi

lock=reference/lock.json
# Cross-check the pins against the independently recorded release selection.
jq -es '.[0] as $lock | .[1] as $selection |
    ($lock.gb_studio.tag == $selection.gb_studio.tag) and
    ($lock.gb_studio.commit == $selection.gb_studio.commit) and
    ($lock.gbvm.commit == $selection.gbvm.commit) and
    ($lock.gbdk.release_tag_commit | test("^[0-9a-f]{40}$")) and
    ($lock.gbvm.source_archive_sha256 | test("^[0-9a-f]{64}$")) and
    ([$lock.gbdk.archives["linux-x64"], $lock.gbdk.archives["darwin-arm64"]] |
        all(.sha256 | test("^[0-9a-f]{64}$")))' \
    "$lock" docs/journal/F01/release-selection.json >/dev/null || {
    echo "Invalid reference lock or inconsistent release selection." >&2
    exit 1
}
jq -r '.gb_studio.license, .gbvm.license | "\(.sha256)  \(.file)"' "$lock" | shasum -a 256 -c -

case "$(uname -s)-$(uname -m)" in
    Darwin-arm64) platform=darwin-arm64 ;;
    Linux-x86_64) platform=linux-x64 ;;
    *) echo "Reference build supports Linux x64 and Apple Silicon macOS." >&2; exit 1 ;;
esac

scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
trap 'exit 1' HUP INT TERM

# An offline run can point RGB_ARCHIVE_DIR at previously downloaded inputs.
# Check every input before extracting or executing anything from it.
fetch_checked() {
    name=$1
    url=$2
    digest=$3
    if [ -n "${RGB_ARCHIVE_DIR:-}" ]; then
        cp "$RGB_ARCHIVE_DIR/$name" "$scratch/$name"
    else
        curl --fail --silent --show-error --location --proto '=https' \
            --proto-redir '=https' --connect-timeout 20 --max-time 180 \
            --output "$scratch/$name" "$url"
    fi
    (cd "$scratch" && printf '%s  %s\n' "$digest" "$name" | shasum -a 256 -c -)
}

vm=$(jq -er '.gbvm.commit' "$lock")
source_name="gbvm-$vm.tar.gz"
fetch_checked "$source_name" "https://codeload.github.com/chrismaltby/gbvm/tar.gz/$vm" \
    "$(jq -er '.gbvm.source_archive_sha256' "$lock")"
tag=$(jq -er '.gbdk.tag' "$lock")
package=$(jq -er --arg p "$platform" '.gbdk.archives[$p].name' "$lock")
fetch_checked "$package" "https://github.com/gbdk-2020/gbdk-2020/releases/download/$tag/$package" \
    "$(jq -er --arg p "$platform" '.gbdk.archives[$p].sha256' "$lock")"

if [ "$mode" = fetch ]; then
    mkdir -p "$destination"
    cp "$scratch/$source_name" "$scratch/$package" "$destination/"
    exit 0
fi

tar -xzf "$scratch/$source_name" -C "$scratch"
tar -xzf "$scratch/$package" -C "$scratch"
source_dir="$scratch/gbvm-$vm"
cmp "$source_dir/LICENSE" LICENSES/GBVM-MIT.txt
"$scratch/gbdk/bin/sdcc" --version
if [ "$mode" = oracle ] || [ "$mode" = benchmark ] || [ "$mode" = demo ]; then
    cp "reference/$mode/test.c" "$source_dir/test/test1/test.c"
fi
if [ "$mode" = demo ]; then
    python3 tools/room-assets.py "$source_dir/test/test1"
    if [ "$replay" = 1 ]; then
        echo "#define ROOM_REPLAY 1" >> "$source_dir/test/test1/room_assets.h"
    fi
fi
if [ "$color" = 1 ]; then
    echo "settings: CGB hUGE MBC5" > "$source_dir/test/test1/Makefile.build"
fi
if ! make -C "$source_dir/test/test1" GBDK="$scratch/gbdk" > "$scratch/build.log" 2>&1; then
    tail -n 50 "$scratch/build.log" >&2
    exit 1
fi
rom="$source_dir/test/test1/build/rom.gb"
test -s "$rom"
printf 'GBVM test1 reference ROM (SHA-256): '
shasum -a 256 "$rom" | cut -d ' ' -f 1
if [ "$mode" = oracle ] || [ "$mode" = benchmark ] || [ "$mode" = demo ]; then
    mkdir -p "$destination"
    cp "$rom" "$source_dir/test/test1/build/rom.map" "$destination/"
    if [ "$mode" = oracle ] && [ "$color" = 0 ]; then
        RGB_ARCHIVE_DIR="$scratch" sh tools/verify-reference.sh --build-color-oracle "$destination/cgb"
    fi
    if [ "$mode" = benchmark ] || [ "$mode" = demo ]; then
        "$scratch/gbdk/bin/romusage" "$source_dir/test/test1/build/rom.map" -sJ -Q > "$destination/usage.json"
    fi
    exit 0
fi
expected=$(jq -er --arg p "$platform" '.test1_rom_sha256[$p]' "$lock")
(cd "$source_dir/test/test1/build" && printf '%s  rom.gb\n' "$expected" | shasum -a 256 -c -)
