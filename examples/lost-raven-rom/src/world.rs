// Coordinates are in tiles, shared by the collision code and the art compiler.
// Every room has a safe two-way connection on row 13 at both edges.
pub type Ledge = (u8, u8, u8);
pub type Room = [Ledge; 6];

pub const LAST: u8 = 15;
pub const STONE: u8 = 8;
pub const SECRETS: [u8; 2] = [3, 11];

const fn path(a: Ledge, b: Ledge, c: Ledge, d: Ledge) -> Room {
    [(0, 13, 5), a, b, c, d, (27, 13, 5)]
}

// The upper route in a secret room crosses the lower route. Both loop back
// to the shore. Each realm rearranges the run-up to its two hidden shelves.
const SECRET: Room = path((6, 10, 4), (12, 6, 5), (13, 15, 6), (21, 11, 4));
const FALLS: Room = path((6, 15, 4), (12, 6, 5), (13, 12, 4), (21, 9, 4));
const GOAL: Room = [
    (0, 13, 5),
    (7, 11, 4),
    (13, 8, 3),
    (14, 15, 5),
    (20, 12, 3),
    (23, 10, 9),
];
const DOCK: Room = [
    (0, 13, 9),
    (10, 13, 4),
    (15, 11, 4),
    (20, 9, 4),
    (23, 14, 4),
    (27, 13, 5),
];
const STONE_PATH: Room = [
    (0, 13, 8),
    (9, 11, 4),
    (15, 8, 3),
    (15, 15, 5),
    (22, 11, 3),
    (27, 13, 5),
];
const BREATH: Room = [
    (0, 13, 5),
    (6, 10, 4),
    (9, 7, 2),
    (21, 9, 3),
    (24, 11, 2),
    (27, 13, 5),
];

#[rustfmt::skip]
pub static ROOMS: [Room; 48] = [
    // Midgard. Broad docks give way to split cliffs and a summit climb.
    DOCK,
    path((6,12,4),(12,9,5),(16,15,4),(22,11,4)),
    path((7,10,4),(13,14,4),(16,7,3),(22,10,4)),
    SECRET,
    path((6,15,5),(12,11,4),(18,9,4),(23,12,3)),
    path((6,10,4),(12,7,4),(13,15,5),(21,12,4)),
    path((7,11,3),(12,14,4),(17,11,4),(23,8,3)),
    path((6,9,4),(11,13,4),(17,8,4),(22,12,3)),
    STONE_PATH,
    path((7,9,4),(13,6,4),(15,14,4),(22,10,3)),
    path((5,15,4),(11,11,3),(17,7,4),(23,11,3)),
    FALLS,
    path((7,10,3),(12,13,3),(17,9,4),(23,6,3)),
    path((6,9,4),(12,6,4),(16,12,3),(22,10,3)),
    path((7,15,3),(13,10,3),(17,6,4),(22,11,3)),
    GOAL,
    // Jotunheim. Staggered ice and the giant's long wind crossings.
    path((6,11,4),(12,8,3),(16,14,4),(22,10,3)),
    path((6,9,3),(12,13,3),(17,8,3),(23,12,3)),
    BREATH, FALLS,
    path((7,10,3),(12,6,3),(15,14,3),(22,9,3)),
    path((6,15,3),(11,10,3),(17,14,3),(23,8,3)),
    BREATH,
    path((7,8,3),(13,12,3),(18,7,3),(23,11,2)),
    STONE_PATH,
    path((6,8,3),(13,14,3),(16,6,3),(22,10,3)),
    BREATH, SECRET,
    path((6,15,3),(12,9,3),(17,13,3),(23,7,3)),
    BREATH,
    path((7,9,2),(13,13,3),(18,6,3),(23,10,2)),
    GOAL,
    // Asgard. Small, widely spaced bridge fragments in alternating arcs.
    path((7,11,3),(12,7,3),(17,14,3),(23,10,2)),
    path((6,8,2),(12,13,2),(17,8,3),(23,12,2)),
    path((7,15,2),(13,9,2),(18,6,2),(23,11,2)),
    SECRET,
    path((7,8,2),(12,14,2),(18,9,2),(24,6,2)),
    path((6,14,2),(11,8,2),(17,13,2),(23,7,2)),
    path((7,9,2),(13,6,2),(16,14,2),(22,9,2)),
    path((6,15,2),(12,9,2),(17,13,2),(24,8,2)),
    STONE_PATH,
    path((7,7,2),(12,13,2),(18,8,2),(23,14,2)),
    path((6,10,2),(12,15,2),(18,9,2),(23,6,2)),
    FALLS,
    path((7,13,2),(12,7,2),(18,14,2),(24,9,2)),
    path((6,8,2),(13,12,2),(17,6,2),(23,10,2)),
    path((7,15,2),(13,8,2),(19,13,2),(24,6,2)),
    GOAL,
];

pub fn gust(realm: u8, room: u8) -> bool {
    realm == 1 && matches!(room, 2 | 6 | 10 | 13)
}
