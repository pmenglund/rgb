# Licensing and provenance

Checked 2026-12-07 against public upstream pages (not a file-by-file audit). Direct source-informed porting of MIT-covered GBVM code is permitted subject to retention of notices. No clean-room process is required for that licensed material.

| Component | Verified license / rule | Source |
|---|---|---|
| GBVM (Chris Maltby fork) | MIT; Copyright (c) 2020 Toxa. Preserve copyright and permission notice in copies/substantial portions, including translated code. | https://github.com/chrismaltby/gbvm/blob/main/LICENSE |
| Original GBVM | MIT as identified by upstream repository. | https://github.com/untoxa/gbvm |
| GB Studio | MIT; Copyright (c) 2019–2026 Chris Maltby; same notice obligation. | https://github.com/chrismaltby/gb-studio/blob/develop/LICENSE |
| GBDK-2020 runtime/library and makefiles | GPLv2 with linking exception, per top-level license overview; normal linking is distinct from copying/translating library implementation. | https://github.com/gbdk-2020/gbdk-2020/blob/develop/LICENSE |
| GBDK bundled components | Mixed: zx0 library BSD-3-Clause; optional crash handler zlib; png2asset MIT; other licenses including SDCC and LCC. Follow exact component terms. | Same GBDK license overview |

GBDK says typical compiled game ROMs need no GBDK license credit, with specific exceptions including zx0; redistribution of the toolchain/source is different. Do not generalize its linking exception to an independently translated library. A direct Rust translation of GPL-covered implementation can be a derivative subject to GPL obligations; reading GPL source and using facts/interfaces is not automatically forbidden, but track provenance and avoid expressive copying for a permissively licensed runtime. Use C/GBDK as a separate test/build dependency, retain its licenses if redistributed, and prefer own hardware implementation from permissively licensed specs or independently implemented hardware behavior. Do not bundle proprietary Nintendo BIOS, ROMs or assets.

## Agent policy
1. Pin exact upstream commits used by selected GB Studio release. Review source headers, nested license files, submodules, copied assets, `third-party/` and generated inputs; root MIT is not universal. Verify toolchain/emulator/Rust dependency licenses too.
2. Record each source-derived implementation path with upstream URL, commit, file/symbol/lines, SPDX license, nature of reuse, retained notice and reviewer. Create `THIRD_PARTY_NOTICES.md` and `LICENSES/` from actual pinned sources. Do not write fabricated license text or attribution.
3. Gate imports/translation on allowlist; MIT/BSD/zlib etc only when obligations are satisfied. Unknown or incompatible terms block that item pending review. GPL-covered translated code requires deliberate licensing decision; linking exceptions must be inspected for exact version. Do not automatically relicense third-party material under RGB's proposed MIT license.
4. Check SBOM, source provenance and binary distribution obligations in CI, with manual audit where scanner coverage is incomplete. Keep upstream source separate/read-only for oracle use; document redistribution vs local use.
5. Owner must choose RGB's license and approve any material copyleft or commercial-distribution decision. This is an initial engineering assessment, not a definitive legal opinion; third-party tree could not be fully audited in this review.
