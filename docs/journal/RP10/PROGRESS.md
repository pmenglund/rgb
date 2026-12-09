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
