//! Shared, deterministic workloads for the criterion benchmarks
//! (`vision.rs`, `scoring.rs`) and the docs/08 §9 budget gate
//! (`budgets.rs`, run by `cargo xtask bench`). Every input is rendered by
//! `vision::synth` with fixed seeds at the docs/08 §9 resolution (640×480,
//! base case r = 50 px), so all binaries time the same work (docs/19 §2.7).
#![allow(dead_code)] // each bench binary uses a different subset

use oosst_core::geometry::AimTransform;
use oosst_core::settings::{DetectorSettings, Settings};
use oosst_core::stream::{AimRecord, ChunkWriter, EncodedChunk, Timed};
use oosst_core::vision::d2::D2;
use oosst_core::vision::d3::D3;
use oosst_core::vision::fusion::FusedDetector;
use oosst_core::vision::live_d1::LiveD1;
use oosst_core::vision::luma::{PixelFormat, RawFrame};
use oosst_core::vision::synth::{self, SynthParams};
use oosst_core::vision::{
    Candidate, Detector, Hints, LumaFrame, Method, Quality, Roi, ScaleHints, Tracker, TrackerConfig,
};
use oosst_core::Target;
use std::cell::Cell;

/// docs/08 §9 resolution.
pub const WIDTH: u32 = 640;
pub const HEIGHT: u32 = 480;
/// docs/08 §10 base case radius.
pub const RADIUS_PX: f64 = 50.0;
/// 100 fps (docs/08 §9).
pub const FRAME_PERIOD_US: i64 = 10_000;
/// Frames in the periodic moving-disk sequence; the path closes on itself,
/// so looping it never makes the tracker jump.
pub const SEQUENCE_LEN: usize = 64;
/// MJPEG quality of the simulated camera stream (docs/19 §4.1 example: 80).
pub const MJPEG_QUALITY: u8 = 80;
/// Scale of the base case: the 10 m air pistol black (59.5 mm) at
/// r = 50 px, ≈ 1.68 px/mm (docs/08 §10 assumes s ≈ 1.7 px/mm).
pub const PX_PER_MM: f64 = 2.0 * RADIUS_PX / 59.5;

/// The docs/08 §10 base case at an off-grid centre.
pub fn base_params() -> SynthParams {
    SynthParams {
        u: 321.37,
        v: 238.81,
        seed: 9,
        ..SynthParams::default()
    }
}

/// A rendered 640×480 luma frame of the base case.
pub fn base_frame() -> Vec<u8> {
    synth::render(&base_params())
}

/// The disk centre of frame `k` of the periodic sequence: an ellipse of
/// 30 × 20 px, ≈ 3 px per frame at 100 fps.
pub fn sequence_centre(k: usize) -> (f64, f64) {
    let phase = core::f64::consts::TAU * (k % SEQUENCE_LEN) as f64 / SEQUENCE_LEN as f64;
    (
        320.3 + 30.0 * libm::sin(phase),
        240.6 + 20.0 * libm::cos(phase),
    )
}

/// Frame `k` of the moving-disk sequence (blur, noise, a 20-level
/// illumination gradient and one dark distractor, as on a real card).
pub fn sequence_params(k: usize) -> SynthParams {
    let (u, v) = sequence_centre(k);
    SynthParams {
        u,
        v,
        gradient: 20.0,
        extra_disks: vec![(70.0, 410.0, 9.0)],
        seed: 1_000 + k as u64,
        ..SynthParams::default()
    }
}

/// All frames of the sequence as packed luma planes.
pub fn sequence_frames() -> Vec<Vec<u8>> {
    (0..SEQUENCE_LEN)
        .map(|k| synth::render(&sequence_params(k)))
        .collect()
}

pub fn luma(data: &[u8]) -> LumaFrame<'_> {
    LumaFrame::packed(WIDTH, HEIGHT, data).expect("640×480 frame")
}

/// Encodes a luma plane as a baseline greyscale JPEG (the MJPEG frame a
/// mono camera delivers).
pub fn encode_mjpeg(luma: &[u8], quality: u8) -> Vec<u8> {
    let mut out = Vec::new();
    jpeg_encoder::Encoder::new(&mut out, quality)
        .encode(
            luma,
            WIDTH as u16,
            HEIGHT as u16,
            jpeg_encoder::ColorType::Luma,
        )
        .expect("jpeg encode");
    out
}

/// Encodes a luma plane as a YUV 4:2:2 colour JPEG (a colour webcam's
/// MJPEG); decoding keeps only luma.
pub fn encode_mjpeg_colour(luma: &[u8], quality: u8) -> Vec<u8> {
    let rgb: Vec<u8> = luma.iter().flat_map(|&y| [y, y, y]).collect();
    let mut out = Vec::new();
    let mut encoder = jpeg_encoder::Encoder::new(&mut out, quality);
    encoder.set_sampling_factor(jpeg_encoder::SamplingFactor::R_4_2_2);
    encoder
        .encode(
            &rgb,
            WIDTH as u16,
            HEIGHT as u16,
            jpeg_encoder::ColorType::Rgb,
        )
        .expect("jpeg encode");
    out
}

/// MJPEG → luma as the station does it (`camera/luma.rs`): zune-jpeg with
/// a luma output, into a reused buffer (docs/08 §2).
pub fn decode_mjpeg_into(jpeg: &[u8], out: &mut Vec<u8>) {
    let options = zune_core::options::DecoderOptions::default()
        .jpeg_set_out_colorspace(zune_core::colorspace::ColorSpace::Luma);
    let mut decoder = zune_jpeg::JpegDecoder::new_with_options(
        zune_core::bytestream::ZCursor::new(jpeg),
        options,
    );
    decoder.decode_headers().expect("jpeg headers");
    let size = decoder.output_buffer_size().expect("jpeg size");
    out.resize(size, 0);
    decoder.decode_into(out).expect("jpeg decode");
}

/// Like [`decode_mjpeg_into`], with a new buffer.
pub fn decode_mjpeg(jpeg: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    decode_mjpeg_into(jpeg, &mut out);
    out
}

/// One raw camera frame in an uncompressed format, built from a luma plane.
pub struct RawImage {
    pub name: &'static str,
    pub format: PixelFormat,
    pub stride: u32,
    pub data: Vec<u8>,
}

impl RawImage {
    pub fn raw(&self) -> RawFrame<'_> {
        RawFrame {
            width: WIDTH,
            height: HEIGHT,
            stride: self.stride,
            format: self.format,
            data: &self.data,
        }
    }
}

/// The luma plane in every uncompressed format of docs/08 §1.
pub fn raw_images(luma: &[u8]) -> Vec<RawImage> {
    let (w, h) = (WIDTH as usize, HEIGHT as usize);
    let chroma = |k: usize| (k * 37 % 256) as u8;
    let interleave = |luma_first: bool| -> Vec<u8> {
        luma.iter()
            .enumerate()
            .flat_map(|(k, &y)| {
                if luma_first {
                    [y, chroma(k)]
                } else {
                    [chroma(k), y]
                }
            })
            .collect()
    };
    let planar_420 = || {
        let mut data = luma.to_vec();
        data.extend((0..w * h / 2).map(chroma));
        data
    };
    vec![
        RawImage {
            name: "grey8",
            format: PixelFormat::Grey8,
            stride: WIDTH,
            data: luma.to_vec(),
        },
        RawImage {
            name: "y16",
            format: PixelFormat::y16_default(),
            stride: WIDTH * 2,
            data: luma
                .iter()
                .flat_map(|&y| (u16::from(y) << 2).to_le_bytes())
                .collect(),
        },
        RawImage {
            name: "yuyv",
            format: PixelFormat::Yuyv,
            stride: WIDTH * 2,
            data: interleave(true),
        },
        RawImage {
            name: "uyvy",
            format: PixelFormat::Uyvy,
            stride: WIDTH * 2,
            data: interleave(false),
        },
        RawImage {
            name: "nv12",
            format: PixelFormat::Nv12,
            stride: WIDTH,
            data: planar_420(),
        },
        RawImage {
            name: "i420",
            format: PixelFormat::I420,
            stride: WIDTH,
            data: planar_420(),
        },
    ]
}

/// D1/D2/D3 under the given fusion settings, built as the station builds
/// them (`oosst-station` `camera::build_detector`, without the clock).
pub fn fused(settings: &Settings, detector: DetectorSettings) -> FusedDetector {
    FusedDetector::new(
        detector,
        vec![
            Box::new(LiveD1::new(settings.d1.clone(), None)),
            Box::new(D2::from_settings(settings)),
            Box::new(D3::from_settings(settings)),
        ],
    )
}

/// The default fusion (cascade D1 → D2, D3 fallback).
pub fn cascade(settings: &Settings) -> FusedDetector {
    fused(settings, settings.detector.clone())
}

/// The configured cascade of `settings` (alias kept for readability).
pub fn cascade_of(settings: &Settings) -> FusedDetector {
    cascade(settings)
}

/// Settings whose D1 never finds the disk (fixed threshold 5, below the
/// black level 25), so the cascade always takes the D3 fallback.
pub fn d1_blind_settings() -> Settings {
    let mut settings = Settings::default();
    settings.d1.threshold_mode = oosst_core::settings::ThresholdMode::Fixed;
    settings.d1.threshold = 5;
    settings
}

/// Hints the tracker passes in track mode: locked scale and a prediction.
pub fn track_hints(predicted: (f64, f64)) -> Hints {
    Hints {
        r_expected: Some(RADIUS_PX),
        radius_locked: true,
        predicted: Some(predicted),
        ..Hints::default()
    }
}

/// Hints the tracker passes in acquire mode: locked scale, no prediction.
pub fn acquire_hints() -> Hints {
    Hints {
        r_expected: Some(RADIUS_PX),
        radius_locked: true,
        ..Hints::default()
    }
}

/// The track-mode ROI around a prediction (side `tracking.roi_factor`·2·r,
/// as `Tracker` plans it).
pub fn track_roi(settings: &Settings, predicted: (f64, f64)) -> Roi {
    Roi::around(
        predicted.0,
        predicted.1,
        settings.tracking.roi_factor * RADIUS_PX,
        WIDTH,
        HEIGHT,
    )
}

/// A D1 initial estimate 1 px off the truth, as handed to D2.
pub fn d2_hints(truth: (f64, f64), locked: bool) -> Hints {
    Hints {
        r_expected: locked.then_some(RADIUS_PX),
        radius_locked: locked,
        initial: Some(Candidate {
            u: truth.0 + 0.8,
            v: truth.1 - 0.6,
            r: RADIUS_PX + 0.7,
            confidence: 0.9,
            method: Method::D1,
            quality: Quality::default(),
        }),
        ..Hints::default()
    }
}

/// Tracker configuration with a locked scale and the calibrated transform,
/// so released samples carry `x_mm`/`y_mm` (docs/10 §4.7).
pub fn tracker_config(settings: &Settings) -> TrackerConfig {
    let mut config = TrackerConfig::from_settings(
        settings,
        FRAME_PERIOD_US,
        ScaleHints {
            r_expected: Some(RADIUS_PX),
            radius_locked: true,
            px_per_mm: Some(PX_PER_MM),
        },
    )
    .expect("positive frame period");
    config.transform = Some(
        AimTransform::from_settings(
            &settings.orientation,
            &settings.calibration,
            &settings.lens,
            WIDTH,
            HEIGHT,
            PX_PER_MM,
        )
        .expect("default transform"),
    );
    config
}

/// A detector that returns one preset candidate: isolates the tracker's own
/// work (gating, spike look-ahead, prediction, transform, aiming machine).
pub struct StubDetector {
    pub next: Cell<Candidate>,
}

impl StubDetector {
    pub fn new() -> Self {
        Self {
            next: Cell::new(candidate_at(sequence_centre(0))),
        }
    }
}

impl Detector for StubDetector {
    fn method(&self) -> Method {
        Method::D2
    }
    fn detect(&self, _: &LumaFrame<'_>, _: &Roi, _: &Hints) -> Vec<Candidate> {
        vec![self.next.get()]
    }
}

/// A confident D1+D2 candidate at `centre`.
pub fn candidate_at(centre: (f64, f64)) -> Candidate {
    Candidate {
        u: centre.0,
        v: centre.1,
        r: RADIUS_PX,
        confidence: 0.95,
        method: Method::D2,
        quality: Quality {
            residual_px: Some(0.05),
            inliers: Some(60),
            methods: Method::D1.bit() | Method::D2.bit(),
            ..Quality::default()
        },
    }
}

/// Feeds the tracker a frame clock that keeps increasing across loops of
/// the sequence.
pub struct FrameClock {
    pub frame: u64,
}

impl FrameClock {
    pub fn tick(&mut self) -> (i64, u64, usize) {
        let k = self.frame;
        self.frame += 1;
        (
            k as i64 * FRAME_PERIOD_US,
            k,
            (k % SEQUENCE_LEN as u64) as usize,
        )
    }
}

/// A tracker already locked onto the sequence (track mode).
pub fn warmed_tracker(
    settings: &Settings,
    detector: &dyn Detector,
    frames: &[Vec<u8>],
    clock: &mut FrameClock,
) -> Tracker {
    let mut tracker = Tracker::new(tracker_config(settings));
    for _ in 0..SEQUENCE_LEN {
        let (t, seq, k) = clock.tick();
        tracker.process(&luma(&frames[k]), t, seq, detector, None);
    }
    tracker
}

/// The built-in ISSF 10 m air rifle target.
pub fn air_rifle() -> Target {
    Target::load(include_str!(
        "../../../../oosst-spec/data/targets/issf_10m_air_rifle.json"
    ))
    .expect("built-in target")
}

/// Deterministic shot positions spread over the scoring area (mm).
pub fn shot_positions(n: usize) -> Vec<(f64, f64)> {
    let mut rng = synth::rng(42);
    (0..n)
        .map(|_| {
            (
                synth::uniform(&mut rng, -25.0, 25.0),
                synth::uniform(&mut rng, -25.0, 25.0),
            )
        })
        .collect()
}

/// One second of `aim.v1` records at 100 fps.
pub fn aim_records(n: usize) -> Vec<Timed<AimRecord>> {
    (0..n)
        .map(|k| {
            let (u, v) = sequence_centre(k);
            Timed {
                t_us: k as i64 * FRAME_PERIOD_US,
                record: AimRecord {
                    x_mm: ((u - 320.0) / PX_PER_MM) as f32,
                    y_mm: ((240.0 - v) / PX_PER_MM) as f32,
                    u_px: u as f32,
                    v_px: v as f32,
                    r_px_x32: AimRecord::quantize_radius_px(RADIUS_PX),
                    conf_x255: 240,
                    methods: 3,
                    flags: 1,
                    frame_seq: k as u16,
                },
            }
        })
        .collect()
}

/// Encodes the records into chunks with the default 1 s chunk target.
pub fn encode_aim(records: &[Timed<AimRecord>]) -> Vec<EncodedChunk> {
    let mut writer = ChunkWriter::<AimRecord>::new(1_000);
    let mut chunks: Vec<EncodedChunk> = records
        .iter()
        .filter_map(|r| writer.push(*r).expect("monotonic"))
        .collect();
    chunks.extend(writer.flush().expect("flush"));
    chunks
}

/// Fixed CPU calibration kernel for the budget gate (docs/19 §2.7). It is
/// independent of the code under test and must never change: its time on
/// the reference laptop (`T_REF_CALIB_US` in `xtask/src/bench.rs`) defines
/// the calibration factor. A 3×3 box filter, a histogram and a float
/// accumulation over a fixed 640×480 LCG image: memory streaming, integer
/// and floating-point work in proportions similar to the detectors.
pub fn calibration_kernel(image: &[u8], scratch: &mut Vec<u16>) -> u64 {
    let (w, h) = (WIDTH as usize, HEIGHT as usize);
    scratch.clear();
    scratch.resize(w * h, 0);
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let mut sum = 0u16;
            for row in [y - 1, y, y + 1] {
                let base = row * w + x;
                sum += u16::from(image[base - 1])
                    + u16::from(image[base])
                    + u16::from(image[base + 1]);
            }
            scratch[y * w + x] = sum;
        }
    }
    let mut histogram = [0u32; 256];
    for &value in scratch.iter() {
        histogram[usize::from(value / 9) & 0xFF] += 1;
    }
    let mut acc = 0.0f64;
    for (level, &count) in histogram.iter().enumerate() {
        acc += libm::sqrt(f64::from(count)) * level as f64;
    }
    acc as u64 ^ u64::from(histogram[128])
}

/// The calibration kernel's fixed input image (64-bit LCG, seed 1).
pub fn calibration_image() -> Vec<u8> {
    let mut state = 1u64;
    (0..WIDTH as usize * HEIGHT as usize)
        .map(|_| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 56) as u8
        })
        .collect()
}
