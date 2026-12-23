# Pocket hardware evidence

On 2026-12-09 UTC the Mac recognized no matching USB or camera name.
`chromatic-cli` was absent from PATH. An original handheld or a generic
capture adapter may be invisible to these checks. See the
[discovery record](../../docs/journal/RP10/PROGRESS.md) and
[comparison sheet](hardware.json).

| Device | Mode | Reviewed diagnostics | Result |
| --- | --- | --- | --- |
| Chromatic | [DMG](dmg-results/DASHBOARD.md) | 0 of 4 | pending |
| Nintendo | [DMG](dmg-results/DASHBOARD.md) | 0 of 4 | pending |
| Chromatic | [CGB](cgb-results/DASHBOARD.md) | 0 of 2 | pending |
| Nintendo | [CGB](cgb-results/DASHBOARD.md) | 0 of 2 | pending |

The counts cover regular Rust diagnostics with reviewed observations.
Follow each mode link for individual passes, mismatches and untested cases.
The initial inventory found no verified capture, input, boot, reset or
readback path. No cartridge was allowlisted or written during discovery.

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

## Link a reviewed result

Run the checker with `--summary` on a trusted Mac. Save its output privately
for review. A valid mismatch prints a JSON summary, reports the first
differing picture on stderr and exits unsuccessfully. Invalid records
produce no summary.

```sh
umask 077
scratch=$(mktemp -d)
python3 -B tools/pocket/check-observation.py "$diagnostics" "$record" --summary > "$scratch/review.json"
```

Compare the summary with the capture and private record. Check the model,
revision and firmware for serial numbers or personal details. The summary
keeps those three labels, device, mode, case, button source, input masks,
visible states, verdict, first difference and SHA-256 digests of the
readback, private record and capture. Keep the original record, operator
notes and footage outside the checkout. The digests let a reviewer locate
and check the private originals. They cannot prove that a run took place.

After review, place only the approved JSON under
`compatibility/rgb-pocket/observations/<system>-<device>-<case>.json`.
Use lowercase names, for example `cgb-chromatic-palette.json`. The directory
accepts one summary per diagnostic, device and mode. Preserve earlier
evidence and investigate any disagreement before replacing a result.

Generate fresh reports from the prepared fixtures in the host shell.
Use the same paths as in [public compatibility](README.md#public-compatibility).
The normal verification command checks the existing reports first, so use
the generator directly while adding a new observation.

```sh
cargo build --offline --locked --release --manifest-path pocket/Cargo.toml \
    --bin rgb-pocket-compat --target-dir "$scratch/target"
mkdir "$scratch/reports"
RGB_POCKET_DIAGNOSTICS="$diagnostics" "$RGB_EMULATOR_PYTHON" -B tools/pocket/compare-public.py \
    "$scratch/target/release/rgb-pocket-compat" "${RGB_POCKET_COMPAT:-target/rgb-pocket/compat}" "$scratch/reports"
```

Review both result directories before updating `dmg-results` and
`cgb-results` here. Run `python3 -B tools/pocket/hardware.py "$diagnostics"`
again and refresh `regular_diagnostics` and `devices` in `hardware.json`.
Replace the table above with the output of
`python3 -B tools/pocket/hardware.py --table`. Run `cargo xtask verify-pocket-compat`.
Commit the summary, linked reports and comparison sheet together.

Each device cell links its own summary. The JSON index and case record
include its SHA-256. A mismatch appears even when both emulators pass.
The sheet reports a failure on any mismatch. A pass requires all regular
diagnostics for that mode with the same model, revision, firmware and
input method. Incomplete or mixed coverage stays pending.

## RGB Arcade manual observations

No hosted job writes to a cartridge. Use the [hardware policy](../../docs/workstreams/HARDWARE.md) and an owner-approved device, candidate digest and operation. Record the exact model, firmware, programmable cartridge, supported MBC5 profile, battery, preservation and restoration procedure, safe reset, capture capability and readback. Leave hardware results pending when identity, recovery, authorization or readback is unavailable. The checker supports full readback only. The diagnostic ROMs and synthetic tests never establish a pass for the collection.

For a private observation, keep the manifest and its exact `rgb-multicart.gbc` together. Save the manual record beside its captures and run

```sh
python3 -B tools/pocket/test-arcade-hardware.py
python3 -B tools/pocket/check-arcade-hardware.py "$manifest" "$record"
```

The record has integer `version` 1, `device` set to `Chromatic`, text fields `model`, `firmware`, `cartridge`, `capture_method` and `operator_steps`, menu-ordered `games`, and matching `rom_sha256` and `readback_sha256`. Report `missing_frames` as an integer and `first_difference` as null or a description of the first difference. Each entry of `observations` includes `event`, an increasing integer `time_ms`, a local capture filename in `file`, its `sha256` and the manual boolean `matches`. Keep captures and device identifiers private.

Record `menu.row_one`. In menu order record `lost-raven.music` and `lost-raven.next_room`, `pressure-plate.open` and `pressure-plate.cross`, or `lantern-room.lit`, each followed by the title’s `.return` and `.silent_menu` observations. Verify row one, palette and silence on return. Record `reset.row_one`. On the battery profile power off completely, restart and record `power_cycle.row_one`. For each game record `.cancel_new`, `.resume`, `.progress` and `.return` in menu order. The checker verifies ordered records and file identities. Independent human review establishes what the captures show. Unattended and Nintendo device results stay separate.
