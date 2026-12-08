#!/bin/sh
# Exercise the two failure paths that protect the reference build.
set -eu
root=$(pwd)
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
trap 'exit 1' HUP INT TERM
mkdir -p "$scratch/reference" "$scratch/archives"
ln -s "$root/docs" "$scratch/docs"
ln -s "$root/LICENSES" "$scratch/LICENSES"
cd "$scratch"
export RGB_ARCHIVE_DIR="$scratch/archives"

expect_failure() {
    if sh "$root/tools/verify-reference.sh" > report 2>&1; then
        echo "Verifier accepted $1" >&2
        exit 1
    fi
    if ! grep -F "$2" report >/dev/null; then
        cat report >&2
        exit 1
    fi
}

jq '.gb_studio.tag = "changed-for-test"' "$root/reference/lock.json" > reference/lock.json
expect_failure "a mismatched release" "inconsistent release selection"

cp "$root/reference/lock.json" reference/lock.json
commit=$(jq -er '.gbvm.commit' reference/lock.json)
archive="gbvm-$commit.tar.gz"
printf 'damaged archive\n' > "archives/$archive"
expect_failure "corrupt source" "$archive: FAILED"
echo "Rejected an inconsistent release and a corrupt archive."
