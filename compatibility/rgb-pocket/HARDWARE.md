# Pocket hardware evidence

On 2026-12-09 UTC the Mac recognized no matching USB or camera name.
`chromatic-cli` was absent from PATH. An original handheld or a generic
capture adapter may be invisible to these checks. See the
[discovery record](../../docs/journal/RP10/PROGRESS.md) and
[comparison sheet](hardware.json).

| Device | Mode | Rust cases | Direct evidence | Missing information |
| --- | --- | --- | --- | --- |
| Chromatic Codex Edition | [DMG](dmg-results/DASHBOARD.md) | sprites, window, interrupts, banks | pending | Device, firmware, mode and cartridge identity |
| Chromatic Codex Edition | [CGB](cgb-results/DASHBOARD.md) | palette, graphics | pending | Device, firmware, mode and cartridge identity |
| Nintendo Game Boy | [DMG](dmg-results/DASHBOARD.md) | sprites, window, interrupts, banks | pending | Original unit, revision and cartridge identity |
| Nintendo Game Boy Color | [CGB](cgb-results/DASHBOARD.md) | palette, graphics | pending | Original unit, revision and cartridge identity |

No capture, input, boot, reset, readback or development mode has been
verified on any unit. No cartridge is allowlisted for writing. No device
was opened, reset or written. The other public cases also lack device evidence.

## Prepare a comparison on the trusted Mac

Use the [public fixture preparation](README.md#public-compatibility) first.
From a reviewed checkout run these commands locally, outside PR automation.

```sh
diagnostics=${RGB_POCKET_COMPAT:-target/rgb-pocket/compat}/diagnostics
python3 -B tools/pocket/test-hardware.py "$diagnostics"
python3 -B tools/pocket/hardware.py "$diagnostics"
```

The command checks all six regular builds against the manifests and linked
emulator records. It reads the macOS USB registry and camera inventory
without starting capture. It checks for the CLI on PATH without invoking it.
A successful exit means the comparison sheet was prepared. Inventory values
are `candidate`, `none_recognized` or `unavailable`. None authorizes deployment.
A missing or altered fixture stops preparation. Keep local outputs private.

## Record a direct observation

1. Reserve one device on a trusted host. Follow the [hardware workflow](../../docs/workstreams/HARDWARE.md).
   Verify the hardware revision, firmware where applicable, mode, CLI version,
   boot and safe reset procedure, video format and cartridge identity. Keep
   serials private. Stop if identity, reset safety or deployment is uncertain.
   Only the owner can allowlist a specific programmable cartridge for writes.
2. Select the regular build by its full SHA-256 in the sheet. Verify the
   deployed bytes by authorized readback. These builds lack an on-screen
   build identifier and frame counter. A familiar scene alone cannot prove
   identity. If readback is unavailable, stop until a visible, verifiable
   build identifier exists and both emulators have tested those same bytes.
3. Record startup, physical or injected buttons, actual input sequence and
   each manual action. Match the [scene signals](../../examples/diagnostics/README.md)
   to the linked regular-build pictures. Mask 1 is Right and 0 releases it.
   Hold Right on DMG pictures 4–6 or CGB pictures 8–10. The changed scene
   appears on 5–7 or 9–11 respectively, except for the interrupt scene
   which alternates independently. Record the first complete scene and each
   transition. Leave exact frame claims pending if alignment is ambiguous.
   Camera timestamps cannot establish cycle timing.
4. Preserve a private capture, its SHA-256, observed transitions, the first
   difference and any dropped pictures. Link a sanitized observation from the
   corresponding dashboard row with its device, mode, case, digest, input,
   evidence and verdict. A disagreement stays visible until investigated.
   Keep manual and unattended runs separate. Never infer a Nintendo result
   from a Chromatic run or a device result from emulator agreement.

The generated emulator dashboards start with pending device columns. Keep
reviewed physical observations separately and reconcile those links before
replacing a dashboard that contains direct observations.

## Check a private observation

Keep the JSON record and its sibling capture outside the checkout. Run
`python3 -B tools/pocket/check-observation.py "$diagnostics" "$record"`
with the private JSON path in `record`. This example shows the required
fields for a palette observation. Replace every placeholder with measured
data. Do not use the example as evidence.

```json
{
  "device": "Chromatic", "system": "CGB", "case": "palette",
  "model": "<model>", "revision": "<board revision>", "firmware": "<version>",
  "startup": "<boot sequence>", "reset": "<verified procedure>",
  "manual_steps": "<actions>", "alignment": "<how each logical picture was identified>",
  "input_method": "physical", "inputs": [0,0,0,0,0,0,0,1,1,1,0,0,0,0],
  "readback_sha256": "<digest of deployed bytes>",
  "capture": "scene.mov", "capture_sha256": "<digest of scene.mov>",
  "states": [0,0,0,0,0,0,0,1,1,1,0,0,0], "verdict": "pass"
}
```

Use `Chromatic` or `Nintendo`, `DMG` or `CGB`, and `physical` or `injected`.
Use `fixed` for fixed Nintendo firmware and record the hardware revision.
For each picture starting at 2, label the original scene 0 and its
changed appearance 1. The interrupt tile alternates starting at 0.
Record `fail` on a mismatch. A valid failure exits unsuccessfully and
reports the first differing picture. Keep incomplete or unaligned captures
pending. The checker verifies hashes and operator annotations. A reviewer
must inspect the actual capture, readback and device identity before
publishing any result. No command updates a dashboard from local footage.
