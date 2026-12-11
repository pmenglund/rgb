# RP10 · Direct hardware evidence

Started 2026-12-09 06:22:23 UTC at
`2a68f36d13e6000f28d93738fd6b6ddcae1d0381` on
`task/RP10-hardware-evidence`. RP08 and RP09 supply the DMG and CGB
diagnostic identities and logical pictures. Check whether the trusted
Mac can identify a device and a safe observation path. A device claim
needs direct evidence for the exact game, mode and input. Keep Chromatic
and Nintendo results independent. Stop before any uncertain deployment,
boot or reset. No programmable cartridge has been allowlisted. Limit
discovery to local metadata and keep identifiers and captures private.

**06:24 UTC.** The trusted Mac reported no recognizable match in the USB
or camera inventory. The [package metadata](https://registry.npmjs.org/@modretro%2fchromatic-cli/1.2.1)
identified the executable as `chromatic-cli`. It was absent from PATH.
The [comparison sheet](../../../compatibility/rgb-pocket/hardware.json)
binds six regular builds to the existing emulator observations. Synthetic
USB and camera matches kept all four device rows pending. The checker
rejected missing, substituted and symlinked cartridges and altered evidence.
No CLI was installed, camera activated or device opened.

**06:28 UTC.** QA found that offline runs could miss a stale comparison
sheet and that a future observation lacked validation. Both Mac and Linux
compatibility checks now exercise the sheet with synthetic inventories.
The [record checker](../../../tools/pocket/check-observation.py) checks the
deployed hash, device details, input method, frame annotations and private
capture digest. An intentional change at picture 9 failed at picture 9.
Mac and Linux again produced identical results for all 14 cases. The
[run record](20261209T062223Z.json) lists the remaining limits. All
hardware rows remain pending. No cartridge operations were performed.

**06:29 UTC.** Workflow pin `8d1e27c191463c002ce2f76e43e9d39251dc6774`
passed actionlint. Repeated the offline Linux compatibility stage from
a clean archive of the pinned tools with a separate candidate checkout.
The synthetic hardware tests passed and all 14 case reports matched the
Mac files byte for byte. The hosted PR still needs authorization.

## 2026-12-10 20:18:14 UTC · Preserve reviewed observations in both dashboards

Started from `ff3e309` on `task/RP10-observation-links`. RP08 and RP09
supply six regular diagnostic builds and their logical picture sequences.
The generator always writes pending device cells, even if the operator
has reviewed a recording. Test whether a separate reviewed summary can
keep those links across regeneration without letting a local capture
or emulator agreement grant a device verdict.

Require exact device, mode, regular ROM and input identity. Keep each
hardware result separate from the emulator verdicts. Check a synthetic
pass and a disagreement at the first differing picture. Reject stale or
misplaced evidence. With no records, require unchanged reports and all
four device rows pending. Stop before hardware operations or publication.

The [review workflow](../../../compatibility/rgb-pocket/HARDWARE.md#link-a-reviewed-result)
now produces a summary for human review. Both dashboards link reviewed
results by device and case. The comparison sheet counts each diagnostic
once. Mixed firmware, model, revision or input method cannot establish
a complete pass. Mismatches remain visible even when both emulators pass.

A disposable checkout reproduced a synthetic Chromatic failure at
picture 9. Regeneration preserved the result and kept the three other
device rows pending. A separate test showed a Nintendo pass alongside
the failure. The private filename and operator notes stayed out of the
reports. The verifier selected only the expected software comparison fields.

Security found no actionable issues. QA caught a stale overview risk.
Added `hardware.py --table` and a check that rejects a contradictory
overview. Repeated the workflow and both offline suites. All 14 cases
passed. All 18 generated files matched a fresh run from `ff3e309` on
Mac and Linux. The older checked-in cases differ from the fresh baseline
only in the engine digest. Kept the existing reports and workflow pin.

No recognizable hardware path was available. No cartridge was written,
no capture was taken and all four real device rows remain pending.
See the [run record](20261210T201814Z.json).

Finished at 20:36:02 UTC after 1068 seconds.
