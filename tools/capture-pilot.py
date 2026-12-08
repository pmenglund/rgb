"""Capture each P01 production frame at native resolution and build a slow-motion APNG."""
import hashlib
import json
import runpy
import struct
import sys
import zlib
from pathlib import Path

DEMO = runpy.run_path(str(Path(__file__).with_name("test-demo.py")))
JOURNAL = Path("docs/journal")
build, media = map(Path, sys.argv[1:])
media.mkdir(parents=True, exist_ok=True)
frames = media/"frames"
frames.mkdir(exist_ok=True)
gold = json.loads((JOURNAL/"P01/comparison.json").read_text())
expected = gold["production"]["rust"]
rom = build/"lantern-room.gb"
if hashlib.sha256(rom.read_bytes()).hexdigest() != expected["rom_sha256"]:
    raise ValueError("capture requires the P01 production Rust ROM")
DEMO["INPUT"]["boot"]["check_emulator"]()


class Capture:
    def arm(self, gb):
        self.frames = []

    def begin(self, gb):
        pass

    def end(self, gb):
        i = len(self.frames)
        pixels = gb.screen.ndarray[:, :, :3]
        digest = hashlib.sha256(pixels.tobytes()).hexdigest()
        if digest != gold["frames"][i]["pixels_sha256"]:
            raise ValueError("scanout differs from P01")
        path = frames/f"frame-{i:03d}.png"
        DEMO["INPUT"]["write_capture"](path, pixels[:, :, 0])
        self.frames.append(dict(index=i, file="frames/"+path.name, pixel_sha256=digest,
                                input_mask=gold["frames"][i]["pad"]))

    def finish(self, gb):
        pass


capture = Capture()
result = DEMO["replay"](rom, json.loads((build/"layout.json").read_text()), capture=media/"lit-lantern.png",
                         production=True, observer=capture)
if result.pop("frames") != [dict(row,state=None) for row in gold["frames"]] or result != expected:
    raise ValueError("captured game differs from the P01 replay")
if (media/"lit-lantern.png").read_bytes() != (JOURNAL/"P01/lit-lantern.png").read_bytes():
    raise ValueError("captured screenshot differs from P01")


def chunk(tag, data):
    return struct.pack(">I",len(data))+tag+data+struct.pack(">I",zlib.crc32(tag+data))


preview = bytearray(b"\x89PNG\r\n\x1a\n")
sequence = 0
for i, record in enumerate(capture.frames):
    png = (media/record["file"]).read_bytes()
    # write_capture produces exactly one 8-bit grayscale IDAT at native resolution.
    if png[12:16] != b"IHDR" or png[37:41] != b"IDAT":
        raise ValueError("unexpected capture PNG format")
    if i == 0:
        preview.extend(png[8:33])
        preview.extend(chunk(b"acTL",struct.pack(">II",len(capture.frames),0)))
    preview.extend(chunk(b"fcTL",struct.pack(">IIIIIHHBB",sequence,160,144,0,0,1,12,0,0)))
    sequence += 1
    data = png[41:41+int.from_bytes(png[33:37],"big")]
    if i == 0:
        preview.extend(chunk(b"IDAT",data))
    else:
        preview.extend(chunk(b"fdAT",struct.pack(">I",sequence)+data))
        sequence += 1
preview.extend(chunk(b"IEND",b""))
(media/"replay.png").write_bytes(preview)
(media/"frames.json").write_text(json.dumps(dict(rom_sha256=expected["rom_sha256"],size=[160,144],
    preview_frames_per_second=12,original_t_cycles_per_frame=70224,original_clock_hz=4194304,
    frames=capture.frames),indent=2)+"\n")
