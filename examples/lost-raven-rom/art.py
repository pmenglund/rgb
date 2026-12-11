"""Original indexed art for The Lost Raven. No image files or art tools required.

Scenery uses an 8×8 background grid. Objects use bank 1 and 8×16 mode.
Color zero is transparent only for objects. All patterns are native GB 2bpp.
"""

from struct import pack


def _colors(rows):
    colors = bytearray()
    for row in rows:
        for rgb in row.split():
            r, g, b = bytes.fromhex(rgb)
            colors.extend(pack("<H", (r >> 3) | (g >> 3) << 5 | (b >> 3) << 10))
    assert len(colors) == 64
    return bytes(colors)


def _pattern(rows):
    data = bytearray()
    for row in rows:
        assert len(row) == 8
        for bit in (0, 1):
            data.append(sum(((pixel >> bit) & 1) << (7 - x) for x, pixel in enumerate(row)))
    return bytes(data)


# The three inks on each object are the outline, the main color and a highlight.
_OBJ = (
    "000000 211531 EF4829 FFE4A8",  # Viking
    "000000 110F29 485196 A9EDF8",  # Huginn
    "000000 20245D 28CCEF EBFFFF",  # spirits, magic, ice
    "000000 281A47 8F4999 FF996B",  # guardian
    "000000 5A233E F39B24 FFFFF2",  # gold
    "000000 293052 99C2E7 F8FFFF",  # Muninn
    "000000 9A2040 FF6C1F FFFF91",  # fire
    "000000 350F34 FF3752 FFF2CF",  # health
)


def sprites():
    """Return a 4 KiB tile bank and its object palettes, in hardware order."""
    bank = bytearray(4096)

    def draw(tile, *shape):
        width = len(shape[0])
        assert width in (8, 16) and len(shape) == 16
        assert all(len(row) == width for row in shape), (tile, shape)
        for left in range(0, width, 8):
            rows = [bytes(int(c) if c != "." else 0 for c in row[left:left+8]) for row in shape]
            offset = tile * 16 + left * 4
            bank[offset:offset+32] = _pattern(rows)

    helmet = (
        ".......1111.....",
        "......133331....",
        ".....13313331...",
        ".....13113331...",
        "....1111111111..",
        "....121331331...",
        "....1213313331..",
        "...1221222221...",
    )
    draw(0, *helmet,
         "..12221223221...", ".12222122221....", ".122121111131...",
         "1222121322131...", "111112111111....", "....121..121....",
         "...1131..1311...", "...1111..1111...")
    draw(4, *helmet,
         ".112221223221...", "122222112221....", "1112213111131...",
         "...1111322111...", "..1211211111....", "..1311...121....",
         "...11.....1311..", "..........1111..")
    draw(8, *helmet,
         ".112221223221...", "122222112221131.", "11221131111111..",
         "..11.11322111...", "....121111221...", "....131..1131...",
         "....111...11....", "................")
    draw(12, *helmet,
         "11222112232211..", "12221311222131..", "1111113211111...",
         "...121112221....", "...131.11111....", "...111...131....",
         ".........111....", "................")

    # Both wing positions share the same beak and eye, so the head stays still.
    draw(16,
         "..11............", "..121...........", "...121.11.......",
         "...1221121......", "....1221221.....", "....122211111...",
         ".....121112131..", "...1111111111111", ".111122111111...",
         "111111122211....", "..11..11111.....", "......1..1......",
         "................", "................", "................",
         "................")
    draw(20,
         "................", "................", "................",
         "................", "................", "........11111...",
         ".....111112131..", "...1111111111111", ".111122111111...",
         "111111122211....", "..111121111.....", "....122211......",
         "...122111.......", "...121.1........", "..11............",
         "................")
    draw(24,
         "..........1.....", "......1..12.....", "......12121.....",
         ".....12221......", "....1223221.....", "...122333221....",
         "..12233333321...", "..12311331131...", "..12211331121...",
         "..12233333321...", "...122222221....", "....1122211.....",
         "......121..1....", "....1..1........", "................",
         "................")
    draw(28,
         "..11........11..", ".121........121.", ".12211111111221.",
         ".12223322333221.", "..121221122121..", "..121332233121..",
         ".12221111112221.", "1221222222221221", "1312112112112131",
         "1312112112112131", "1112111111112111", "..122122221221..",
         "..112211112211..", "..1211....1121..", ".13321....12331.",
         ".11111....11111.")
    draw(32,
         ".......11.......", "......1221......", ".....123321.....",
         "....12311321....", "...1231321321...", "..123113311321..",
         ".12311131311321.", ".13111133111131.", ".13111331111131.",
         ".12313131111321.", "..123113111321..", "...1231311321...",
         "....12311321....", ".....123321.....", "......1221......",
         ".......11.......")
    draw(36,
         "................", "..........2.....", ".....2...23.....",
         "..........2..2..", "....2222211.....", "......123321....",
         ".222212333321...", "....1233333321..", "..22212333321...",
         ".....1123321....", "...22...211.....", "...........2....",
         "......2.........", "................", "................",
         "................")
    draw(40,
         "...1............", "...11...........", "...131..........",
         "...1331.1.......", "....133121......", "....133321111...",
         ".....133123131..", "...1113323332111", ".113332233331...",
         "113322133321....", ".11...12221.....", "......1..1......",
         "................", "................", "................",
         "................")
    draw(44,
         ".......33.......", "...2...33...2...", "....3..33..3....",
         ".....3.33.3.....", "......2332......", ".....323323.....",
         "....32233223....", "...3322332233...", "....32233223....",
         ".....323323.....", "......2332......", ".......33.......",
         "..2....33....2..", ".......33.......", "................",
         "................")
    draw(48,
         ".......2........", "......22...2....", "......12..2.....",
         ".....1221.......", "...2.12221..1...", "...1122321.21...",
         "...1222332121...", "...1233332221...", "..122333332221..",
         "..123333333221..", "..123333333321..", "...1233333321...",
         "....12233221....", ".....111111.....", "................",
         "................")
    draw(52,
         "............111.", "..........11331.", "........1133321.",
         ".......13333321.", "......13333321..", ".....13332111...",
         ".....13323321...", "....13223321....", "...13223311.....",
         "...122311.......", "..12221.........", "..1211..........",
         ".121............", ".11.............", "................",
         "................")

    def icon(tile, *rows):
        draw(tile, *rows, *(["........"] * (16 - len(rows))))

    icon(56, ".11..11.", "12211221", "13222221", "12222221",
         ".122221.", "..1221..", "...11...")
    icon(58, ".11..11.", "13311331", "13.33.31", "13....31",
         ".13..31.", "..1331..", "...11...")
    icon(60, "...11...", "..1231..", ".123231.", "12322231",
         "13222321", ".132321.", "..1321..", "...11...")
    icon(62, "...11...", "..1331..", ".13..31.", "13....31",
         "13....31", ".13..31.", "..1331..", "...11...")
    icon(64, "...11...", "..1331..", ".133131.", ".133131.",
         "11111111", ".123131.", ".122221.", "..1111..")
    icon(66, "....2...", "...232..", "..23332.", ".233332.",
         "..2332..", "...32...", "...2....")
    icon(68, "...11...", "..1331..", ".133331.", "13333331",
         "11133111", "..1331..", "..1331..", "..1111..")

    return bytes(bank), _colors(_OBJ)


# Each row describes four RGB888 swatches. The encoder quantizes only at export.
# Sky / distant shapes / middle distance / pit / ledges / landmark / accent.
_BG = (
    (
        "4081BF 76B9DC AADDF0 FFF5C2",
        "AADDF0 84B8D7 5D85B9 E8FDFF",
        "84B8D7 4887AC 305284 C3E6EE",
        "195481 22799A 49AABE A4ECE7",
        "152641 254674 4BB7C0 E7FFFF",
        "93C5E2 31304D C64029 FFD078",
        "241D37 74443D C97942 FFC978",
    ),
    (
        "181B45 322866 60529B A8D9F6",
        "60529B 48428B 292958 8274C4",
        "48428B 322661 21183F 927FDB",
        "151331 281648 473171 865CB4",
        "1B123D 503281 338FD6 8BFEFF",
        "48428B 211B4A 9180BD F4D4CF",
        "162147 394CAA 5184E0 9FEBFF",
    ),
    (
        "725698 C58293 FFC68B FFF4C5",
        "FFC68B ECA380 B87091 FFEBC2",
        "ECA380 B66889 694978 FFE1A2",
        "955E90 D68597 FDB49A FFF2CE",
        "321E54 784580 E98B57 FFE895",
        "F0A07D 512F67 CB6651 FFF6AA",
        "372051 C84576 F7A74B 6AF3EA",
    ),
)


class _Canvas:
    """The pixel buffer stores two-bit shades. A second grid selects their inks."""

    def __init__(self):
        self.pixels = [bytearray(256) for _ in range(144)]
        self.attrs = bytearray(32 * 18)

    def pixel(self, x, y, shade):
        if 0 <= x < 256 and 0 <= y < 144:
            self.pixels[y][x] = shade

    def line(self, left, y, width, shade):
        if 0 <= y < 144 and width > 0:
            lo, hi = max(0, left), min(256, left + width)
            if lo < hi:
                self.pixels[y][lo:hi] = bytes([shade]) * (hi - lo)

    def stamp(self, x, y, shape):
        for dy, row in enumerate(shape):
            for dx, c in enumerate(row):
                if c != ".":
                    self.pixel(x + dx, y + dy, int(c))

    def palette(self, x, y, width, height, ink):
        for yy in range(y, y + height):
            for xx in range(x, x + width):
                if 0 <= xx < 32 and 0 <= yy < 18:
                    self.attrs[yy * 32 + xx] = ink

    def landmark(self, realm, paint, *args, palette=5):
        # Small tiles around a silhouette still contain landscape. Repaint
        # only those tiles with the landmark inks and keep the edges intact.
        overlay = _Canvas()
        overlay.pixels = [bytearray([4]) * 256 for _ in range(144)]
        paint(overlay, *args)
        colors = [[bytes.fromhex(c) for c in p.split()] for p in _BG[realm]]
        lookup = []
        for src in colors:
            def nearest(rgb):
                return min(range(4), key=lambda i: sum(
                    (a - b) ** 2 for a, b in zip(rgb, colors[palette][i])))
            lookup.append([nearest(rgb) for rgb in src])
        for ty in range(18):
            rows = overlay.pixels[ty * 8:ty * 8 + 8]
            for tx in range(32):
                left = tx * 8
                if all(row[left:left + 8].count(4) == 8 for row in rows):
                    continue
                ink = self.attrs[ty * 32 + tx]
                self.palette(tx, ty, 1, 1, palette)
                for dy, row in enumerate(rows):
                    dest = self.pixels[ty * 8 + dy]
                    for x in range(left, left + 8):
                        dest[x] = lookup[ink][dest[x]] if row[x] == 4 else row[x]

    def encode(self, colors):
        tiles = {}
        tilemap = bytearray()
        for y in range(0, 144, 8):
            for x in range(0, 256, 8):
                raw = _pattern(row[x:x+8] for row in self.pixels[y:y+8])
                tilemap.append(tiles.setdefault(raw, len(tiles)))
        if len(tiles) > 208:
            raise ValueError(f"landscape needs {len(tiles)} tiles, budget is 208")
        bank = b"".join(tiles).ljust(4096, b"\0")
        return bank, bytes(tilemap), bytes(self.attrs), _colors((*colors, "000000 " * 4))


def _sky(c, room, moon):
    # Closely spaced bands of broken color keep the sky soft at native size.
    for y in range(24, 48):
        c.line(0, y, 256, 1)
    for y in range(48, 96):
        c.line(0, y, 256, 2)
    for x in range(0, 256, 8):
        c.line(x, 21, 5, 1)
        c.line(x + 2, 23, 6, 1)
        c.line(x, 44, 3, 2)
        c.line(x + 1, 46, 6, 2)
        c.line(x + 3, 47, 5, 2)
    for i in range(16):
        x = (i * 101 + room * 27) % 256
        y = 3 + (i * 17 + room * 7) % 37
        if i % 5:
            c.pixel(x, y, 3)
        else:
            c.stamp(x, y, (".3.", "333", ".3."))
    for i, r in enumerate((3, 6, 7, 8, 9, 10, 10, 11, 11, 11, 11, 11, 11, 11, 11, 10, 10, 9, 8, 7, 6, 3)):
        c.line(moon - r, 21 + i, r * 2, 3)
    for i in range(5):
        x = ((i * 79 + room * 13) % 272) - 26
        y = 27 + (i * 5) % 15
        c.line(x + 12, y, 9, 2)
        c.line(x + 8, y + 1, 17, 2)
        c.line(x + 2, y + 2, 29, 2)
        c.line(x + 26, y + 2, 11, 2)
        c.line(x - 6, y + 4, 18, 2)


def _peaks(c, room, realm):
    # Snow-capped peaks on the far shore, cave spires or sunlit cloud peaks.
    c.palette(0, 6, 32, 5, 1)
    for y in range(48, 88):
        c.line(0, y, 256, 0)
    for x in range(256):
        u = (x + room * 16) % 128
        d = abs(u % 64 - 32)
        top = 49 + d * 3 // 4 + (8 if u >= 64 else 0)
        shadow = u % 64 > 32
        if realm == 1:
            top = 48 + min(34, d * 2)
        for y in range(top, 88):
            snow = y < top + 4 + x // 4 % 3 and y < 71
            shade = (1 if shadow else 3) if snow else (2 if shadow else 1)
            if shadow and (x + y // 2) % 12 < 2 and y > top + 9:
                shade = 1
            if realm == 0 and not shadow and (x - y // 2) % 16 < 3 and y < top + 13:
                shade = 3
            c.pixel(x, y, shade)
    c.palette(0, 11, 32, 3, 2)
    for y in range(88, 112):
        c.line(0, y, 256, 0 if y < 94 else 1)
    for x in range(0, 256, 8):
        if realm == 0:
            c.stamp(x, 88 + x // 8 % 3 * 2, (
                "...1....", "...1....", "..311...", "..111...",
                ".31111..", "..111...", ".11111..", "1111111.",
            ))
        for i in range(8):
            height = 101 + (x // 8 % 4) - min(i, 7 - i) * (2 if realm == 1 else 1)
            for y in range(height, 112):
                c.pixel(x + i, y, 2)
    c.palette(0, 14, 32, 4, 3)
    for y in range(112, 144):
        c.line(0, y, 256, max(0, 2 - (y - 112) // 10))
    for x in range(0, 256, 16):
        c.line(x, 112, 12, 3)
        c.line(x + 5, 116, 7, 3)
        c.line(x + 2, 121, 5, 1)
        c.line(x + 6, 125, 8, 2)
        c.line(x, 133, 5, 1)
        c.line(x + 9, 138, 4, 1)


def _platform(c, realm, room, x, y, width, wood):
    # The light top edge always coincides with the collision plane. The ragged
    # underside is at most one tile tall, so the route below stays visible.
    for i in range(width):
        px, py = (x + i) * 8, y * 8
        c.palette(x + i, y, 1, 1, 6 if wood else 4)
        if wood:
            pattern = (
                "33333333", "22222221", "21222221", "11111110",
                "01111110", "02222210", "01000110", "00000000",
            )
        elif realm == 2:
            pattern = (
                "33333333", "22222222", "11111111", "10022001",
                "01233210", "10122101", "01011010", "00100100",
            )
        else:
            pattern = (
                "33333333", "33333333", "23233332", "12223221",
                "01212110", "00111000", "00100000", "00000000",
            )
        c.stamp(px, py, pattern)
        if realm == 2 and not wood:
            c.palette(x + i, y, 1, 1, 6 if (i + room) % 4 < 2 else 4)
        if i == 0:
            c.line(px, py + 1, 1, 2)
            c.line(px, py + 2, 1, 1)
            c.line(px, py + 3, 1, 0)
        if i == width - 1:
            c.line(px + 7, py + 1, 1, 2)
            c.line(px + 7, py + 2, 1, 1)
            c.line(px + 7, py + 3, 1, 0)


def _ship(c, cx):
    # A clinker hull with a carved stem and a square, wind-filled striped sail.
    # The mast leans forward one pixel per eight rows.
    for y in range(53, 106):
        x = cx - (105 - y) // 8
        c.line(x, y, 2, 1)
        c.pixel(x + 2, y, 3)
    for y in range(5):
        c.line(cx - 6, 53 + y, 13 - y * 2, 2)
    c.line(cx - 25, 61, 42, 1)
    for i in range(33):
        x = cx - 23 + (i - 16) ** 2 // 34
        w = 36 + min(i, 32 - i) // 4
        c.line(x - 1, 62 + i, w + 2, 1)
        for j in range(w):
            if i < 31 + (j % 8 > 2):
                c.pixel(x + j, 62 + i, 2 if j // 8 % 2 == 0 else 3)
        c.pixel(x, 62 + i, 3)
    for y in range(30):
        c.pixel(cx - 25 - y // 3, 62 + y, 1)
        c.pixel(cx + 17 + y // 2, 62 + y, 1)
    c.stamp(cx + 28, 85, (
        ".....11111...", "....1333311..", "....11311331.",
        ".....12333331", "......131111.", ".....131.....",
        ".....131.....", "....1321.....", "...1321......",
        "..1321.......", ".1321........", "1321.........",
    ))
    c.stamp(cx - 39, 89, (
        ".1111....", "133331...", "131131...", "13111....",
        "131......", ".131.....", "..131....", "...131...",
        "....131..", ".....131.", "......131",
    ))
    for yy in range(15):
        r = 34 - yy * 4 // 5
        c.line(cx - r, 97 + yy, 2 * r, 3 if yy == 0 else 1)
        if yy in (2, 10, 12):
            c.line(cx - r + 2, 97 + yy, 2 * r - 4, 2)
    for pos in range(-24, 25, 8):
        c.stamp(cx + pos - 3, 98, (
            "..111..", ".13331.", "1322231", "1321231",
            "1322231", ".13331.", "..111..",
        ))


def _cave(c, room):
    # Stalactites frame the distant opening. The floor repeats a mirrored
    # crystal motif, with an irregular gap between the two layers.
    for x in range(256):
        u = (x + room * 8) % 64
        depth = max(0, 28 - 3 * abs(u - 12), 18 - 5 * abs(u - 25),
                    36 - 2 * abs(u - 47))
        for y in range(depth):
            c.pixel(x, y, 0 if y < depth - 5 else (1 if y < depth - 2 else 2))
    for x in range(0, 256, 32):
        c.stamp(x + 9, 110, (
            "....3...........", "...313...3......", "...313..13......",
            "..32133123....3.", "..32133213...32.", ".3321321123.321.",
            ".23213211223211.", ".13213211232111.", ".12212211221111.",
            "1122122112211111", "1112112112111111", "1111111111111111",
        ))


def _giant(c):
    # The profile of the sleeping jötunn fills the cavern. A closed eyelid,
    # a nose and a long moustache are visible even from the far ledge.
    portrait = (
        ".........................3....................",
        "........33..............33....................",
        "........333...........3333....................",
        "........333333333333333333....................",
        ".......3322222222222222222....................",
        "......332333322222222233332...................",
        ".....33233322222222222223332..................",
        "....3323332222222222222222332.................",
        "...332333222222222222222222332................",
        "..33233322222222222222222222332...............",
        "..32222222222222222222222222232...............",
        ".3333333333333333333333333333333..............",
        ".2222122222122222122222122222122..............",
        "111111111111111111111111111111111.............",
        "..2222211111111111223333333322................",
        ".22222112222222221222222222222................",
        ".222211223332222221111111111122...............",
        "22221122322222222222211111222232..............",
        "222211223222222222222222222222332.............",
        "2222112222222222212222222222222332............",
        "22221122222222221112222222111222332...........",
        "22221112222222111111222221111111112...........",
        "22221111111111133333333333222211..............",
        "222211111111333332222222233333221.............",
        "22221111113333222211111111222333321...........",
        "2222111133332221112222221111222233321.........",
        "22221133332211111222222222111111112221........",
        "2222133221111113333333333331111...............",
        "2221111111111333222222222222211...............",
        "221111221111332222222222222211................",
        "21111221111332212222122221211.................",
        "2111221111332212222122221211..................",
        "111221111132212222122221211...................",
        "11221111132212222122221211....................",
        "1221111132212222122221211.....................",
        "211111132212222122221211......................",
        "11111132212222122221211.......................",
        "1111132212222122221211........................",
        "111132212222122221211.........................",
        "11132212222122221211..........................",
    )
    for dy, row in enumerate(portrait):
        for dx, shade in enumerate(row):
            if shade != ".":
                for y in (32 + dy * 2, 33 + dy * 2):
                    c.line(64 + dx * 2, y, 2, int(shade))


def _clouds(c):
    for x in range(-32, 288, 32):
        for y, off, colors in ((84, 0, (3, 0)), (97, 12, (3, 0)), (117, 6, (3, 2)), (131, 20, (2, 1))):
            for i, radius in enumerate((4, 6, 7, 8, 8, 9, 9, 10)):
                cx = x + off
                c.line(cx - radius, y + i, 2 * radius, colors[0])
                c.line(cx + 7 - radius, y + i + 3, 2 * radius, colors[0])
                c.line(cx + 16 - radius, y + i + 4, 2 * radius, colors[0])
            for i in range(3):
                c.line(x + off - 8, y + 9 + i, 32, colors[1])


def _hall(c, center, floor, grand):
    for index in (-2, -1, 1, 2, 0):
        x = center + index * 14
        height = (55, 40, 29)[abs(index)] if grand else (33, 26, 18)[abs(index)]
        y = floor - height
        for i in range(height):
            if i < 3:
                c.line(x, y+i, 1, 3)
            elif i < 14:
                r = (i - 2) * 2 // 3
                c.line(x - r, y + i, 2 * r, 2)
                c.line(x - r, y + i, r, 3)
                c.pixel(x + r, y + i, 1)
            else:
                c.line(x - 6, y + i, 13, 1)
                c.line(x - 5, y + i, 2, 3)
                c.line(x + 4, y + i, 1, 2)
                if i < height - 3 and i % 8 < 5:
                    c.line(x - 1, y + i, 2, 3)
        c.line(x - 9, y + 14, 18, 3)
        c.line(x - 8, y + 15, 16, 1)
        c.line(x - 7, floor - 3, 14, 2)
        c.line(x - 7, floor - 2, 14, 3)
    if grand:
        for i in range(21):
            w = min(8, i + 3)
            c.line(center - w, floor - 21 + i, 2 * w, 3)
            c.line(center - w + 2, floor - 21 + i, 2 * w - 4, 1)


def _waterfall(c):
    for y in range(48, 144):
        x = 100
        c.line(x, y, 32, 2)
        for n in (0, 3, 7, 14, 19, 23, 30):
            if (y + n * 7) % 16 < 12:
                c.line(x + n, y, 1 if n % 2 else 2, 3)
        if y > 130:
            c.line(x - 7 + y % 4, y, 46 - y % 4, 3 if y % 3 == 0 else 2)


def _stone(c, x, y):
    c.stamp(x, y, (
        ".....11111......", "...112223311....", "..12233333331...",
        ".123311111231...", ".123122222131...", ".123133333131...",
        ".123133133131...", ".123133113131...", ".123133131131...",
        ".123133113131...", ".123133133131...", ".123131133131...",
        ".123113133131...", ".123131133131...", ".123133133131...",
        ".123133133131...", ".123133333131...", ".123122222131...",
        ".123311111231...", ".122233333221...", "111111111111111.",
        "122333333333321.", "122222222222221.", "111111111111111.",
    ))


def _beacon(c, x, y):
    for i in range(28):
        half = 5 + i // 5
        c.line(x - half, y + i, half * 2, 1)
        c.line(x - half + 1, y + i, 3, 2)
        if i % 6 == 0:
            c.line(x - half, y + i, half * 2, 3)
        if i < 4:
            c.line(x - 12 + i, y + i, 24 - 2 * i, 2 if i == 1 else 1)
    for dx in (-12, 10):
        c.line(x + dx, y - 2, 2, 3)
        c.line(x + dx, y - 1, 2, 2)


def _crystals(c, center, floor):
    for offset, height in ((-15, 19), (13, 23), (-7, 25), (5, 19), (0, 27)):
        x = center + offset
        for i in range(height):
            r = min(i // 2 + 1, 6)
            y = floor - height + i
            c.line(x - r, y, r * 2, 0)
            c.line(x - r + 1, y, r - 1, 2)
            c.line(x, y, r - 1, 1)
            c.pixel(x - 1, y, 3)
            if i < 10:
                c.pixel(x - r, y, 3)
    for y in range(4):
        c.line(center - 22 - y, floor - 4 + y, 44 + 2 * y, 3 - y)


def _odin(c):
    # One bright eye beneath the circlet. Save the space on either side of
    # the white beard for the two ravens, which fly in as hardware objects.
    king = (
        "..........22..........",
        ".....3....23....3.....",
        ".....23..2332..32.....",
        ".....233233332332.....",
        ".....222222222222.....",
        ".....202222222202.....",
        ".....203333333302.....",
        ".....003000300030.....",
        ".....030030200003.....",
        ".....030000220203.....",
        ".....033003333033.....",
        "....003333000333300...",
        "...02203333333330220..",
        "..0232203333333022320.",
        ".022222033333330222220",
        ".012110033333330011210",
        ".011112033333302111110",
        ".011112003333002111110",
        ".001112203333022111000",
        ".022111203333021112220",
        ".033011220330221110330",
        ".022001122002211100220",
        ".000022111221112220000",
        "..001112222222211110..",
        "..011111110011111110..",
        "..011112210012211110..",
        ".00111111000011111100.",
        ".02222222000022222220.",
        ".00000000000000000000.",
    )
    for dy, row in enumerate(king):
        for dx, shade in enumerate(row):
            if shade != ".":
                for y in (42 + dy * 2, 43 + dy * 2):
                    c.line(58 + dx * 2, y, 2, int(shade))


def _ending(c, realm):
    # The upper five and lower four rows carry story text. Limit the scene to
    # the visible 20 columns so text cards spend their detail on the focal art.
    for y in range(144):
        c.line(160, y, 96, 0)
    colors = list(_BG[realm])
    if realm == 0:
        c.landmark(0, _beacon, 86, 76)
        for y in range(8):
            x = 56 - y * 3
            c.line(x, 104 + y, 172 - 2 * x, 3 if y < 2 else 1)
        for dx, dy in ((-14, -12), (0, -20), (14, -12), (21, -4), (-19, -2)):
            c.stamp(85 + dx, 72 + dy, (".3.", "333", ".3."))
    elif realm == 1:
        c.landmark(1, _crystals, 80, 106, palette=6)
    else:
        for x in (28, 132):
            c.landmark(2, _hall, x, 100, False)
        c.landmark(2, _odin, palette=6)
        colors[6] = "291939 375DA4 FFBC51 FFFFF1"
        c.palette(5, 13, 10, 1, 5)
        for i in range(8):
            c.line(40, 104 + i, 80, 3 if i % 3 == 0 else 1)
        for i in range(4):
            c.line(45, 100 + i, 70, 3 if i == 0 else 2)
    return colors


# As the party climbs, the fjord darkens and then dawn reaches the summit.
# Keep the interactive surface colors stable when the distance changes.
_LIGHT = (
    (
        ("5179AD 94A4D3 D9DEF8 FFFAD1", "D9DEF8 A1ABD5 7960AA F8F7FF",
         "A1ABD5 655394 41306F D1D6FF", "24315E 42488C 7063AA CBA9EF"),
        ("243769 265280 58A1AA E2FFE7", "58A1AA 4082A4 345181 8BD8D3",
         "4082A4 29456D 18294D AEF3EB", "0D1A3D 163056 28568A 5FBECD"),
        ("5A5095 B979AB F0AC98 FFF6B7", "F0AC98 C48DAF 756099 FFDBBA",
         "C48DAF 795681 483965 FFD5A6", "352358 68457B AF698A F8AB96"),
    ),
    (
        ("14133B 302658 5D3D87 FFD5E7", "5D3D87 41316A 271C4B A955B5",
         "41316A 2D1D45 1F113C 814EAD", "120C22 231238 5D2869 B35299"),
        ("091C39 153863 285884 A9ECFF", "285884 164476 0F335D 6E98DA",
         "164476 102E55 09264D 7398D0", "071028 0F2042 16365D 2966A5"),
        ("141442 2A3567 51599F D0E8FF", "51599F 42408B 222A5B A6ACF9",
         "42408B 282252 1D1844 918DE3", "0E1535 1B2353 384E91 597AD0"),
    ),
    (
        ("8E4F8D DB798D FFB58B FFF3B5", "FFB58B E98D7A A65079 FFE197",
         "E98D7A AB456C 6C3159 FFC287", "994578 D66473 FC9383 FFDBAA"),
        ("503D8E 8A61AA ED9BA5 FFEABB", "ED9BA5 C379A3 7A4A93 FFDFB7",
         "C379A3 A25892 693876 FFD5B5", "633678 9A5897 DA86A5 FFC5BD"),
        ("63549B BC89AF FFCCA4 FFFFF0", "FFCCA4 E6A996 B26D8F FFEEC6",
         "E6A996 B56C91 84517D FFF1BB", "9B6697 D19098 FFC0A4 FFF6CD"),
    ),
)


def _forest(c, x):
    # Overlapping snow-laden firs interrupt the far shoreline.
    for dx, height in ((0, 15), (12, 22), (22, 15), (33, 19), (42, 13)):
        for i in range(height):
            w = (i + i % 5) // 3
            y = 106 - height + i
            c.line(x + dx - w, y, 2 * w + 1, 2)
            if i % 5 in (0, 1):
                c.line(x + dx - w, y, max(1, w), 3)


def _aurora(c):
    for x in range(256):
        wave = abs(x % 64 - 32)
        height = 31 - wave * wave * (48 - wave) // 1024
        for y in range(height - 12, height):
            if y >= height - 3 or (x + 2 * y) % 4 < 2:
                c.pixel(x, y, 2 if y > height - 5 else 1)


def _bridge(c, room):
    # Distant arches follow the line of the broken Bifröst platforms.
    for x in range(256):
        d = abs((x + room * 8) % 64 - 32)
        y = 69 + d * d // 64
        c.pixel(x, y, 3)
        c.pixel(x, y + 1, 3)
        c.pixel(x, y + 2, 1)
        c.pixel(x, y + 3, 2)
        if d >= 29:
            for yy in range(y + 4, 102):
                c.pixel(x, yy, 2 if d < 31 else 3)


def scene(realm, room, ledges, landmark):
    """Pack a scrolling 32×18 scene. All ledge coordinates are in 8 px tiles."""
    c = _Canvas()
    moon = 56 + room * 57 % 144
    if landmark in ("title", "start", "ending"):
        moon = 137 if landmark == "title" else 110
    _sky(c, room, moon)
    _peaks(c, room, realm)
    if landmark == "ending":
        return c.encode(_ending(c, realm))
    if realm == 0:
        if 8 <= room < 12 and landmark not in ("start", "title"):
            _aurora(c)
        if room not in (0, 3, 11) and landmark not in ("start", "title"):
            _forest(c, 12 + room * 56 % 168)
        if landmark in ("start", "title"):
            cx = 80 if landmark == "title" else 112
            c.landmark(realm, _ship, cx)
        elif landmark == "secret":
            _waterfall(c)
        elif landmark == "goal":
            c.landmark(realm, _beacon, 212, 52)
    elif realm == 1:
        _cave(c, room)
        if landmark == "gust":
            c.landmark(realm, _giant)
        elif landmark == "secret":
            c.landmark(realm, _crystals, 116, 108, palette=6)
        elif landmark == "goal":
            c.landmark(realm, _crystals, 212, 80, palette=6)
    else:
        _clouds(c)
        if landmark == "goal":
            c.landmark(realm, _hall, 212, 80, True)
        elif room % 3 == 0:
            _bridge(c, room)
        elif room % 3 == 1:
            _hall(c, 56 + room * 57 % 144, 100, False)
        else:
            _hall(c, 36 + room * 29 % 48, 93, False)
            _hall(c, 166 + room * 11 % 40, 93, False)
    if landmark == "checkpoint":
        c.landmark(realm, _stone, 40, 80)
    for x, y, width in ledges:
        _platform(c, realm, room, x, y, width, realm == 0 and landmark == "start" and x == 0)
    colors = _BG[realm]
    if room >= 4:
        colors = _LIGHT[realm][room // 4 - 1] + colors[4:]
    return c.encode(colors)
