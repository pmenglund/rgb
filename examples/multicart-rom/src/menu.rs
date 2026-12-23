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

pub(super) fn select(games: &[Game], arcade: &mut super::Arcade) -> usize {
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
    if arcade.write_failed() {
        copy(0x99e1, b"SAVE WRITE FAILED ");
        copy(0x9a01, b"CHECK CARTRIDGE   ");
    }
    write(0xff40, 0x91);
    let mut previous = 255;
    let mut index = 0;
    loop {
        let capture = arcade.menu(index as u8, super::IDS[index], 0);
        vblank();
        capture.commit();
        let current = buttons();
        let (next, choose) = super::input::advance(index, previous, current, games.len());
        if choose {
            while buttons() != 0 {
                let capture = arcade.menu(index as u8, super::IDS[index], 0);
                vblank();
                capture.commit();
            }
            // Finish the published frame before disabling the LCD. A
            // two-slot CRC scan can take longer than a visible frame.
            #[cfg(arcade_save)]
            blank();
            return index;
        }
        if next != index {
            write(0x98c1 + index as u16 * 64, 0);
            write(0x98c1 + next as u16 * 64, 1);
            index = next;
        }
        previous = current;
    }
}

fn blank() {
    vblank();
    write(0xff40, 0);
}

// Redraw the two instruction rows with the LCD off. No input carries over
// from selecting the game or confirming a save operation.
fn prompt(index: usize, arcade: &mut super::Arcade, heading: &[u8], choices: &[u8]) -> u8 {
    // Both callers hand off a blank display, including the second
    // confirmation after New Game.
    for (y, line) in [(13, heading), (14, choices)] {
        let addr = 0x9801 + 32 * y;
        copy(addr, b"                  ");
        copy(addr, line);
    }
    write(0xff40, 0x91);
    let mut choice = 0;
    let mut previous = 255;
    loop {
        let capture = arcade.menu(index as u8, super::IDS[index], 2);
        vblank();
        capture.commit();
        let pad = buttons();
        if choice != 0 && pad == 0 {
            blank();
            return choice;
        }
        if previous == 0 && matches!(pad, 16 | 32 | 128) {
            choice = pad;
        }
        previous = pad;
    }
}

pub(super) fn resume(index: usize, arcade: &mut super::Arcade) -> bool {
    use rgb_arcade::saves::{Progress, Status};
    match arcade.load(super::IDS[index]) {
        Status::Blank => true,
        Status::Resume => {
            if prompt(index, arcade, b"A RESUME", b"B NEW GAME") != 32 {
                return true;
            }
            if prompt(index, arcade, b"REPLACE SAVE?", b"A YES   B CANCEL") == 32 {
                return false;
            }
            if arcade.store(Progress::Fresh) == Status::Blank {
                return true;
            }
            prompt(index, arcade, b"SAVE FAILED", b"A BACK TO MENU");
            false
        }
        Status::Unsupported => {
            prompt(index, arcade, b"NEW SAVE VERSION", b"A NO SAVE  B BACK") != 32
        }
        Status::Damaged | Status::WriteFailed => {
            prompt(index, arcade, b"SAVE UNREADABLE", b"A NO SAVE  B BACK") != 32
        }
    }
}
