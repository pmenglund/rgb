#!/bin/sh
set -eu
case "${1:---full}" in
    --full|--smoke|--ci) mode=${1:---full} ;;
    *) echo 'expected --smoke, --full or --ci' >&2; exit 2 ;;
esac
if [ "$mode" != --ci ]; then
    . tools/multicart-env.sh
    sh tools/check-target-toolchain.sh
fi
python=${RGB_EMULATOR_PYTHON:?set RGB_EMULATOR_PYTHON to the pinned PyBoy interpreter}
out=${RGB_MULTICART_OUT:-target/multicart}
mkdir -p "$out/verification"
run=$(mktemp -d "$out/verification/run.XXXXXXXX")
echo "Multicart evidence: $run"
rustc --edition=2021 -O -D warnings examples/lost-raven-rom/tests/routes.rs -o "$run/routes"
"$run/routes" "$run"
sh tools/build-multicart-probe.sh "$run"
"$python" -B tools/verify-multicart.py "$mode" "$out" "$run"
