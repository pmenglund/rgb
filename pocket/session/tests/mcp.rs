//! Compare decoded protocol image blocks with independent, archived P05 captures.
use std::{env, fs, io::Cursor, path::PathBuf};

fn rgb(png: &[u8]) -> Vec<u8> {
    let mut reader = png::Decoder::new(Cursor::new(png)).read_info().unwrap();
    let mut pixels = vec![0; 160 * 144 * 3];
    let info = reader.next_frame(&mut pixels).unwrap();
    assert_eq!((info.width, info.height), (160, 144));
    assert_eq!(info.color_type, png::ColorType::Rgb);
    assert_eq!(info.bit_depth, png::BitDepth::Eight);
    pixels
}

#[test]
#[ignore = "needs the stdio client's two actual PNG image blocks"]
fn door_images() {
    let dir = PathBuf::from(env::var_os("RGB_MCP_EVIDENCE").unwrap());
    let open = rgb(include_bytes!(
        "../../../docs/journal/P05/control/on-plate.png"
    ));
    let barred = rgb(include_bytes!(
        "../../../docs/journal/P05/skipped-redraw/on-plate.png"
    ));
    assert_ne!(open, barred);
    for (name, want) in [("control", open), ("skipped-redraw", barred)] {
        let got = rgb(&fs::read(dir.join(format!("{name}.png"))).unwrap());
        assert!(got == want, "MCP image differs from P05 {name}");
    }
}
