# P10 · Game identity and prebuilt compilers

2026-12-25 02:02:10 UTC. The baseline is 6152c40 plus the reviewed P07–P09 changes. Commit that tree and run hosted CI on a draft branch. Verify a new game uses its own name, editable cartridge title, output and target when built, moved, inspected and previewed for loading. Preserve the exact Pressure Plate reference ROM. Check that pinned Apple Silicon and Linux x86-64 compiler packages can replace a source build, reject corrupted inputs, retain notices and support offline installation.

2026-12-25 02:16 UTC. The first [Foundation run](https://github.com/pmenglund/rgb/actions/runs/51706300835) passed. [Pocket preparation](https://github.com/pmenglund/rgb/actions/runs/51706300807) stopped before the PR checkout because the current Debian package list changed. The December 9 snapshot reproduced both existing dpkg hashes in separate pinned containers. Use this mirror only for the disposable build context. The public Linux release matches the reviewed compiler archive checksum. The PR can restore it before offline checks without a token. Security review suggested an explicit HTTPS redirect restriction, now included.

The owner selected a clean Apple Silicon rebuild with neutral paths. The earlier test export stays private. The new build has its own home, temporary and Cargo directories.
