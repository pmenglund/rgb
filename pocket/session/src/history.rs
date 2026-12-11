//! Only historical reads need to expand a picture. The screen, live captures
//! and the next page comparison all use the newest snapshot directly.
use crate::{FrameInfo, Snapshot};
use rgb_emulator::{HEIGHT, WIDTH};
use std::sync::Arc;

type Run = [u8; 4];

fn pack(rgb: &[u8]) -> Option<Arc<[Run]>> {
    let (pixels, rest) = rgb.as_chunks::<3>();
    debug_assert!(rest.is_empty());
    let mut runs = Vec::with_capacity(WIDTH * HEIGHT / 8);
    let mut color = pixels[0];
    let mut count = 0u8;
    for &pixel in pixels {
        if pixel != color || count == u8::MAX {
            runs.push([count, color[0], color[1], color[2]]);
            // Keep the raw picture for noisy output, never expand the archive.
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

fn unpack(runs: &[Run]) -> Arc<[u8]> {
    let mut rgb = Vec::with_capacity(WIDTH * HEIGHT * 3);
    for &[count, r, g, b] in runs {
        for _ in 0..count {
            rgb.extend_from_slice(&[r, g, b]);
        }
    }
    rgb.into()
}

#[derive(Clone)]
enum Picture {
    Pending,
    Raw,
    Packed(Arc<[Run]>),
}

pub(crate) struct HistoryFrame {
    // The newest frame always has its original pixels. Older frames keep
    // either the original or the runs. A repeated image inherits the prior
    // packing decision, including when the raw bytes were smaller.
    state: Arc<Snapshot>,
    picture: Picture,
}

impl HistoryFrame {
    pub fn new(state: Arc<Snapshot>, previous: Option<&mut Self>) -> Self {
        let mut picture = Picture::Pending;
        if let Some(old) = previous {
            if matches!(old.picture, Picture::Pending) {
                old.picture = pack(&old.state.pixels).map_or(Picture::Raw, Picture::Packed);
            }
            if Arc::ptr_eq(&state.pixels, &old.state.pixels) {
                picture = old.picture.clone();
            }
            if matches!(old.picture, Picture::Packed(_)) {
                // Existing pins must retain their original complete snapshot.
                Arc::make_mut(&mut old.state).pixels = Arc::default();
            }
        }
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
        let Picture::Packed(runs) = &self.picture else {
            unreachable!("only packed frames can drop their original pixels")
        };
        let mut frame = (*self.state).clone();
        frame.pixels = unpack(runs);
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
        assert_eq!(unpack(&runs).as_ref(), rgb);
    }

    #[test]
    fn alternating_pixels_use_the_raw_picture() {
        let rgb = [0, 0, 0, 0, 0, 1].repeat(WIDTH * HEIGHT / 2);
        assert!(pack(&rgb).is_none());
    }
}
