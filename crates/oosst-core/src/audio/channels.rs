//! Stereo to mono (docs/09 §2, `audio.channel_mode`). The detector works on
//! one channel. With `max`, the selector takes the channel with the higher
//! RMS over the last 2 s. With `mix`, it takes the mean of the channels.
//!
//! The selector runs in the audio callback: it does not allocate and it has
//! a fixed state (A4).

use crate::settings::ChannelMode;

/// Blocks of the RMS window: 20 blocks of 0.1 s give 2 s.
const BLOCKS: usize = 20;
/// The most channels the selector compares.
pub const MAX_CHANNELS: usize = 8;

/// The channel choice of `audio.channel_mode`.
#[derive(Clone, Debug)]
pub struct ChannelSelector {
    block_frames: u64,
    /// Frames in the current block.
    filled: u64,
    /// Sum of squares per channel of the current block.
    current: [f64; MAX_CHANNELS],
    /// Sum of squares per channel of the last [`BLOCKS`] complete blocks.
    blocks: [[f64; MAX_CHANNELS]; BLOCKS],
    next_block: usize,
    /// The channel that `max` uses. It changes only at a block end.
    selected: usize,
}

impl ChannelSelector {
    /// A selector for `rate` frames per second.
    pub fn new(rate: u32) -> Self {
        Self {
            block_frames: u64::from(rate / 10).max(1),
            filled: 0,
            current: [0.0; MAX_CHANNELS],
            blocks: [[0.0; MAX_CHANNELS]; BLOCKS],
            next_block: 0,
            selected: 0,
        }
    }

    /// The channel that `max` uses now (0 until the first block ends).
    pub fn selected(&self) -> usize {
        self.selected
    }

    /// Writes one mono value per frame of `interleaved` to `out` and gives
    /// the number of values. It stops when `out` is full. `channels` above
    /// [`MAX_CHANNELS`] uses the first [`MAX_CHANNELS`] channels.
    pub fn mono_into(
        &mut self,
        interleaved: &[f32],
        channels: usize,
        mode: ChannelMode,
        out: &mut [f32],
    ) -> usize {
        let channels = channels.max(1);
        let used = channels.min(MAX_CHANNELS);
        let mut written = 0;
        for (frame, slot) in interleaved.chunks_exact(channels).zip(out.iter_mut()) {
            for (index, value) in frame.iter().take(used).enumerate() {
                if value.is_finite() {
                    let value = f64::from(*value);
                    self.current[index] += value * value;
                }
            }
            *slot = match mode {
                ChannelMode::Max => frame[self.selected.min(used - 1)],
                ChannelMode::Mix => frame.iter().take(used).sum::<f32>() / used as f32,
            };
            written += 1;
            self.filled += 1;
            if self.filled >= self.block_frames {
                self.end_block(used);
            }
        }
        written
    }

    fn end_block(&mut self, used: usize) {
        self.blocks[self.next_block] = self.current;
        self.next_block = (self.next_block + 1) % BLOCKS;
        self.current = [0.0; MAX_CHANNELS];
        self.filled = 0;
        let mut energy = [0.0_f64; MAX_CHANNELS];
        for block in &self.blocks {
            for (sum, value) in energy.iter_mut().zip(block) {
                *sum += value;
            }
        }
        // The lowest index wins a tie, so a mono signal on two channels
        // keeps channel 0.
        let mut best = 0;
        for index in 1..used {
            if energy[index] > energy[best] {
                best = index;
            }
        }
        self.selected = best;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stereo(left: f32, right: f32, frames: usize) -> Vec<f32> {
        (0..frames)
            .flat_map(|i| {
                let sign = if i % 2 == 0 { 1.0 } else { -1.0 };
                [left * sign, right * sign]
            })
            .collect()
    }

    #[test]
    fn fr_cap_010_max_takes_the_louder_channel_after_one_block() {
        let mut selector = ChannelSelector::new(1000);
        let mut out = vec![0.0; 1000];
        // The right channel is louder. Until the first 0.1 s block ends,
        // the selector uses channel 0.
        let input = stereo(0.1, 0.5, 200);
        let written = selector.mono_into(&input, 2, ChannelMode::Max, &mut out);
        assert_eq!(written, 200);
        assert!((out[0] - 0.1).abs() < 1e-6, "{}", out[0]);
        assert_eq!(selector.selected(), 1);
        assert!((out[150].abs() - 0.5).abs() < 1e-6, "{}", out[150]);
    }

    #[test]
    fn fr_cap_010_max_uses_the_rms_of_the_last_2_s() {
        let mut selector = ChannelSelector::new(1000);
        let mut out = vec![0.0; 4000];
        // 2 s with a loud left channel, then the right channel is louder.
        selector.mono_into(&stereo(0.5, 0.1, 2000), 2, ChannelMode::Max, &mut out);
        assert_eq!(selector.selected(), 0);
        // After 0.5 s, the 2 s window still has more left energy.
        selector.mono_into(&stereo(0.1, 0.6, 500), 2, ChannelMode::Max, &mut out);
        assert_eq!(selector.selected(), 0);
        // After 2 s more, only right-loud blocks are in the window.
        selector.mono_into(&stereo(0.1, 0.6, 1500), 2, ChannelMode::Max, &mut out);
        assert_eq!(selector.selected(), 1);
    }

    #[test]
    fn fr_cap_010_mix_averages_and_mono_keeps_its_values() {
        let mut selector = ChannelSelector::new(48_000);
        let mut out = [0.0; 4];
        let written = selector.mono_into(
            &[0.2, 0.4, -1.0, 0.0, 0.5, 0.5],
            2,
            ChannelMode::Mix,
            &mut out,
        );
        assert_eq!(written, 3);
        assert!((out[0] - 0.3).abs() < 1e-6);
        assert!((out[1] + 0.5).abs() < 1e-6);
        assert!((out[2] - 0.5).abs() < 1e-6);
        // One channel: the values pass unchanged in both modes.
        let mono = [0.1, -0.2, 0.3];
        for mode in [ChannelMode::Max, ChannelMode::Mix] {
            let written = selector.mono_into(&mono, 1, mode, &mut out);
            assert_eq!(written, 3);
            assert_eq!(&out[..3], &mono);
        }
    }

    #[test]
    fn fr_cap_010_output_buffer_limits_the_frames_and_ties_keep_channel_0() {
        let mut selector = ChannelSelector::new(100);
        let mut out = [0.0; 5];
        let input = stereo(0.3, 0.3, 50);
        assert_eq!(selector.mono_into(&input, 2, ChannelMode::Max, &mut out), 5);
        for _ in 0..10 {
            selector.mono_into(&input, 2, ChannelMode::Max, &mut [0.0; 50]);
        }
        assert_eq!(selector.selected(), 0);
    }
}
