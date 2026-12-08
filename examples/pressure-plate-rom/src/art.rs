// Original DMG artwork. Each digit gives one pixel's shade, from white to black.
const fn tile(rows: [&[u8; 8]; 8]) -> [u8; 16] {
    let mut bytes = [0; 16];
    let mut y = 0;
    while y < 8 {
        let mut x = 0;
        while x < 8 {
            let shade = rows[y][x] - b'0';
            bytes[2 * y] |= (shade & 1) << (7 - x);
            bytes[2 * y + 1] |= (shade >> 1) << (7 - x);
            x += 1;
        }
        y += 1;
    }
    bytes
}

pub static OBJECTS: [[u8; 16]; 4] = [
    // Barred gate and the same frame with the bars raised.
    tile([
        b"33333333",
        b"31111113",
        b"30300303",
        b"31311313",
        b"30300303",
        b"31311313",
        b"30300303",
        b"33333333",
    ]),
    tile([
        b"33333333",
        b"31111113",
        b"30000003",
        b"20000002",
        b"10000001",
        b"00000000",
        b"00000000",
        b"10000001",
    ]),
    // Raised and latched pressure plates.
    tile([
        b"00000000",
        b"02222220",
        b"23000032",
        b"23011032",
        b"23011032",
        b"23333332",
        b"02222220",
        b"00000000",
    ]),
    tile([
        b"00000000",
        b"00000000",
        b"02222220",
        b"02011020",
        b"02011020",
        b"02222220",
        b"00000000",
        b"00000000",
    ]),
];
