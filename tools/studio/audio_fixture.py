"""Generate register and timing test inputs in a disposable Objects starter."""
# SPDX-License-Identifier: MIT
import json
import sys
from pathlib import Path


def restore_legacy(game, pinned):
    """Reconstruct only the pre-audio files in a disposable CI starter."""
    import shutil
    templates = pinned / "examples/pressure-plate-rom/templates"
    for key in ["src/soundtrack.rs", "assets/audio.json", "tools/rom/src/audio.rs",
                "crates/rgb-game/src/audio.rs"]:
        (game / key).unlink()
    for path in ["src/lib.rs", "src/inspect_fields.rs", "src/interaction.rs", "src/game.rs"]:
        source = {"src/game.rs": "objects", "src/interaction.rs": "relay-rules"}.get(path, "relay")
        shutil.copyfile(templates / source / path, game / path)
    for key in ["crates/rgb-game/src/lib.rs", "tools/rom/src/lib.rs", "tools/rom/src/assets.rs"]:
        shutil.copyfile(pinned / key, game / key)


def configure(project):
    source = project / "assets/audio.json"
    a = json.loads(source.read_bytes())
    template = a["sounds"][0]["steps"][0]["voice"]
    voices = [dict(template, channel=i, id=str(i), decay=0) for i in range(4)]
    # Repeated test pulses, with independent starts to exercise every APU voice.
    patterns = [dict(name=key, id=key, cells=[
        dict(instrument=str(c), channel=c, row=r, pitch=1750 + c * 33)
        for r in range(0, 64, interval) for c in range(4)])
        for key, interval in [("dense", 4), ("sparse", 8)]]
    a["songs"] = [dict(id="test", name="Test", instruments=voices, tempo=2,
                       patterns=patterns, order=["dense", "sparse"], loopStart=0)]
    a["bindings"] += [dict(target=f"room:{i}", event="enter", music="play:test")
                      for i in (0, 1)]
    source.write_text(json.dumps(a))


if __name__ == "__main__":
    configure(Path(sys.argv[1]))


def two_cells(game, rgb):
    """Run the two grants, a simultaneous door cue, both branches and held A."""
    import subprocess
    from frame_png import read_inspection

    world = game / "assets/studio.json"
    audio = game / "assets/audio.json"
    before = world.read_bytes(), audio.read_bytes()
    doc = json.loads(before[0])
    doc["definitions"].append(dict(id="power", name="Power Cell", kind="pickup", sprite="cell",
        defaults=dict(need=0, give=1, text="", locked="")))
    for i, room in enumerate(doc["rooms"]):
        room["objects"].append(dict(id=f"power{i}", definition="power", x=6, y=9,
            overrides=dict(need=1, give=2) if i else {}))
    world.write_text(json.dumps(doc))
    configure(game)
    a = json.loads(audio.read_bytes())
    a["songs"].append(dict(a["songs"][0], id="online", name="Power online", tempo=3))
    step = a["sounds"][0]["steps"][0]
    a["sounds"].append(dict(id="chime", name="Test chime", priority=2,
                        steps=[dict(step, ticks=4), dict(step, pitch=-2, ticks=2), dict(step, ticks=4)]))
    a["bindings"][-1]["sound"] = "denied"  # Intake arrival competes with exit0 and departure.
    a["bindings"] += [
        dict(target="object:power", event="success", sound="chime"),
        dict(target="object:power", event="locked", sound="denied"),
        dict(target="instance:power1", event="success", sound="confirm", music="play:online"),
        dict(target="room:0", event="leave", sound="confirm"),
        dict(target="instance:exit0", event="success", sound="chime")]
    audio.write_text(json.dumps(a))
    def run(*args):
        result = subprocess.run([rgb, *args], cwd=game, capture_output=True)
        if result.returncode:
            raise RuntimeError(result.stderr[-1200:].decode(errors="replace"))
        return result.stdout
    report = json.loads(run("test", "--rules", "--json"))["audio"]
    def at(key):
        return report["assets"][key]["offset"]
    assert any(r["instance"] == "exit0" and r["effect"] == at("chime") and r["channel_mask"] == 2
               and r["track"] == at("test") and r["requests"] == [
                   dict(source="object", effect=at("chime"), accepted=True),
                   dict(source="arrival", effect=at("denied"), accepted=False),
                   dict(source="departure", effect=at("confirm"), accepted=False)]
               for r in report["events"])
    steps = [dict(frames=8, expect=dict(audio_track=at("test"), audio_effect=0))]
    def walk(cells, column):
        for _ in range(cells):
            steps.extend([dict(frames=4, buttons=["right"]), dict(frames=4)])
        steps.append(dict(frames=2, expect=dict(column=column)))
    def door(dest):
        walk(15 if len(steps) == 1 else 11, 17)
        steps.extend([dict(frames=4, buttons=["a"]), dict(frames=38,
            expect=dict(room_id=dest, audio_source=1-dest, audio_track=at("test"), audio_event=2,
                        audio_requests=7 if dest else 1, audio_effect=at("chime" if dest else "confirm")))])
    def cell(event, power, sound, song):
        walk(4, 6)
        steps.extend([dict(frames=5, buttons=["a"], screenshot=event),
                      dict(frames=28, buttons=["a"], screenshot=event+"Held",
                           expect=dict(audio_event={"locked":7,"dock":4,"intake":6}[event],
                                       power=power, audio_track=at(song), audio_effect=at(sound))),
                      dict(frames=6)])
    door(1)
    cell("locked", 0, "denied", "test")
    door(0)
    cell("dock", 1, "chime", "test")
    door(1)
    cell("intake", 3, "confirm", "online")
    steps.extend([dict(frames=4, buttons=["select"]), dict(frames=30),
                  dict(frames=4, buttons=["b"]), dict(frames=35, expect=dict(audio_track=at("online")))])
    walk(5, 7)
    for _ in range(2):
        steps.extend([dict(frames=4, buttons=["down"]), dict(frames=4)])
    steps.extend([dict(frames=80, expect=dict(hits=1, audio_source=1, audio_event=4,
                  audio_effect=at("hit"), audio_track=at("online"))),
                  dict(frames=4, buttons=["start"]), dict(frames=35, expect=dict(room_id=0, audio_track=at("test")))])
    route = game / "tests/audio.json"
    route.write_text(json.dumps(steps))
    run("test", "tests/audio.json", "--compare")
    out = game / "target/tests/audio"
    def shot(name):
        return read_inspection((out / (name + ".png")).read_bytes())["state"]
    for name in ("locked", "dock", "intake"):
        initial, held = shot(name), shot(name+"Held")
        assert initial["audio_update"] == held["audio_update"]
        assert initial["audio_tick"] == held["audio_tick"]
    stats = json.loads((out/"stats.json").read_bytes())["audio"]
    assert stats["peak"] > 0 and stats["channel_mask"] == 15
    world.write_bytes(before[0])
    audio.write_bytes(before[1])
    route.unlink()
