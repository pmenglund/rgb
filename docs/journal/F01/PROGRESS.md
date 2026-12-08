# F01 · Foundation

Give every pilot task the same starting point so we can reproduce a result and compare the Rust runtime with the version of GBVM that game developers actually received.

## 2026-12-07 · Selected the reference runtime

GB Studio 4.3.3 was the latest stable release. We verified the exact GBVM revision it shipped and recorded it in the project baseline, commit `6f46187`. That gives us a fixed reference even as upstream development continues. [Release verification](release-selection.json)

Next, identify the version of GBDK, the Game Boy development kit, used by that release. We can do this while physical Chromatic testing is deferred.

## 2026-12-08 UTC · Matched the tools shipped by GB Studio

The release specifies GBDK 4.5.0 and a checksum for each download. The Linux x64 and Apple Silicon archives both matched. On the Mac, the pinned toolchain compiled and linked the upstream test ROM. A deliberately damaged tool archive stopped verification before extraction. [Reference lock](../../../reference/lock.json)

The workspace now separates portable Rust code from the C reference build. Next, repeat the build from a clean checkout and compare the Linux and Mac outputs. [Foundation contracts](../../adr/0001-foundation.md)

## 2026-12-08 UTC · Built on both hosts

Ubuntu 24.04's packaged Cargo exposed a lockfile compatibility issue. After switching to a compatible format, the same verification command built the upstream ROM on Linux x64 and Apple Silicon. The resulting hashes differ. Use the Linux build as the reference for later comparisons and record each artifact's host and hash. Hosted CI is pending because the owner requested a local branch. [Build evidence](foundation.json)

A second build reproduced each platform's hash. The linker received identical object lists but placed some symbols in different ROM banks. Both images are 131,072 bytes. Verification now checks the expected ROM hash for the host. R01 will test behavior using the Linux reference.

## 2026-12-08 UTC · Reviewed the foundation checks

Independent QA review added checks for damaged inputs and unexpected output, and explicit reuse restrictions for bundled files with unresolved provenance. Security review led to a separate download step so hosted CI can run the compiler offline. The remaining local check is a fresh clone of the result commit.

## 2026-12-08 UTC · Passed clean-checkout verification

A fresh clone of commit `8abbcef` passed `make verify` on Apple Silicon and in the offline Linux x64 container. Both builds reproduced their expected ROM digest and left the checkout clean. The foundation work is ready locally. Hosted CI and integration remain pending. Chromatic testing is deferred. [Results and reproduction commands](foundation.json)

## 2026-12-08 UTC · Pull request validation

Foundation passed on GitHub's Linux runner for `f41e308`. The PR workflow now cancels superseded runs and keeps a separate check on pushes to `main`. Local verification reproduced the Linux reference ROM. GitHub reported that the current plan for this private repository does not support required checks, so reviewers must confirm the result before accepting a PR. [Setup evidence](pr-ci.json)
