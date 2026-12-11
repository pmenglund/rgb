// Host-side projection of the Rust level definitions for the tile compiler.
#[path = "src/world.rs"]
mod world;
use world::*;
fn main() {
    for (id, room) in ROOMS.iter().enumerate() {
        let r = id as u8 % 16;
        let name = match r {
            0 => "start",
            STONE => "checkpoint",
            LAST => "goal",
            _ if SECRETS.contains(&r) => "secret",
            _ if gust(id as u8 / 16, r) => "gust",
            _ => "plain",
        };
        print!("{name}");
        for (x, y, width) in room {
            print!(" {x} {y} {width}");
        }
        println!();
    }
}
