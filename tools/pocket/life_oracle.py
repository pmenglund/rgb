"""Independent B3/S23 evolution of the centered Gosper gun on a 48 by 36 torus."""
from collections import Counter
from hashlib import sha256

# Initial live coordinates, relative to the gun's top left. The viewport
# leaves four columns off screen on either side. See RP09 sources.json.
SEED = ((24,), (22, 24), (12, 13, 20, 21, 34, 35), (11, 15, 20, 21, 34, 35),
        (0, 1, 10, 16, 20, 21), (0, 1, 10, 14, 16, 17, 22, 24),
        (10, 16, 24), (11, 15), (12, 13))
PALETTE = (bytes(3), bytes((255, 66, 66)), bytes((255, 231, 66)), bytes((99, 231, 99)))


def generations():
    cells = {(x+6, y+13): 1 for y, row in enumerate(SEED) for x in row}
    images = {"empty": sha256(bytes(160 * 144 * 3)).hexdigest()}
    for generation in range(4):
        pixels = b"".join(PALETTE[cells.get((x//4+4, y//4), 0)]
                          for y in range(144) for x in range(160))
        images[generation] = sha256(pixels).hexdigest()
        counts = Counter(((x+dx) % 48, (y+dy) % 36) for x, y in cells
                         for dx in (-1, 0, 1) for dy in (-1, 0, 1) if dx or dy)
        cells = {pos: min(3, cells.get(pos, 0)+1) for pos, n in counts.items()
                 if n == 3 or (n == 2 and pos in cells)}
    return images
