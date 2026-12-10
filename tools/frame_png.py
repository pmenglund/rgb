"""Losslessly encode a Game Boy screen without an additional image dependency."""
import json
import struct
import zlib


def write_capture(path, pixels, inspection=None):
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    height, width = pixels.shape[:2]
    color = 0 if pixels.ndim == 2 else 2  # Grayscale or RGB, eight bits per channel.
    header = struct.pack(">IIBBBBB", width, height, 8, color, 0, 0, 0)
    rows = b"".join(b"\x00" + row.tobytes() for row in pixels)
    state = b"" if inspection is None else chunk(
        b"tEXt", b"rgb.inspect\0" + json.dumps(inspection, separators=(",", ":")).encode("ascii"))
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header)
                     + state + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))


def read_inspection(png):
    """Read the game metadata from the exact PNG that will be given to the caller."""
    offset = 8
    while offset + 12 <= len(png):
        size, kind = struct.unpack_from(">I4s", png, offset)
        data = png[offset + 8:offset + 8 + size]
        if kind == b"tEXt" and data.startswith(b"rgb.inspect\0"):
            return json.loads(data.split(b"\0", 1)[1])
        offset += size + 12
    return None
