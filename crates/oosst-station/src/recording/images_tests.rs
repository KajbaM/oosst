//! FR-DATA-011: the size limit, the `tar` file and the refusals.

use super::*;
use oosst_core::dataset::{FrameFormat, FrameRecord};

fn frame(seq: u64, bytes: usize) -> FrameRecord {
    FrameRecord {
        t_us: seq as i64 * 10_000,
        seq,
        width: 8,
        height: 4,
        format: FrameFormat::Grey8,
        exposure_us: 1000,
        bytes: vec![seq as u8; bytes],
    }
}

fn test_folder(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("oosst-images-{name}-{}", uuid::Uuid::now_v7()))
}

/// The files of a `tar` file: name and content.
fn unpack(tar: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut files = Vec::new();
    let mut at = 0;
    while tar[at] != 0 {
        let head = &tar[at..at + BLOCK];
        let text = |from: usize, to: usize| {
            String::from_utf8_lossy(&head[from..to])
                .trim_end_matches(['\0', ' '])
                .to_owned()
        };
        let sum: u32 = head
            .iter()
            .enumerate()
            .map(|(k, byte)| {
                if (148..156).contains(&k) {
                    32
                } else {
                    u32::from(*byte)
                }
            })
            .sum();
        assert_eq!(u32::from_str_radix(&text(148, 154), 8), Ok(sum), "checksum");
        assert_eq!(&head[257..265], b"ustar\x0000", "format");
        let size = usize::from_str_radix(&text(124, 135), 8).expect("size");
        let start = at + BLOCK;
        files.push((text(0, 100), tar[start..start + size].to_vec()));
        at = start + size.div_ceil(BLOCK) * BLOCK;
    }
    assert_eq!(tar.len() - at, 2 * BLOCK, "two empty blocks at the end");
    files
}

/// The recording ends at the first frame that does not fit, has each frame
/// before it, and tells the reason.
#[test]
fn fr_data_011_the_recording_ends_at_the_size_limit() {
    let tap = RecorderTap::limited(1000);
    for seq in 0..5 {
        tap.push_frame(Instant::now(), frame(seq, 300));
    }
    // A small frame after the end does not make a gap in the recording.
    tap.push_frame(Instant::now(), frame(5, 10));
    let folder = test_folder("limit");
    let info = RecordingInfo::default();
    let started = Instant::now();
    let long = Duration::from_secs(60);
    let summary = write_images(&tap, &folder, long, &info, started).expect("recording");
    assert!(started.elapsed() < Duration::from_secs(20), "it ends early");
    assert!(summary.recorded_s < 20.0, "{summary:?}");
    assert_eq!((summary.frames, summary.dropped_frames), (3, 0));
    assert!(summary.size_limit);
    let _ = std::fs::remove_dir_all(&folder);
}

/// The file has the dataset and the bundle, and the single files go away.
/// The dataset has a sound file, because `replay` needs one.
#[test]
fn fr_data_011_the_file_has_the_dataset_and_the_diagnostics() {
    let tap = RecorderTap::limited(LIMIT_BYTES);
    let origin = Instant::now();
    for seq in 0..3 {
        tap.push_frame(origin, frame(seq, 32));
    }
    let folder = test_folder("file");
    let info = RecordingInfo::default();
    let short = Duration::from_millis(10);
    let summary = write_images(&tap, &folder, short, &info, origin).expect("recording");
    assert_eq!((summary.frames, summary.size_limit), (3, false));
    let (samples, rate) = crate::dataset_io::read_flac(&folder.join("audio.flac")).expect("sound");
    assert!(rate > 0 && !samples.is_empty() && samples.iter().all(|sample| *sample == 0.0));
    let frames = std::fs::read(folder.join("frames.raw.zst")).expect("frames");

    let size = pack(&folder, &serde_json::json!({"schema": "test"})).expect("tar file");
    let tar = std::fs::read(folder.join(FILE)).expect("tar file");
    assert_eq!(tar.len() as u64, size);
    let files = unpack(&tar);
    let names: Vec<&str> = files.iter().map(|(name, _)| name.as_str()).collect();
    let expected = [
        "manifest.json",
        "diagnostics.json",
        "audio.flac",
        "frames.raw.zst",
    ];
    assert_eq!(names, expected);
    assert_eq!(files[3].1, frames);
    assert_eq!(
        std::fs::read_dir(&folder).expect("folder").count(),
        1,
        "only the tar file stays"
    );
    remove(&folder).expect("delete");
    remove(&folder).expect("a second delete");
}

#[test]
fn fr_data_011_a_camera_without_frames_gives_no_file() {
    let folder = test_folder("none");
    let tap = RecorderTap::limited(LIMIT_BYTES);
    let short = Duration::from_millis(10);
    let result = write_images(
        &tap,
        &folder,
        short,
        &RecordingInfo::default(),
        Instant::now(),
    );
    assert_eq!(result, Err("the camera delivered no frames".to_owned()));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn fr_data_011_one_recording_runs_at_a_time() {
    let images = ImageRecording::default();
    assert!(images.replace_idle(Status::Recording));
    assert!(!images.replace_idle(Status::Recording));
    images.set(Status::None);
    assert!(images.replace_idle(Status::Recording));
}
