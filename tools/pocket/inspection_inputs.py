"""Identify all tracked inputs to the offline inspection build."""
from hashlib import sha256
from pathlib import Path


def identities():
    files = [Path(p) for p in (
        "reference/rust-target.json", "tools/prepare-target-workspace.sh",
        "tools/generate-inspection.py", "tools/game_inspection.py", "tools/pocket/build-inspection.py",
        "tools/pocket/inspection_inputs.py", "crates/xtask/src/starter.rs",
    )]
    for name in ("crates/rgb-hal", "crates/rgb-target", "crates/rgb-inspect", "examples/pressure-plate-rom"):
        base = Path(name)
        files += [base / "Cargo.toml", *(base / "src").rglob("*.rs")]
    game = Path("examples/pressure-plate-rom")
    files += [game / name for name in ("Cargo.lock", "inspect-objects.json", "header.toml", "assets/tiles.bin", "assets/cells.bin")]
    return {str(p): sha256(p.read_bytes()).hexdigest() for p in sorted(files)}
