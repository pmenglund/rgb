"""Draw RGB Arcade's background and title. The linked game table supplies labels."""

from struct import pack


def draw(output, font):
    # Each palette has a common midnight background. Use the fourth shade for
    # text, a second ink for the title's offset shadow and the third for trim.
    def color(rgb):
        return sum((int(rgb[i : i + 2], 16) >> 3) << (i // 2 * 5) for i in (0, 2, 4))

    inks = ("f0f8ff", "ff617d", "5af8b7", "69beff", "ffca54", "98abda")
    colors = b"".join(pack("<4H", *map(color, ("101830", "384678", "6679ac", ink))) for ink in inks)
    tiles = bytearray(128 * 16)
    grid = bytearray(32 * 18)
    attrs = bytearray(32 * 18)

    def tile(index, pixels):
        for y, row in enumerate(pixels):
            for bit in range(2):
                tiles[index * 16 + 2 * y + bit] = sum(
                    ((v >> bit) & 1) << (7 - x) for x, v in enumerate(row)
                )

    def put(x, y, ident, palette):
        grid[32 * y + x] = ident
        attrs[32 * y + x] = palette

    def text(x, y, value, ink):
        for i, c in enumerate(value):
            put(x + i, y, ord(c), ink)

    for char, bitmap in font.items():
        tile(
            ord(char),
            [
                [3 if (row << 2) & (128 >> x) else 0 for x in range(8)]
                for row in bytes.fromhex(bitmap)
            ],
        )
    tile(
        1,
        [
            [3 if 1 <= x <= 6 - abs(3 - y) and abs(3 - y) < 4 else 0 for x in range(8)]
            for y in range(8)
        ],
    )
    tile(2, [[1] * 8 if y == 3 else [0] * 8 for y in range(8)])
    tile(3, [[3 if x == 3 or y == 3 else 0 for x in range(8)] for y in range(8)])
    for y in (4, 11):
        for x in range(1, 19):
            put(x, y, 3 if x in (1, 18) else 2, 3)
    pixels = [[0] * 144 for _ in range(16)]
    for i, char in enumerate("RGB ARCADE"):
        # Double-size glyphs on tile boundaries. Keep a one-pixel shadow.
        for offset, ink in ((1, 1), (0, 3)):
            for y, row in enumerate(bytes.fromhex(font[char])):
                for x in range(5):
                    if row & (16 >> x):
                        for dy in range(2):
                            for dx in range(2):
                                pixels[offset + 2 * y + dy][
                                    (3 + 16 * i if i < 3 else 6 + 14 * i) + offset + 2 * x + dx
                                ] = ink
    for j in range(36):
        px, py = j % 18, j // 18
        tiles.extend(bytes(16))
        tile(128 + j, [row[8 * px : 8 * px + 8] for row in pixels[8 * py : 8 * py + 8]])
        put(1 + px, 2 + py, 128 + j, 1 + px // 2 if px < 6 else 0)
    for y in (6, 8, 10):
        put(1, y, 0, 4)
    text(2, 13, "UP/DOWN", 3)
    text(11, 13, "CHOOSE", 0)
    text(2, 14, "A/START", 2)
    text(11, 14, "PLAY", 0)
    text(1, 15, "HOLD SELECT/START", 5)
    text(1, 16, "RELEASE FOR MENU", 5)
    for name, data in [("colors", colors), ("map", grid), ("attrs", attrs), ("tiles", tiles)]:
        (output / f"{name}.bin").write_bytes(data)
