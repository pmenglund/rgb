use super::{
    launch::{clear, read, vblank, write},
    Game,
};

fn buttons() -> u8 {
    fn row(line: u8) -> u8 {
        write(0xff00, line);
        read(0xff00);
        read(0xff00);
        !read(0xff00) & 15
    }
    let buttons = row(0x20) | (row(0x10) << 4);
    write(0xff00, 0x30);
    buttons
}

fn copy(start: u16, bytes: &[u8]) {
    for (offset, byte) in bytes.iter().enumerate() {
        write(start + offset as u16, *byte);
    }
}

pub(super) fn select(games: &[Game]) -> &Game {
    clear();
    write(0xff68, 0x80);
    for byte in include_bytes!("../colors.bin") {
        write(0xff69, *byte);
    }
    copy(0x8000, include_bytes!("../tiles.bin"));
    write(0xff4f, 1);
    copy(0x9800, include_bytes!("../attrs.bin"));
    write(0xff4f, 0);
    copy(0x9800, include_bytes!("../map.bin"));
    for (i, game) in games.iter().enumerate() {
        copy(0x98c3 + i as u16 * 64, game.name);
    }
    write(0x98c1, 1);
    write(0xff40, 0x91);
    let mut previous = 255;
    let mut index = 0;
    loop {
        vblank();
        let current = buttons();
        let (next, choose) = super::input::advance(index, previous, current, games.len());
        if choose {
            while buttons() != 0 {
                vblank();
            }
            return &games[index];
        }
        if next != index {
            write(0x98c1 + index as u16 * 64, 0);
            write(0x98c1 + next as u16 * 64, 1);
            index = next;
        }
        previous = current;
    }
}
