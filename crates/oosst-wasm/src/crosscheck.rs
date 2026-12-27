//! Native-versus-WASM cross-check corpus (docs/20 M2, NFR-MAIN-006).
//!
//! The corpus sends fixed, seeded inputs through the core: luma
//! extraction, the synthetic image generator, D1, D2, D3, the fusion
//! modes, the tracker, scoring on all bundled targets, the metrics, the
//! session statistics and the stream encoding. Each section hashes the
//! exact output bits (FNV-1a, 64 bit).
//!
//! The crate build script includes this file and runs it natively. The
//! WASM test runs it in wasm32 and compares the two digests (see
//! `tests/crosscheck.rs`). This file uses only `oosst_core` and `std`, so
//! both builds compile the same source.

use oosst_core::analysis::AnalysisShot;
use oosst_core::metrics::{shift_curve, shot_metrics, timeline, MetricParams};
use oosst_core::session_stats::{session_statistics, MetricRow, SessionShot, SessionStatsOptions};
use oosst_core::settings::{DetectorId, DetectorSettings, Fusion, Settings};
use oosst_core::stream::{AimRecord, Timed, TimedCodec};
use oosst_core::trace::TracePoint;
use oosst_core::vision::d2::D2;
use oosst_core::vision::d3::D3;
use oosst_core::vision::fusion::FusedDetector;
use oosst_core::vision::live_d1::LiveD1;
use oosst_core::vision::luma::{extract_luma, PixelFormat, RawFrame};
use oosst_core::vision::synth::{self, Hole, RingLine, SynthParams};
use oosst_core::vision::{
    AimSample, Candidate, Detector, Hints, LumaFrame, ScaleHints, Tracker, TrackerConfig,
};
use oosst_core::{score_shot, Target};

/// The bundled targets (docs/07), in a fixed order.
const TARGETS: [&str; 5] = [
    include_str!("../../../data/targets/issf_10m_air_rifle.json"),
    include_str!("../../../data/targets/issf_10m_air_pistol.json"),
    include_str!("../../../data/targets/issf_25m_precision_pistol.json"),
    include_str!("../../../data/targets/issf_25m_rapid_fire_pistol.json"),
    include_str!("../../../data/targets/issf_50m_rifle.json"),
];

/// FNV-1a over little-endian bytes.
struct Fnv(u64);

impl Fnv {
    fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
    fn bytes(&mut self, data: &[u8]) {
        for byte in data {
            self.0 ^= u64::from(*byte);
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
    }
    fn u64(&mut self, v: u64) {
        self.bytes(&v.to_le_bytes());
    }
    fn i64(&mut self, v: i64) {
        self.bytes(&v.to_le_bytes());
    }
    fn f64(&mut self, v: f64) {
        self.u64(v.to_bits());
    }
    fn f32(&mut self, v: f32) {
        self.bytes(&v.to_bits().to_le_bytes());
    }
    fn opt(&mut self, v: Option<f64>) {
        match v {
            Some(v) => {
                self.bytes(&[1]);
                self.f64(v);
            }
            None => self.bytes(&[0]),
        }
    }
    fn text(&mut self, s: &str) {
        self.u64(s.len() as u64);
        self.bytes(s.as_bytes());
    }
    fn candidate(&mut self, c: &Candidate) {
        self.f64(c.u);
        self.f64(c.v);
        self.f64(c.r);
        self.f64(c.confidence);
        self.bytes(&[c.method.bit(), c.quality.methods]);
        self.opt(c.quality.residual_px);
        self.opt(c.quality.coverage);
        self.opt(c.quality.circularity);
        self.opt(c.quality.contrast);
        self.bytes(&[u8::from(c.quality.border_touch)]);
    }
    fn sample(&mut self, s: &AimSample) {
        self.i64(s.t_us);
        self.u64(s.seq);
        for v in [s.x_mm, s.y_mm, s.u_px, s.v_px, s.r_px] {
            self.f32(v);
        }
        self.bytes(&[s.conf, s.methods]);
        self.bytes(&s.flags.to_le_bytes());
    }
}

/// Fills `out` from a xorshift64* sequence (fixed input bytes).
fn next_bytes(state: &mut u64, out: &mut [u8]) {
    for byte in out {
        *state ^= *state >> 12;
        *state ^= *state << 25;
        *state ^= *state >> 27;
        *byte = (state.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 56) as u8;
    }
}

/// One named section digest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    pub name: &'static str,
    pub digest: u64,
}

fn section(name: &'static str, f: impl FnOnce(&mut Fnv)) -> Section {
    let mut h = Fnv::new();
    f(&mut h);
    Section { name, digest: h.0 }
}

fn luma(h: &mut Fnv) {
    let (w, height) = (64_u32, 48_u32);
    let mut state = 0x9e37_79b9_7f4a_7c15;
    let mut data = vec![0_u8; (w * height * 2) as usize];
    next_bytes(&mut state, &mut data);
    let formats = [
        (PixelFormat::Grey8, w),
        (PixelFormat::y16_default(), 2 * w),
        (PixelFormat::Yuyv, 2 * w),
        (PixelFormat::Uyvy, 2 * w),
        (PixelFormat::Nv12, w),
        (PixelFormat::I420, w),
    ];
    for (format, stride) in formats {
        let raw = RawFrame {
            width: w,
            height,
            stride,
            format,
            data: &data,
        };
        match extract_luma(&raw) {
            Ok(plane) => h.bytes(&plane),
            Err(error) => h.text(&error.to_string()),
        }
    }
}

fn frames() -> Vec<SynthParams> {
    let base = SynthParams {
        width: 200,
        height: 160,
        u: 97.31,
        v: 81.77,
        r: 40.0,
        seed: 11,
        ..SynthParams::default()
    };
    vec![
        base.clone(),
        SynthParams {
            ring_lines: [0.19, 0.46, 0.73]
                .map(|f| RingLine {
                    radius_px: f * 40.0,
                    width_px: 2.0,
                })
                .to_vec(),
            holes: vec![Hole {
                du_px: 25.0,
                dv_px: -9.0,
                radius_px: 1.6,
            }],
            gradient: 40.0,
            seed: 12,
            ..base.clone()
        },
        SynthParams {
            u: 9.0,
            extra_disks: vec![(170.0, 30.0, 8.0)],
            seed: 13,
            ..base
        },
    ]
}

fn synth_section(h: &mut Fnv) {
    for params in frames() {
        h.bytes(&synth::render(&params));
    }
}

fn detectors(settings: &Settings) -> Vec<Box<dyn Detector + Send>> {
    vec![
        Box::new(LiveD1::new(settings.d1.clone(), None)),
        Box::new(D2::from_settings(settings)),
        Box::new(D3::from_settings(settings)),
    ]
}

fn detector_section(h: &mut Fnv) {
    let settings = Settings::default();
    let d1 = LiveD1::new(settings.d1.clone(), None);
    let d2 = D2::from_settings(&settings);
    let d3 = D3::from_settings(&settings);
    for params in frames() {
        let data = synth::render(&params);
        let frame = LumaFrame::packed(params.width, params.height, &data).expect("frame");
        let roi = frame.full_roi();
        let hints = Hints {
            r_expected: Some(params.r),
            ..Hints::default()
        };
        for c in d1.detect(&frame, &roi, &Hints::default()) {
            h.candidate(&c);
        }
        for c in d3.detect(&frame, &roi, &hints) {
            h.candidate(&c);
        }
        let seed = Hints {
            initial: Some(Candidate {
                u: params.u + 1.5,
                v: params.v - 1.0,
                r: params.r + 1.0,
                confidence: 0.8,
                method: oosst_core::vision::Method::D1,
                quality: Default::default(),
            }),
            ..hints
        };
        if let Some(fit) = d2.refine(&frame, &roi, &seed) {
            h.candidate(&fit.candidate);
            h.bytes(&[u8::from(fit.valid)]);
            for e in &fit.edges {
                h.f64(e.u);
                h.f64(e.v);
                h.bytes(&[u8::from(e.inlier)]);
            }
        }
    }
}

fn fusion_section(h: &mut Fnv) {
    let settings = Settings::default();
    let modes = [
        DetectorSettings::default(),
        DetectorSettings {
            fusion: Fusion::Single,
            primary: DetectorId::D3,
            ..DetectorSettings::default()
        },
        DetectorSettings {
            fusion: Fusion::Consensus,
            ..DetectorSettings::default()
        },
    ];
    for params in frames() {
        let data = synth::render(&params);
        let frame = LumaFrame::packed(params.width, params.height, &data).expect("frame");
        for mode in &modes {
            let fused = FusedDetector::new(mode.clone(), detectors(&settings));
            let out = fused.run(&frame, &frame.full_roi(), &Hints::default());
            h.bytes(&[out.methods]);
            if let Some(c) = out.fused {
                h.candidate(&c);
            }
        }
    }
}

fn tracker_section(h: &mut Fnv) {
    let settings = Settings::default();
    let fused = FusedDetector::new(settings.detector.clone(), detectors(&settings));
    let config = TrackerConfig::from_settings(
        &settings,
        10_000,
        ScaleHints {
            r_expected: Some(30.0),
            radius_locked: true,
            px_per_mm: Some(1.0),
        },
    )
    .expect("config");
    let mut tracker = Tracker::new(config);
    let emit = |h: &mut Fnv, released: &oosst_core::vision::Released| {
        for item in released.iter() {
            h.sample(&item.sample);
            h.bytes(&[
                u8::from(item.segment_start),
                u8::from(item.interpolated_join),
                u8::from(item.retract_seq.is_some()),
                u8::from(item.started.is_some()),
                u8::from(item.ended.is_some()),
            ]);
        }
    };
    for k in 0..36_u32 {
        let t = f64::from(k) * 0.01;
        let u = 100.0 + 25.0 * libm::sin(2.0 * t) + 2.0 * libm::sin(17.0 * t);
        let v = 80.0 + 15.0 * libm::cos(1.3 * t);
        let params = SynthParams {
            width: 200,
            height: 160,
            u: if k == 20 { u + 20.0 } else { u },
            v,
            r: if (27..29).contains(&k) { 0.0 } else { 30.0 },
            noise_sigma: 3.0,
            seed: 100 + u64::from(k),
            ..SynthParams::default()
        };
        let data = synth::render(&params);
        let frame = LumaFrame::packed(200, 160, &data).expect("frame");
        let released = tracker.process(&frame, i64::from(k) * 10_000, u64::from(k), &fused, None);
        emit(h, &released);
    }
    emit(h, &tracker.flush());
    let c = tracker.counters();
    for v in [c.processed, c.valid, c.rejected, c.spikes, c.segments] {
        h.u64(v);
    }
}

fn targets() -> Vec<Target> {
    TARGETS
        .iter()
        .map(|json| Target::load(json).expect("bundled target"))
        .collect()
}

fn scoring_section(h: &mut Fnv) {
    for target in targets() {
        for i in 0..400_u32 {
            let a = f64::from(i) * 0.731;
            let d = f64::from(i) * 0.157;
            let (x, y) = (d * libm::cos(a), d * libm::sin(a));
            match score_shot(&target, x, y, target.default_projectile_diameter_mm) {
                Ok(s) => {
                    h.bytes(&[s.score_int, u8::from(s.inner_ten)]);
                    h.bytes(&s.score_tenths.to_le_bytes());
                    h.u64(s.distance_um);
                }
                Err(_) => h.bytes(&[0xff]),
            }
        }
    }
}

fn trace() -> Vec<TracePoint> {
    (0..=450_i64)
        .filter(|k| !(205..208).contains(k))
        .map(|k| {
            let t = k as f64 * 0.01;
            TracePoint {
                x_mm: 1.5 * libm::sin(3.1 * t) + 0.4 * libm::sin(11.0 * t) + 0.2,
                y_mm: 1.2 * libm::cos(2.3 * t) - 0.3 * libm::sin(7.0 * t),
                t_us: k * 10_000,
                seq: k as u64,
                break_before: k == 0,
                interpolated_join: false,
            }
        })
        .collect()
}

fn metrics_section(h: &mut Fnv) {
    let target = targets().remove(0);
    let points = trace();
    let params = MetricParams::default();
    let mut rows = Vec::new();
    let mut shots = Vec::new();
    for (number, shot_us) in [(1_u32, 2_500_000_i64), (2, 3_210_000), (3, 4_000_000)] {
        let at = points
            .iter()
            .find(|p| p.t_us == shot_us)
            .copied()
            .expect("sample at the shot");
        let score = score_shot(
            &target,
            at.x_mm,
            at.y_mm,
            target.default_projectile_diameter_mm,
        )
        .expect("score");
        let shot = AnalysisShot {
            x_mm: at.x_mm,
            y_mm: at.y_mm,
            score_int: score.score_int,
            score_tenths: score.score_tenths,
            inner_ten: score.inner_ten,
            counted_int: None,
            counted_tenths: None,
        };
        let previous = (number > 1).then_some(shot_us - 700_000);
        let m = shot_metrics(
            &points,
            &target,
            &shot,
            shot_us,
            previous,
            (0.1, -0.1),
            &params,
        );
        let json = serde_json::to_string(&m).expect("metrics JSON");
        h.text(&json);
        for p in timeline(&points, &target, shot_us) {
            h.f64(p.distance_mm);
            h.opt(p.speed_mm_s);
            h.opt(p.speed_smooth_mm_s);
        }
        for p in shift_curve(&points, &target, shot_us) {
            h.u64(u64::from(p.score_tenths.unwrap_or(u16::MAX)));
        }
        rows.push(MetricRow {
            number,
            metrics: serde_json::from_str(&json).expect("row"),
        });
        shots.push(SessionShot {
            number,
            x_mm: shot.x_mm,
            y_mm: shot.y_mm,
            score_int: shot.score_int,
            score_tenths: shot.score_tenths,
            inner_ten: shot.inner_ten,
            t_us: Some(shot_us),
            series_index: None,
            kind: None,
            run: None,
            series_size: None,
            counted_int: None,
            counted_tenths: None,
        });
    }
    let stats = session_statistics(&shots, &rows, &SessionStatsOptions::default()).expect("stats");
    h.text(&serde_json::to_string(&stats).expect("stats JSON"));
}

fn stream_section(h: &mut Fnv) {
    let records: Vec<Timed<AimRecord>> = trace()
        .iter()
        .take(100)
        .map(|p| Timed {
            t_us: p.t_us,
            record: AimRecord {
                x_mm: p.x_mm as f32,
                y_mm: p.y_mm as f32,
                u_px: (320.0 + 1.7 * p.x_mm) as f32,
                v_px: (240.0 - 1.7 * p.y_mm) as f32,
                r_px_x32: AimRecord::quantize_radius_px(50.0 + p.x_mm),
                conf_x255: AimRecord::quantize_confidence(0.9),
                methods: 3,
                flags: 1,
                frame_seq: p.seq as u16,
            },
        })
        .collect();
    let chunk = AimRecord::encode_chunk(0, &records).expect("chunk");
    h.bytes(&chunk);
}

/// Runs the corpus. The same build of the core gives the same digests on
/// every platform (NFR-MAIN-006).
pub fn run() -> Vec<Section> {
    vec![
        section("luma", luma),
        section("synth", synth_section),
        section("detectors", detector_section),
        section("fusion", fusion_section),
        section("tracker", tracker_section),
        section("scoring", scoring_section),
        section("metrics", metrics_section),
        section("stream", stream_section),
    ]
}

/// The digests as text, one `name=hex` per line.
pub fn report(sections: &[Section]) -> String {
    sections
        .iter()
        .map(|s| format!("{}={:016x}\n", s.name, s.digest))
        .collect()
}
