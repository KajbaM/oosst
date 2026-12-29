//! `oosst-station check-images <DIR>` (FR-DATA-012, docs/19 §3.2): runs the
//! detection of the station on the frames of a dataset, for example the
//! camera images of a user (FR-DATA-011). It tells where the station found
//! the target, where it did not, and why.
//!
//! It uses the decoder, the detectors and the tracker of the camera
//! pipeline (A2), with the settings and the scale of the recording. It
//! starts no station and changes no data of the user. The speed of the
//! computer has no effect on the result.

use super::luma::{decode_luma_into, FrameGeometry};
use oosst_core::dataset::{FrameFormat, FrameRecord};
use oosst_core::settings::Settings;

use oosst_core::vision::{
    flags, AimSample, LumaFrame, ScaleHints, Tracker, TrackerConfig, FAINT_CONFIDENCE,
};
use serde_json::Value;
use std::fmt::Write as _;
use std::path::Path;

/// The most images that the command writes: the first frame of each time
/// without a target.
const IMAGES: usize = 20;
/// The grey levels of the report use each pixel of every 8th row.
const ROW_STEP: usize = 8;

/// The result of one frame. A damaged frame has no sample.
#[derive(Clone, Copy)]
struct Checked {
    t_us: i64,
    seq: u64,
    refused: Option<&'static str>,
    sample: Option<AimSample>,
}

/// Frames in a row in which the station did not find the target.
struct Gap {
    from: usize,
    to: usize,
}

fn json(path: &Path) -> Result<Value, String> {
    let text =
        std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))
}

/// The settings and the scale of the recording. A dataset without the
/// diagnostics bundle has the default settings, and the scale of its
/// calibration.
fn conditions(folder: &Path) -> Result<(Settings, ScaleHints), String> {
    let bundle = folder.join("diagnostics.json");
    if bundle.is_file() {
        let bundle = json(&bundle)?;
        let settings = serde_json::from_value(bundle["settings"]["app"].clone())
            .map_err(|error| format!("diagnostics.json: settings: {error}"))?;
        let scale = &bundle["diagnostics"]["camera"]["performance"]["tracker_scale"];
        let scale = serde_json::from_value(scale.clone()).unwrap_or_default();
        return Ok((settings, scale));
    }
    let scale = &json(&folder.join("manifest.json"))?["calibration"]["scale"];
    let px_per_mm = scale["s_locked"].as_f64();
    let r_expected = px_per_mm
        .zip(scale["r_ref_mm"].as_f64())
        .map(|(s, r)| s * r);
    let hints = ScaleHints {
        r_expected,
        radius_locked: r_expected.is_some(),
        px_per_mm,
    };
    Ok((Settings::default(), hints))
}

/// The FourCC and the bytes per row of a recorded frame.
fn layout(frame: &FrameRecord) -> (&'static str, u32) {
    let rows = frame.height.max(1);
    let row = |rows: u32| u32::try_from(frame.bytes.len()).unwrap_or(0) / rows;
    match frame.format {
        FrameFormat::Grey8 => ("GREY", row(rows)),
        FrameFormat::Y16 => ("Y16 ", row(rows)),
        FrameFormat::Yuyv => ("YUYV", row(rows)),
        FrameFormat::Uyvy => ("UYVY", row(rows)),
        // The colour planes have half of the rows of the luma plane.
        FrameFormat::Nv12 => ("NV12", row(rows + rows / 2)),
        FrameFormat::I420 => ("YU12", row(rows + rows / 2)),
        FrameFormat::Mjpeg => ("MJPG", 0),
    }
}

fn decode(frame: &FrameRecord, y16_bits: u8, luma: &mut Vec<u8>) -> Result<(), String> {
    let (fourcc, stride) = layout(frame);
    let geometry = FrameGeometry {
        width: frame.width,
        height: frame.height,
        stride,
        fourcc,
        y16_bits,
    };
    decode_luma_into(&frame.bytes, &geometry, luma)
}

/// Why the tracker did not use the frame. A disc with almost no confidence
/// is noise, so the image has no disc (FR-DET-014).
fn reason(sample: &AimSample) -> Option<&'static str> {
    if sample.is_valid() {
        return None;
    }
    let faint = f64::from(sample.conf) / 255.0 < FAINT_CONFIDENCE;
    if faint && sample.flags & flags::REJ_CONFIDENCE != 0 {
        return Some("no disc");
    }
    let reasons = [
        (flags::REJ_NO_CANDIDATE, "no disc"),
        (flags::REJ_RADIUS, "wrong radius"),
        (flags::REJ_CONFIDENCE, "low confidence"),
        (flags::REJ_JUMP, "jump"),
        (flags::SPIKE, "spike"),
    ];
    let found = reasons.iter().find(|(bit, _)| sample.flags & bit != 0);
    Some(found.map_or("other", |(_, text)| text))
}

/// The median frame period, µs.
fn period_us(frames: &[FrameRecord]) -> i64 {
    let mut steps: Vec<i64> = frames.windows(2).map(|w| w[1].t_us - w[0].t_us).collect();
    steps.sort_unstable();
    steps.get(steps.len() / 2).copied().unwrap_or(0).max(1)
}

/// Runs the tracker on each frame, in order.
fn track(frames: &[FrameRecord], settings: &Settings, scale: ScaleHints) -> Vec<Checked> {
    let Some(first) = frames.first() else {
        return Vec::new();
    };
    let scale = scale.with_limits(&settings.d1, first.width);
    let config = TrackerConfig::from_settings(settings, period_us(frames), scale);
    // Invariant: the settings are valid, and the period is at least 1 µs.
    let mut tracker = Tracker::new(config.expect("tracker configuration"));
    let detector = super::vision_loop::build_detector(settings);
    let search = oosst_core::vision::search::FrameSearch::from_settings(settings);
    let mut luma = Vec::new();
    let mut out: Vec<Checked> = Vec::with_capacity(frames.len());
    let note = |out: &mut Vec<Checked>, sample: AimSample| {
        // The tracker releases a sample one frame later (docs/08 §6.2).
        if let Some(entry) = out.iter_mut().rev().find(|entry| entry.seq == sample.seq) {
            entry.refused = reason(&sample);
            entry.sample = Some(sample);
        }
    };
    for frame in frames {
        let decoded = decode(frame, settings.camera.y16_bits, &mut luma);
        out.push(Checked {
            t_us: frame.t_us,
            seq: frame.seq,
            refused: Some(if decoded.is_ok() { "other" } else { "damaged" }),
            sample: None,
        });
        let view = LumaFrame::packed(frame.width, frame.height, &luma);
        if let (Ok(()), Some(view)) = (decoded, view) {
            let search = search.with(&detector);
            let released = tracker.process(&view, frame.t_us, frame.seq, &detector, Some(&search));
            for item in released.iter() {
                note(&mut out, item.sample);
            }
        }
    }
    for item in tracker.flush().iter() {
        note(&mut out, item.sample);
    }
    out
}

fn gaps(checked: &[Checked]) -> Vec<Gap> {
    let mut gaps: Vec<Gap> = Vec::new();
    for (at, _) in checked
        .iter()
        .enumerate()
        .filter(|(_, frame)| frame.refused.is_some())
    {
        match gaps.last_mut() {
            Some(gap) if gap.to + 1 == at => gap.to = at,
            _ => gaps.push(Gap { from: at, to: at }),
        }
    }
    gaps
}

/// The number of frames for each reason, the largest number first.
fn reasons(checked: &[Checked]) -> String {
    let mut counts: Vec<(usize, &str)> = Vec::new();
    for reason in checked.iter().filter_map(|frame| frame.refused) {
        match counts.iter_mut().find(|(_, text)| *text == reason) {
            Some((count, _)) => *count += 1,
            None => counts.push((1, reason)),
        }
    }
    counts.sort_by(|a, b| b.cmp(a));
    let parts: Vec<String> = counts
        .iter()
        .map(|(count, reason)| format!("{reason} {count}"))
        .collect();
    parts.join(", ")
}

/// The value at `part` (0 to 1) of the sorted values.
fn quantile<T: Copy + PartialOrd>(values: &mut [T], part: f64) -> Option<T> {
    values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(core::cmp::Ordering::Equal));
    let last = values.len().checked_sub(1)?;
    values.get((last as f64 * part).round() as usize).copied()
}

/// The light of one frame: its dark and bright grey levels and its noise.
fn light(frame: &FrameRecord, y16_bits: u8) -> Option<String> {
    let mut luma = Vec::new();
    decode(frame, y16_bits, &mut luma).ok()?;
    let view = LumaFrame::packed(frame.width, frame.height, &luma)?;
    let area = view.full_roi();
    let noise = oosst_core::vision::denoise::noise_level(&view, &area);
    let rows = luma.chunks_exact(frame.width as usize).step_by(ROW_STEP);
    let mut levels: Vec<u8> = rows.flatten().copied().collect();
    let (dark, middle, bright) = (
        quantile(&mut levels, 0.05)?,
        quantile(&mut levels, 0.5)?,
        quantile(&mut levels, 0.95)?,
    );
    Some(format!(
        "grey levels {dark} (dark) {middle} (middle) {bright} (bright), noise {noise}"
    ))
}

/// The text of the console.
fn report(frames: &[FrameRecord], checked: &[Checked], settings: &Settings) -> String {
    let mut text = String::new();
    let (Some(first), Some(last)) = (frames.first(), frames.last()) else {
        return "The dataset has no frames.\n".to_owned();
    };
    let seconds = |t_us: i64| (t_us - first.t_us) as f64 / 1e6;
    let _ = writeln!(
        text,
        "{} frames, {}x{} {:?}, {:.1} s, {:.1} frames/s",
        frames.len(),
        first.width,
        first.height,
        first.format,
        seconds(last.t_us),
        1e6 / period_us(frames) as f64
    );
    if let Some(light) = light(&frames[frames.len() / 2], settings.camera.y16_bits) {
        let _ = writeln!(text, "Image in the middle of the recording: {light}");
    }
    let mut radii: Vec<f32> = checked
        .iter()
        .filter(|frame| frame.refused.is_none())
        .filter_map(|frame| frame.sample.map(|sample| sample.r_px))
        .collect();
    let _ = writeln!(
        text,
        "Target found in {} of {} frames ({:.1} %)",
        radii.len(),
        checked.len(),
        radii.len() as f64 * 100.0 / checked.len() as f64
    );
    if let (Some(low), Some(middle), Some(high)) = (
        quantile(&mut radii, 0.05),
        quantile(&mut radii, 0.5),
        quantile(&mut radii, 0.95),
    ) {
        let _ = writeln!(
            text,
            "Radius {middle:.1} px ({:.2} % of the image width), 90 % of the frames {low:.1} to {high:.1} px",
            f64::from(middle) * 100.0 / f64::from(first.width)
        );
    }
    let gaps = gaps(checked);
    if !gaps.is_empty() {
        let _ = writeln!(text, "Not found: {}", reasons(checked));
    }
    for gap in gaps.iter().take(IMAGES) {
        let frames = &checked[gap.from..=gap.to];
        let _ = writeln!(
            text,
            "  {:.2} s to {:.2} s: {} frames ({})",
            seconds(frames[0].t_us),
            seconds(frames[frames.len() - 1].t_us),
            frames.len(),
            reasons(frames)
        );
    }
    if gaps.len() > IMAGES {
        let _ = writeln!(text, "  and {} more times", gaps.len() - IMAGES);
    }
    text
}

/// One line for each frame.
fn table(checked: &[Checked]) -> String {
    let mut text = "t_us,seq,found,u_px,v_px,r_px,confidence,reason\n".to_owned();
    for frame in checked {
        let _ = write!(text, "{},{},", frame.t_us, frame.seq);
        let _ = write!(text, "{},", u8::from(frame.refused.is_none()));
        let _ = match frame.sample.filter(|sample| sample.u_px.is_finite()) {
            Some(s) => write!(
                text,
                "{:.2},{:.2},{:.2},{:.2},",
                s.u_px,
                s.v_px,
                s.r_px,
                f32::from(s.conf) / 255.0
            ),
            None => write!(text, ",,,,"),
        };
        let _ = writeln!(text, "{}", frame.refused.unwrap_or(""));
    }
    text
}

/// Checks the dataset in `folder` and returns the report. With `out`, it
/// also writes `frames.csv` and an image (`.pgm`) of the first frame of
/// each time without a target.
pub fn run(folder: &Path, out: Option<&Path>) -> Result<String, String> {
    let (settings, scale) = conditions(folder)?;
    let frames = crate::dataset_io::read_frames(&folder.join("frames.raw.zst"))?;
    let checked = track(&frames, &settings, scale);
    if let Some(out) = out {
        let write = |name: &str, bytes: &[u8]| {
            std::fs::write(out.join(name), bytes).map_err(|error| format!("{name}: {error}"))
        };
        std::fs::create_dir_all(out).map_err(|error| format!("{}: {error}", out.display()))?;
        write("frames.csv", table(&checked).as_bytes())?;
        let mut luma = Vec::new();
        for gap in gaps(&checked).iter().take(IMAGES) {
            let frame = &frames[gap.from];
            if decode(frame, settings.camera.y16_bits, &mut luma).is_ok() {
                let mut image = format!("P5\n{} {}\n255\n", frame.width, frame.height).into_bytes();
                image.extend_from_slice(&luma);
                write(&format!("frame-{}.pgm", frame.seq), &image)?;
            }
        }
    }
    Ok(report(&frames, &checked, &settings))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(format: FrameFormat, bytes: Vec<u8>) -> FrameRecord {
        FrameRecord {
            t_us: 0,
            seq: 0,
            width: 4,
            height: 2,
            format,
            exposure_us: 0,
            bytes,
        }
    }

    /// The report names each time without a target with its reasons.
    #[test]
    fn fr_data_012_the_report_shows_each_time_without_a_target() {
        let refused = [
            None,
            Some("no disc"),
            Some("no disc"),
            Some("jump"),
            None,
            Some("damaged"),
        ];
        let checked: Vec<Checked> = (0..)
            .zip(refused)
            .map(|(seq, refused)| Checked {
                t_us: seq * 10_000,
                seq: seq as u64,
                refused,
                sample: None,
            })
            .collect();
        let frames: Vec<FrameRecord> = (0..6)
            .map(|seq| FrameRecord {
                t_us: seq * 10_000,
                seq: seq as u64,
                ..frame(FrameFormat::Grey8, vec![50; 8])
            })
            .collect();
        let text = report(&frames, &checked, &Settings::default());
        for line in [
            "6 frames, 4x2 Grey8, 0.1 s, 100.0 frames/s",
            "Not found: no disc 2, jump 1, damaged 1",
            "  0.01 s to 0.03 s: 3 frames (no disc 2, jump 1)",
            "  0.05 s to 0.05 s: 1 frames (damaged 1)",
        ] {
            assert!(text.lines().any(|found| found == line), "{line}: {text}");
        }
        let table = table(&checked);
        assert_eq!(table.lines().count(), 7);
        assert_eq!(table.lines().nth(2), Some("10000,1,0,,,,,no disc"));
    }

    /// The camera can add bytes to each row. The record has only its bytes.
    #[test]
    fn fr_data_012_the_length_of_a_frame_gives_the_length_of_its_rows() {
        let grey = frame(FrameFormat::Grey8, vec![1, 2, 3, 4, 0, 0, 5, 6, 7, 8, 0, 0]);
        assert_eq!(layout(&grey), ("GREY", 6));
        let mut luma = Vec::new();
        assert_eq!(decode(&grey, 0, &mut luma), Ok(()));
        assert_eq!(luma, [1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(layout(&frame(FrameFormat::Nv12, vec![0; 12])), ("NV12", 4));
        assert_eq!(layout(&frame(FrameFormat::Yuyv, vec![0; 16])), ("YUYV", 8));
    }

    /// Without the diagnostics bundle, the scale of the calibration counts.
    #[test]
    fn fr_data_012_the_recording_gives_the_settings_and_the_scale() {
        let folder = std::env::temp_dir().join(format!("oosst-check-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(&folder).expect("folder");
        let write = |name: &str, value: Value| {
            std::fs::write(folder.join(name), value.to_string()).expect("file");
        };
        write(
            "manifest.json",
            serde_json::json!({"calibration": {"scale": {"s_locked": 2.0, "r_ref_mm": 30.0}}}),
        );
        let (settings, scale) = conditions(&folder).expect("conditions");
        assert_eq!(settings, Settings::default());
        assert_eq!((scale.r_expected, scale.radius_locked), (Some(60.0), true));

        let mut app = Settings::default();
        app.d1.k_open += 2;
        write(
            "diagnostics.json",
            serde_json::json!({
                "settings": {"app": app},
                "diagnostics": {"camera": {"performance": {"tracker_scale":
                    {"r_expected": null, "radius_locked": false, "px_per_mm": null}}}},
            }),
        );
        let (settings, scale) = conditions(&folder).expect("conditions");
        assert_eq!((settings, scale), (app, ScaleHints::default()));
        let _ = std::fs::remove_dir_all(&folder);
    }
}
