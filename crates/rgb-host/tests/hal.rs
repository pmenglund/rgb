use rgb_hal::{Cartridge, FrameIo, RomAddress, VideoAddress, VideoWrite};
use rgb_host::{Event, Host};

#[test]
fn rom_windows_and_missing_bytes() {
    let mut rom = vec![0; 0x8001];
    rom[0] = 3;
    rom[0x3fff] = 4;
    rom[0x4000] = 5;
    rom[0x7fff] = 6;
    rom[0x8000] = 7;
    let mut host = Host::new(&rom, &[]);
    for (bank, address, expected) in [
        (255, 0, Some(3)),
        (2, 0x3fff, Some(4)),
        (0, 0x4000, Some(3)),
        (1, 0x4000, Some(5)),
        (1, 0x7fff, Some(6)),
        (2, 0x4000, Some(7)),
        (2, 0x4001, None),
        (255, 0x4000, None),
    ] {
        assert_eq!(
            host.read_rom(RomAddress::new(bank, address).unwrap()),
            expected
        );
    }
    let fixed = RomAddress::new(255, 0).unwrap();
    assert_eq!(fixed.requested_bank(), 255);
    assert_eq!(fixed.mapped_bank(), 0);
    assert_eq!(
        host.events()[0],
        Event::RomRead {
            location: fixed,
            value: Some(3)
        }
    );
    assert_eq!(RomAddress::new(0, 0x8000), None);
}

#[test]
fn input_and_repeated_writes_follow_frame_order() {
    let mut host = Host::new(&[], &[16, 1, 2]).with_vblank_capacity(2);
    let address = VideoAddress::new(0x9800).unwrap();
    let write = VideoWrite { address, value: 42 };
    let next = VideoWrite { address, value: 9 };
    let batch = [write, write, next];
    assert_eq!(host.joypad(), 16);
    let applied = host.end_frame(&batch);
    assert_eq!(applied, 2);
    assert_eq!(host.joypad(), 1);
    assert_eq!(host.end_frame(&batch[applied..]), 1);
    assert_eq!(host.joypad(), 2);
    assert_eq!(host.end_frame(&[]), 0);
    assert_eq!(
        host.events(),
        &[
            Event::VideoWrite(write),
            Event::VideoWrite(write),
            Event::FrameStart {
                index: 1,
                joypad: 1
            },
            Event::VideoWrite(next),
            Event::FrameStart {
                index: 2,
                joypad: 2
            },
            Event::FrameStart {
                index: 3,
                joypad: 2
            },
        ]
    );
    let mut empty = Host::new(&[], &[]).with_vblank_capacity(0);
    assert_eq!(empty.end_frame(&batch), 0);
    assert_eq!(empty.joypad(), 0);
}

#[test]
fn video_address_boundaries() {
    for raw in [0x8000, 0x9fff, 0xfe00, 0xfe9f, 0xff40, 0xff4f, 0xff6b] {
        assert_eq!(VideoAddress::new(raw).unwrap().address(), raw);
    }
    for raw in [
        0x7fff, 0xa000, 0xfdff, 0xfea0, 0xff41, 0xff44, 0xff46, 0xff6c,
    ] {
        assert_eq!(VideoAddress::new(raw), None);
    }
}
