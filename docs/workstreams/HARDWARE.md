# Hardware-in-the-loop

Owner has ModRetro Chromatic Codex Edition and two cartridges; do not infer they are writable. Use Mac initially, potentially a dedicated runner later. Official CLI and USB video capture are candidate interfaces; verify actual installed CLI, firmware and workflows. A prior discussion indicated manual boot may be required; unattended boot/reset and telemetry remain unverified.

1. Discover USB IDs, CLI version/help, cartridge identifiers, developer mode, supported flash/readback/reset/boot and video modes. Record a capability matrix with observed evidence. No write until owner identifies and allowlists programmable cart; preserve game cartridges and save data.
2. Build a queue and exclusive device lock. Deploy a known test ROM, verify readback/hash if supported or use a ROM identity displayed at runtime. Execute self-checking ROM with deterministic seed. Report results via verified link/serial path or encode test ID/checksum/pass/fail in display tiles and decode USB video. Use logical frame sequence; don't assume webcam timing is cycle-accurate.
3. For automated recovery, test supported soft reset and physical power cycle; USB power interruption might not reset a battery-powered device. If necessary propose external power/button actuators, safe voltage interfacing and link port adapter. Test-only input injection is not equivalent to real button validation; add electrical or mechanical input injection for end-to-end tests if software interface unavailable. Avoid custom electronics until software paths exhausted. Owner approval required for hardware purchases/modifications.
4. Compare C/Rust runs with same initial conditions, screen capture and test checksums; collect trace and timing diagnostics when observable. Batch test programs to reduce flash wear. Add timeout, bounded retry, quarantine and failure artifacts. Target 100 consecutive unattended infrastructure-success runs plus intentional failure detection. No original Nintendo hardware claim from FPGA hardware alone.
5. Integrate via trusted self-hosted CI runner. Avoid untrusted PR code, validate ROM/manifest, allowlist hardware, isolate host privileges, record run results and offline status. Keep human setup separate from unattended run metrics.

Candidate references (verify exact versions and capabilities):
- https://www.npmjs.com/package/@modretro/chromatic-cli
- https://support.modretro.com/en_us/chromatic-codex-edition-quickstart-guide-By1iOlcMg
- https://modretro.com/blogs/blog/how-to-record-and-stream-gameplay-on-chromatic
- https://github.com/Gekkio/mooneye-test-suite
