//! Tray icons from pixels (NFR-INST-002, windows-tray design D4).
//!
//! The Windows notification area needs an icon image; the Linux tray uses
//! icon-theme names. The station draws the Windows icons, so the
//! executable needs no icon files. Each state has its own shape and
//! colour, so the user can see the state also without colour vision.

use super::TrayState;

/// The samples per pixel along each axis. 4 × 4 samples give 17 levels of
/// alpha at the edges.
const SAMPLES: u32 = 4;

/// The dark colour of the exclamation mark.
const MARK: [u8; 3] = [0x20, 0x20, 0x20];

/// The colour of the shape of each state.
pub fn colour(state: TrayState) -> [u8; 3] {
    match state {
        TrayState::Ready | TrayState::Hub { .. } => [0x2e, 0xa0, 0x4f],
        TrayState::Running => [0xd3, 0x2f, 0x2f],
        TrayState::Paused => [0xf0, 0xa2, 0x02],
        TrayState::CameraLost => [0xf5, 0x7c, 0x00],
    }
}

/// What covers one sample point.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Layer {
    Shape,
    Mark,
}

/// The layer at the point (`x`, `y`) of the unit square (0 to 1, `y`
/// down), or `None` for a transparent point.
fn layer(state: TrayState, x: f64, y: f64) -> Option<Layer> {
    let (dx, dy) = (x - 0.5, y - 0.5);
    let distance2 = dx * dx + dy * dy;
    let inside = match state {
        // A ring.
        TrayState::Ready | TrayState::Hub { .. } => {
            (0.26 * 0.26..=0.42 * 0.42).contains(&distance2)
        }
        // The record symbol: a filled circle.
        TrayState::Running => distance2 <= 0.40 * 0.40,
        // The pause symbol: two bars.
        TrayState::Paused => {
            ((0.22..=0.40).contains(&x) || (0.60..=0.78).contains(&x)) && (0.20..=0.80).contains(&y)
        }
        // A warning triangle with an exclamation mark.
        TrayState::CameraLost => {
            let in_triangle = (0.08..=0.90).contains(&y) && dx.abs() <= (y - 0.08) / 0.82 * 0.46;
            if !in_triangle {
                return None;
            }
            let in_mark = (0.45..=0.55).contains(&x)
                && ((0.34..=0.64).contains(&y) || (0.72..=0.82).contains(&y));
            return Some(if in_mark { Layer::Mark } else { Layer::Shape });
        }
    };
    inside.then_some(Layer::Shape)
}

/// The RGBA pixels (not premultiplied, rows from the top) of the
/// `size` × `size` icon of `state`. The edges have alpha anti-aliasing
/// from 4 × 4 samples per pixel. Implements NFR-INST-002 (windows-tray
/// design D4).
pub fn icon_pixels(state: TrayState, size: u32) -> Vec<u8> {
    let total = SAMPLES * SAMPLES;
    let shape = colour(state);
    let scale = f64::from(size * SAMPLES);
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    for row in 0..size {
        for column in 0..size {
            let (mut shapes, mut marks) = (0_u32, 0_u32);
            for sample_y in 0..SAMPLES {
                for sample_x in 0..SAMPLES {
                    let x = (f64::from(column * SAMPLES + sample_x) + 0.5) / scale;
                    let y = (f64::from(row * SAMPLES + sample_y) + 0.5) / scale;
                    match layer(state, x, y) {
                        Some(Layer::Shape) => shapes += 1,
                        Some(Layer::Mark) => marks += 1,
                        None => {}
                    }
                }
            }
            let covered = shapes + marks;
            if covered == 0 {
                pixels.extend_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            for channel in 0..3 {
                let mixed = (u32::from(shape[channel]) * shapes + u32::from(MARK[channel]) * marks)
                    / covered;
                pixels.push(u8::try_from(mixed).unwrap_or(u8::MAX));
            }
            pixels.push(u8::try_from(255 * covered / total).unwrap_or(u8::MAX));
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATES: [TrayState; 4] = [
        TrayState::Ready,
        TrayState::Running,
        TrayState::Paused,
        TrayState::CameraLost,
    ];

    fn pixel(pixels: &[u8], size: u32, x: u32, y: u32) -> [u8; 4] {
        let start = ((y * size + x) * 4) as usize;
        pixels[start..start + 4].try_into().expect("pixel")
    }

    fn opaque_count(pixels: &[u8]) -> usize {
        pixels.chunks(4).filter(|pixel| pixel[3] == 255).count()
    }

    #[test]
    fn nfr_inst_002_tray_icon_pixels_have_one_colour_for_each_state() {
        for size in [16, 20, 24, 32] {
            for state in STATES {
                let pixels = icon_pixels(state, size);
                assert_eq!(pixels.len(), (size * size * 4) as usize, "{state:?}");
                // The corners are transparent.
                for (x, y) in [(0, 0), (size - 1, 0), (0, size - 1), (size - 1, size - 1)] {
                    assert_eq!(pixel(&pixels, size, x, y)[3], 0, "{state:?} {size}");
                }
                // Each pixel has the colour of the state, of the mark, or a
                // mix of the two at the edge of the mark.
                let shape = colour(state);
                for chunk in pixels.chunks(4).filter(|pixel| pixel[3] > 0) {
                    for channel in 0..3 {
                        let low = shape[channel].min(MARK[channel]);
                        let high = shape[channel].max(MARK[channel]);
                        assert!(
                            (low..=high).contains(&chunk[channel]),
                            "{state:?} {chunk:?}"
                        );
                    }
                    if state != TrayState::CameraLost {
                        assert_eq!(chunk[..3], shape, "{state:?}");
                    }
                }
                // The shape covers more than 1/8 of the icon.
                let alpha: u32 = pixels.chunks(4).map(|pixel| u32::from(pixel[3])).sum();
                assert!(alpha > 255 * size * size / 8, "{state:?} {size}");
                assert!(opaque_count(&pixels) > 0, "{state:?} {size}");
            }
        }
        let colours: std::collections::BTreeSet<[u8; 3]> =
            STATES.iter().map(|state| colour(*state)).collect();
        assert_eq!(colours.len(), 4);
    }

    #[test]
    fn nfr_inst_002_tray_icon_shapes_differ_at_the_centre_and_the_sides() {
        let size = 32;
        let icons: Vec<Vec<u8>> = STATES
            .iter()
            .map(|state| icon_pixels(*state, size))
            .collect();
        // The centre: the ring and the pause symbol are open, the record
        // symbol is red, and the warning has its dark mark.
        assert_eq!(pixel(&icons[0], size, 16, 16)[3], 0);
        assert_eq!(pixel(&icons[1], size, 16, 16), [0xd3, 0x2f, 0x2f, 255]);
        assert_eq!(pixel(&icons[2], size, 16, 16)[3], 0);
        assert_eq!(pixel(&icons[3], size, 16, 16), [0x20, 0x20, 0x20, 255]);
        // The ring has a pixel on its left side, the bars have one in the
        // left bar, and the warning has its base at the bottom.
        assert_eq!(pixel(&icons[0], size, 5, 16)[3], 255);
        assert_eq!(pixel(&icons[2], size, 10, 16)[3], 255);
        assert_eq!(pixel(&icons[3], size, 16, 27)[3], 255);
        assert_eq!(pixel(&icons[1], size, 16, 30)[3], 0);
        // The edges have partial alpha (anti-aliasing).
        for icon in &icons {
            assert!(icon.chunks(4).any(|pixel| pixel[3] > 0 && pixel[3] < 255));
        }
        // The icon is the same on each call (no randomness, A15).
        assert_eq!(icon_pixels(TrayState::Ready, size), icons[0]);
    }
}
