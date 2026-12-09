#!/bin/sh
# Fetch only the public fixtures. Run in the target shell, with Docker for RGBDS.
set -eu
umask 077
out=${RGB_POCKET_COMPAT:-target/rgb-pocket/compat}
mkdir -p "$(dirname "$out")"
mkdir "$out"
out=$(CDPATH= cd "$out" && pwd)
work=$(mktemp -d "$out/preparation.XXXXXXXX")
mkdir "$work/bin" "$work/src" "$work/build"
fetch() {
    curl --fail --silent --show-error --location --proto '=https' --proto-redir '=https' \
        --max-filesize 16777216 -o "$work/$1" "$2"
    printf '%s  %s\n' "$3" "$work/$1" | shasum -a 256 -c -
}
mts=mts-20260714-0944-31510e1
fetch mts.tar.gz "https://gekkio.fi/files/mooneye-test-suite/$mts/$mts.tar.gz" \
    5f0694e4e9e58441db23ff057a5ab681870d4cfaed91267e99885936db8e6f1d
for case in ei_sequence if_ie_registers instr/daa timer/tim00; do
    tar -xOzf "$work/mts.tar.gz" "$mts/acceptance/$case.gb" > "$out/${case##*/}.gb"
done
fetch dmg-acid2.gb https://github.com/mattcurrie/dmg-acid2/releases/download/v1.0/dmg-acid2.gb \
    464e14b7d42e7feea0b7ede42be7071dc88913f75b9ffa444299424b63d1dff1
fetch reference-dmg.png https://raw.githubusercontent.com/mattcurrie/dmg-acid2/dc2295408f881637ff69f784d8d93f3d2db30181/img/reference-dmg.png \
    ca966d50895c7efef05838590d148c2cbfd7fba57dab986f25b35b4da71abb57
cp "$work/dmg-acid2.gb" "$work/reference-dmg.png" "$out/"
pong=be8c382fa7cd8a78c472fce7f4d84b047d129a00
fetch pong.tar.gz "https://codeload.github.com/mdsteele/gb-pong/tar.gz/$pong" \
    9820100809a6ef4d78e5c23c2f7db071120b9d53eb967f9c80e30b467b4a49b9
fetch rgbds.tar.xz https://github.com/gbdev/rgbds/releases/download/v0.5.2/rgbds-0.5.2-linux-x86_64.tar.xz \
    d96bfa63d8a71b0eb3518fb0d98e7ac41bd45c2a83c4e677e73d48e3aca5b789
for file in bgdata.asm header.asm interrupt.asm main.asm memory.asm objdata.asm hardware.inc macros.inc; do
    tar -xOzf "$work/pong.tar.gz" "gb-pong-$pong/src/$file" > "$work/src/$file"
done
tar -xJf "$work/rgbds.tar.xz" -C "$work/bin" rgbasm rgblink rgbfix
docker run --rm --platform linux/amd64 --network none --read-only --cap-drop ALL \
    --user "$(id -u):$(id -g)" --security-opt no-new-privileges --tmpfs /tmp:exec,mode=1777 \
    -v "$work/src:/pong/src:ro" -v "$work/bin:/rgbds:ro" -v "$work/build:/out" -w /pong \
    python:3.13-slim-bookworm@sha256:f0fa218d5b06f9b9235024fa061cde2cb141f726de52134471053d2d9b5324a3 sh -ec '
        for name in bgdata header interrupt main memory objdata; do
            /rgbds/rgbasm -o "/out/$name.o" "src/$name.asm"
        done
        /rgbds/rgblink -n /out/pong.sym -o /out/pong.gb /out/*.o
        /rgbds/rgbfix -v -p 0 /out/pong.gb
    '
cp "$work/build/pong.gb" "$out/"
case ${1:-all} in
    all) python3 -B tools/pocket/build-diagnostics.py "$out/diagnostics" ;;
    public-only) ;;
    *) exit 2 ;;
esac
