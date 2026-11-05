//! On-demand debug outputs (FR-DET-012, docs/08 §8.2).

use super::binary::BitMask;
use super::d1::D1;
use super::d2::D2;
use super::d3::D3;
use super::debug::*;
use super::fusion::FusedDetector;
use super::live_d1::LiveD1;
use super::synth::SynthParams;
use super::testutil::Image;
use super::types::{Detector, Hints, Method};
use super::{ScaleHints, Tracker, TrackerConfig};
use crate::settings::Settings;

fn cascade(settings: &Settings) -> FusedDetector {
    FusedDetector::new(
        settings.detector.clone(),
        vec![
            Box::new(LiveD1::new(settings.d1.clone(), None)),
            Box::new(D2::from_settings(settings)),
            Box::new(D3::from_settings(settings)),
        ],
    )
}

fn disk() -> (SynthParams, Image) {
    let p = SynthParams {
        u: 301.3,
        v: 222.7,
        seed: 5,
        ..SynthParams::default()
    };
    let image = Image::render(&p);
    (p, image)
}

#[test]
fn fr_det_012_mask_thumbnail_downscales_with_any_pixel_set() {
    let mut mask = BitMask::default();
    mask.reset(10, 4);
    mask.set(0, 0);
    mask.set(9, 3);
    let roi = super::Roi {
        x0: 5,
        y0: 6,
        x1: 15,
        y1: 10,
    };
    let thumb = MaskThumbnail::from_mask(&mask, roi, 4);
    assert_eq!((thumb.scale, thumb.width, thumb.height), (3, 4, 2));
    assert_eq!(thumb.data, [255, 0, 0, 0, 0, 0, 0, 255]);
    assert_eq!(thumb.roi, roi);
    // 0 selects the default side; an empty mask gives no pixels.
    let full = MaskThumbnail::from_mask(&mask, roi, 0);
    assert_eq!((full.scale, full.width), (1, 10));
    let empty = MaskThumbnail::from_mask(&BitMask::default(), roi, 4);
    assert!(empty.data.is_empty() && empty.scale == 1);
}

#[test]
fn fr_det_012_no_debug_data_without_a_request() {
    let settings = Settings::default();
    let fused = cascade(&settings);
    let (_, image) = disk();
    let frame = image.frame();
    fused.run(&frame, &frame.full_roi(), &Hints::default());
    assert!(fused.take_debug().is_none());
}

#[test]
fn fr_det_012_all_outputs_for_the_default_cascade() {
    let settings = Settings::default();
    let fused = cascade(&settings);
    let (p, image) = disk();
    let frame = image.frame();
    let plain = fused.run(&frame, &frame.full_roi(), &Hints::default());
    fused.request_debug(DebugRequest::ALL);
    let out = fused.run(&frame, &frame.full_roi(), &Hints::default());
    // The debug request does not change the result.
    assert_eq!(out, plain);
    let debug = fused.take_debug().expect("debug frame");
    assert!(fused.take_debug().is_none(), "one take ends the request");
    assert_eq!(debug.request, DebugRequest::ALL);
    assert_eq!(debug.calls.len(), 1);
    let call = &debug.calls[0];
    assert_eq!(call.roi, frame.full_roi());
    assert_eq!(call.fused, out.fused);
    assert_eq!(call.methods, Method::D1.bit() | Method::D2.bit());
    let methods: Vec<Method> = call.per_method.iter().map(|m| m.method).collect();
    assert_eq!(methods, [Method::D1, Method::D2]);
    // D1: the mask thumbnail is at most 160 px and shows the disk.
    let mask = call.per_method[0].detail.mask.as_ref().expect("mask");
    assert!(mask.width <= DEFAULT_MASK_MAX_SIDE && mask.height <= DEFAULT_MASK_MAX_SIDE);
    let at = |u: f64, v: f64| {
        let (x, y) = (u as u32 / mask.scale, v as u32 / mask.scale);
        mask.data[(y * mask.width + x) as usize]
    };
    assert_eq!(at(p.u, p.v), 255);
    assert_eq!(at(20.0, 20.0), 0);
    // D2: edge points on the circle, most of them inliers.
    let edges = &call.per_method[1].detail.edges;
    assert!(edges.len() >= 50, "{} edges", edges.len());
    assert!(edges.iter().filter(|e| e.inlier).count() * 10 >= edges.len() * 9);
    for e in edges.iter().filter(|e| e.inlier) {
        let r = libm::hypot(e.u - p.u, e.v - p.v);
        assert!((r - p.r).abs() < 1.5, "edge at r = {r}");
    }
    // The candidates of each method are there, and all of it serialises.
    assert_eq!(call.per_method[0].candidates, out.per_method[0].candidates);
    let json = serde_json::to_value(&debug).unwrap();
    assert_eq!(json["calls"][0]["per_method"][1]["method"], "D2");
    assert!(
        json["calls"][0]["per_method"][1]["edges"]
            .as_array()
            .unwrap()
            .len()
            >= 50
    );
    assert!(json["calls"][0]["per_method"][0]["mask"]["data"].is_array());
}

#[test]
fn fr_det_012_a_request_without_extras_gives_only_the_vectors() {
    let settings = Settings::default();
    let fused = cascade(&settings);
    let (_, image) = disk();
    let frame = image.frame();
    fused.request_debug(DebugRequest::default());
    fused.run(&frame, &frame.full_roi(), &Hints::default());
    let debug = fused.take_debug().unwrap();
    for m in &debug.calls[0].per_method {
        assert!(m.detail.edges.is_empty() && m.detail.mask.is_none());
        assert!(!m.candidates.is_empty());
    }
}

#[test]
fn fr_det_012_plain_d1_gives_the_same_mask_as_live_d1() {
    let settings = Settings::default();
    let (_, image) = disk();
    let frame = image.frame();
    let roi = frame.full_roi();
    let hints = Hints::default();
    let live = LiveD1::new(settings.d1.clone(), None);
    live.detect(&frame, &roi, &hints);
    let a = live.debug_detail(&frame, &roi, &hints, &DebugRequest::ALL);
    let b = D1::new(settings.d1.clone()).debug_detail(&frame, &roi, &hints, &DebugRequest::ALL);
    assert!(a.mask.is_some());
    assert_eq!(a.mask, b.mask);
    let none = D1::new(settings.d1).debug_detail(&frame, &roi, &hints, &DebugRequest::default());
    assert_eq!(none, DetectorDebug::default());
}

#[test]
fn fr_det_012_tracker_frames_are_recorded_with_their_track_roi() {
    let settings = Settings::default();
    let fused = cascade(&settings);
    let config = TrackerConfig::from_settings(
        &settings,
        10_000,
        ScaleHints {
            r_expected: Some(50.0),
            radius_locked: true,
            px_per_mm: Some(1.7),
        },
    )
    .unwrap();
    let mut tracker = Tracker::new(config);
    for k in 0..4_i64 {
        let p = SynthParams {
            u: 300.0 + k as f64,
            v: 240.0,
            seed: k as u64,
            ..SynthParams::default()
        };
        let image = Image::render(&p);
        let frame = image.frame();
        if k == 3 {
            fused.request_debug(DebugRequest::ALL);
        }
        tracker.process(&frame, k * 10_000, k as u64, &fused, None);
    }
    let debug = fused.take_debug().unwrap();
    let report = tracker.last_frame().unwrap();
    assert_eq!(debug.calls.len(), 1, "track mode: one call");
    assert_eq!(debug.calls[0].roi, report.roi);
    assert_eq!(debug.calls[0].predicted, report.predicted);
    assert!(report.roi.width() < 640);
}
