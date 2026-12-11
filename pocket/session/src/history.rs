//! Only historical reads need to expand a picture. The screen, live captures
//! and the next page comparison all use the newest snapshot directly.
use crate::{FrameInfo, Snapshot};
use rgb_emulator::{HEIGHT, WIDTH};
use std::sync::Arc;

type Run = [u8; 4];

fn pack(rgb: &[u8]) -> Option<Arc<[Run]>> {
    let (pixels, rest) = rgb.as_chunks::<3>();
    debug_assert!(rest.is_empty());
    let mut runs = Vec::with_capacity(pixels.len() / 8);
    let mut color = pixels[0];
    let mut count = 0u8;
    for &pixel in pixels {
        if pixel != color || count == u8::MAX {
            runs.push([count, color[0], color[1], color[2]]);
            // Stop at the cost of the original band for noisy output.
            if runs.len() * size_of::<Run>() >= rgb.len() {
                return None;
            }
            color = pixel;
            count = 0;
        }
        count += 1;
    }
    runs.push([count, color[0], color[1], color[2]]);
    Some(runs.into())
}

// Store independent horizontal bands so movement in one part of the
// picture does not duplicate the rest of the screen throughout history.
// A capture never needs to follow a chain of earlier frames.
const BAND_BYTES: usize = WIDTH * 8 * 3;
const BANDS: usize = HEIGHT / 8;
type Picture = Arc<[Band; BANDS]>;

#[derive(Clone)]
enum Band {
    Raw(Arc<[u8]>),
    Packed(Arc<[Run]>),
}

fn archive(rgb: &[u8], previous: Option<(&[u8], &Picture)>) -> Picture {
    fn band(pixels: &[u8], index: usize) -> &[u8] {
        &pixels[index * BAND_BYTES..(index + 1) * BAND_BYTES]
    }
    Arc::new(std::array::from_fn(|i| {
        let bytes = band(rgb, i);
        if let Some((old, picture)) = previous
            && bytes == band(old, i)
        {
            return picture[i].clone();
        }
        match pack(bytes) {
            Some(runs) => Band::Packed(runs),
            None => Band::Raw(bytes.into()),
        }
    }))
}

fn unpack(picture: &Picture) -> Arc<[u8]> {
    let mut rgb = Vec::with_capacity(WIDTH * HEIGHT * 3);
    for band in picture.iter() {
        match band {
            Band::Raw(bytes) => rgb.extend_from_slice(bytes),
            Band::Packed(runs) => {
                for &[count, r, g, b] in runs.iter() {
                    for _ in 0..count {
                        rgb.extend_from_slice(&[r, g, b]);
                    }
                }
            }
        }
    }
    rgb.into()
}

pub(crate) struct HistoryFrame {
    state: Arc<Snapshot>,
    picture: Option<Picture>,
}

impl HistoryFrame {
    pub fn new(state: Arc<Snapshot>, previous: Option<&mut Self>) -> Self {
        // Latest-only sessions never allocate an archive. With history enabled,
        // build the first two pictures together while both RGB buffers are live.
        let picture = previous.map(|old| {
            let rgb = &old.state.pixels;
            let prior = old.picture.get_or_insert_with(|| archive(rgb, None));
            let next = if Arc::ptr_eq(&state.pixels, rgb) {
                prior.clone()
            } else {
                archive(&state.pixels, Some((rgb, prior)))
            };
            // Existing pins must retain their original complete snapshot.
            Arc::make_mut(&mut old.state).pixels = Arc::default();
            next
        });
        Self { state, picture }
    }

    pub fn frame(&self) -> u64 {
        self.state.frame
    }

    pub fn cycle(&self) -> u64 {
        self.state.cycle
    }

    pub fn info(&self) -> FrameInfo {
        FrameInfo {
            frame: self.frame(),
            cycle: self.cycle(),
            buttons: self.state.cpu.buttons,
            game: self.state.game.clone(),
        }
    }

    /// Only the newest snapshot participates in the next frame comparison.
    pub fn latest(&self) -> &Snapshot {
        assert_eq!(self.state.pixels.len(), WIDTH * HEIGHT * 3);
        &self.state
    }

    pub fn capture(&self) -> Arc<Snapshot> {
        if !self.state.pixels.is_empty() {
            return self.state.clone();
        }
        let picture = self.picture.as_ref().expect("archived frame");
        let mut frame = (*self.state).clone();
        frame.pixels = unpack(picture);
        debug_assert_eq!(frame.pixels.len(), WIDTH * HEIGHT * 3);
        Arc::new(frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_runs_and_channel_transitions_round_trip() {
        let mut rgb = [7, 11, 19].repeat(WIDTH * HEIGHT);
        rgb[255 * 3] = 0;
        rgb[256 * 3 + 1] = 0;
        rgb[512 * 3 + 2] = 0;
        *rgb.last_mut().unwrap() = 42;
        let runs = pack(&rgb).unwrap();
        assert_eq!(runs[0], [255, 7, 11, 19]);
        assert_eq!(unpack(&archive(&rgb, None)).as_ref(), rgb);
    }

    #[test]
    fn mixed_bands_share_only_unchanged_pixels_and_outlive_the_source() {
        let mut rgb = vec![0; WIDTH * HEIGHT * 3];
        for (i, pixel) in rgb[..BAND_BYTES]
            .as_chunks_mut::<3>()
            .0
            .iter_mut()
            .enumerate()
        {
            pixel[1] = i as u8;
        }
        let original = archive(&rgb, None);
        let mut changed = rgb.clone();
        changed[BAND_BYTES] = 42;
        let next = archive(&changed, Some((&rgb, &original)));
        assert!(matches!((&original[0], &next[0]),
            (Band::Raw(a), Band::Raw(b)) if Arc::ptr_eq(a, b)));
        assert!(matches!((&original[2], &next[2]),
            (Band::Packed(a), Band::Packed(b)) if Arc::ptr_eq(a, b)));
        assert_eq!(unpack(&original).as_ref(), rgb);
        drop(original);
        drop(rgb);
        assert_eq!(unpack(&next).as_ref(), changed);
    }

    #[test]
    fn alternating_pixels_use_the_raw_picture() {
        let rgb = [0, 0, 0, 0, 0, 1].repeat(WIDTH * HEIGHT / 2);
        assert!(pack(&rgb).is_none());
    }
}
