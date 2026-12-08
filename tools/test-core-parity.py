"""Run relocatable core instruction fixtures on the pinned C ROM and Rust host VM."""
import argparse
import hashlib
import json
from pathlib import Path
import runpy

TOOLS = Path(__file__).resolve().parent
ROOT = TOOLS.parent
ORACLE = runpy.run_path(str(TOOLS / "trace-oracle.py"))
HOST = runpy.run_path(str(TOOLS / "test-vm-traces.py"))


def assemble(source, origin):
    """Hex bytes, label:, @big-endian-address and &little-endian-address."""
    data = bytearray()
    labels = {}
    references = []
    for token in source.split():
        if token.endswith(":"):
            label = token[:-1]
            if label in labels:
                raise ValueError(f"duplicate label {label}")
            labels[label] = origin + len(data)
        elif token.startswith(("@", "&")):
            references.append((len(data), token))
            data.extend([0, 0])
        else:
            data.extend(bytes.fromhex(token))
    for offset, token in references:
        order = "big" if token[0] == "@" else "little"
        data[offset:offset + 2] = labels[token[1:]].to_bytes(2, order)
    return bytes(data)


def compare(actual, expected):
    if len(actual) != len(expected):
        raise ValueError("event count differs")
    for index, (rust, c) in enumerate(zip(actual, expected)):
        for key in ("actor", "event_slots", "ui", "registers", "ram_bank", "scene", "payload", "links","vram","serial","palette","sgb","link_port","projectiles","camera","dialog"):
            if key in c:
                if rust.get(key) != c[key]:
                    raise ValueError(f"event {index} {key}: Rust {rust.get(key)}, C {c[key]}")
                c = {k: v for k, v in c.items() if k != key}
        # Keep the pilot's physical-store checks wherever the oracle has probes.
        if c.get("writes", []) is not None:
            HOST["compare"]([rust], [c])
            continue
        # Other handlers are observed at dispatch boundaries (PC, stack,
        # changed globals, bank, input and scheduler). No store-order claim.
        for key in c.keys() - {"emulator_frame", "writes"}:
            if rust[key] != c[key]:
                raise ValueError(f"event {index} {key}: Rust {rust[key]}, C {c[key]}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("oracle", "rust_binary", "report"):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    rom, symbols, digest = ORACLE["load_oracle"](args.oracle)
    dmg = rom, symbols, digest
    cgb = ORACLE["load_oracle"](args.oracle / "cgb")
    cases = []
    for spec in json.loads((ROOT / "compatibility/programs/core.json").read_text()):
        rom, symbols, _ = cgb if spec.get("video") == "cgb" else dmg
        origin = symbols["_rgb_program"]
        code = assemble(spec["code"], origin)
        fixture = {"bytecode": code.hex(), "joy0_by_frame": spec.get("inputs", [0])}
        fixture["ui"] = spec.get("ui", False)
        fixture["music"] = spec.get("music", [])
        fixture["scene"] = spec.get("scene", False)
        fixture["save"] = spec.get("save", False)
        fixture["rtc"] = spec.get("rtc", False)
        fixture["events"] = spec.get("events", False)
        if "actor" in spec:
            fixture["actor"] = spec["actor"]
        for key in ("update_tail","collision","video","tilemap","serial","palette","sgb","link","projectile_tail","camera","dialog"):
            if key in spec: fixture[key]=spec[key]
        c = ORACLE["trace"](rom, symbols, code, [], fixture["joy0_by_frame"], logical_clock=spec.get("logical_clock", False), actor=spec.get("actor"), observe_events=fixture["events"], ui=fixture["ui"], rtc=fixture["rtc"], music=fixture["music"], save=fixture["save"], scene=fixture["scene"], update_tail=spec.get("update_tail"), collision=spec.get("collision"),video=spec.get("video"),tilemap=spec.get("tilemap"),serial=spec.get("serial", False),palette=spec.get("palette"),sgb=spec.get("sgb",False),link=spec.get("link"),projectile_tail=spec.get("projectile_tail"),camera=spec.get("camera",False),dialog=spec.get("dialog"))
        rust = HOST["replay"](args.rust_binary.resolve(), fixture, origin)
        try:
            compare(rust, c)
        except ValueError as exc:
            raise ValueError(f"{spec['name']}: {exc}") from exc
        executed = {e["opcode"] for e in c if e["kind"] == "instruction"}
        if not set(spec["expect"]) <= executed or c[-1].get("result") != spec.get("result","done"):
            raise ValueError(f"incomplete execution: {spec['name']}")
        cases.append({"name":spec["name"], "bytecode":code.hex(), "executed":sorted(executed),
                      "events":len(c), "trace_sha256":hashlib.sha256(json.dumps(c, sort_keys=True).encode()).hexdigest()})
    required = set(bytes.fromhex("04 05 06 07 08 0a 0b 0f 10 11 12 19 1a 1c 23 24 25 26 28 29 2b 2c 76 77 89 8a"))
    observed = {op for case in cases for op in case["executed"]}
    if required - observed:
        raise ValueError(f"missing portable opcodes {sorted(required - observed)}")
    args.report.write_text(json.dumps({"c_rom_sha256":digest, "cgb_rom_sha256":cgb[2], "origin":dmg[1]["_rgb_program"], "cases":cases},indent=2)+"\n")
    print(f"{len(cases)} core programs matched the pinned C interpreter")


if __name__ == "__main__":
    main()
