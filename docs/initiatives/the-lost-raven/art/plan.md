# Original cartridge art

Own the indexed art generator in examples/lost-raven-rom/art.py. Draw three distinctive landscapes, terrain, hero, both ravens, enemies, pickups, objective and readable type. Return tile maps, attributes, palettes and 2bpp patterns for the cartridge packer. Check budgets and inspect rendered previews at Game Boy resolution. Record the results for LR01.

## LR01 art record

Started 2026-12-11 01:49:46 UTC at `6c8f29d23adaa72e8f44d8836146eff289c56ed1`. The packer needs 208 or fewer unique 8×8 patterns per scene, leaving 48 font positions, and an independent 8×16 object bank. The working hypothesis is that repeated mountain, ice and palace silhouettes leave room for a different landmark in every kind of room. Validate palette and pattern limits, sprite ordering, repeatability and a 160×144 preview. Use original indexed art with the Python standard library. No external asset sources are needed.

## Decisions and outcome

The original MIT-licensed art lives in [art.py](../../../../examples/lost-raven-rom/art.py). All backgrounds share the same ledges as the Rust collision data. The packer owns lettering and reserves background tiles 208–255 plus palette 7. The Viking uses one three-ink palette, with cream highlights shared by helmet and skin. Distinct silhouettes and bright upper edges separate the platforms from the scenery as the light changes.

The first previews had rectangular patches behind the longship and giant. The generator now remaps only tiles intersecting a landmark to the nearest colors in its palette. Lighting changes every four rooms. The reunion leaves room for two animated raven objects on either side of Odin. Previewing the actual six-ledge layouts exposed repetition, so the final version adds firs, northern lights and bridge arches.

Using Python 3.14.3, run `rustc --edition 2021 examples/lost-raven-rom/export.rs -o target/lost-raven/export` after creating the output directory. The main cartridge build runs the same export and validates the allocation. The following check measures the unlettered data from the repository root.

```sh
PYTHONPATH=examples/lost-raven-rom python3 -B - <<'PY'
import hashlib
from pathlib import Path
import art, pack
digest = hashlib.sha256()
counts = []
for realm, n, ledges, name, _ in pack.views(Path("target/lost-raven/export")):
    args = realm, n, ledges, name
    tiles, ids, attrs, colors = art.scene(*args)
    assert art.scene(*args) == (tiles, ids, attrs, colors)
    assert [len(d) for d in (tiles, ids, attrs, colors)] == [4096, 576, 576, 64]
    assert max(ids) < 208 and max(attrs) < 7
    assert not any(tiles[208*16:]) and not any(colors[56:])
    for x, y, width in ledges:
        assert all(attrs[y*32+i] in (4, 6) for i in range(x, x+width))
    counts.append(1 + max(ids))
    digest.update(tiles + ids + attrs + colors)
objects, colors = art.sprites()
assert len(objects) == 4096 and len(colors) == 64 and not any(objects[1120:])
assert all(any(objects[k:k+32]) for k in range(0, 1120, 32))
digest.update(objects + colors)
print(len(counts), min(counts), max(counts), digest.hexdigest())
PY
```

At 2026-12-11 02:01:04 UTC, 678 seconds after starting the art task, 60 views passed the repeatability, sizing, ledge and palette checks. They use 106–196 background patterns and 70 shared object patterns. The combined raw art SHA-256 was `3c7e4232983b92936179970056572c798c7fa77b6f79d497a89e25f4fd066e9c`. Local evidence under `target/lost-raven/` includes `art-proof.json`, `art-preview.png` and `art-real.png`. These are decoded art previews with illustrative object placement. Emulator and physical checks belong to the integrated cartridge run. Active time, queue time, token total and result commit are null. No human intervention or external publication occurred in this task.
