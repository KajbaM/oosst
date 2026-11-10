//! Debug outputs of the camera pipeline on demand (FR-DET-012, docs/08
//! §8.2, docs/17 §3.5.3).
//!
//! A WebSocket client asks for a debug mode with `preview.config`. The
//! union of the client modes is one atomic value that the vision thread
//! reads once per frame. When it is 0, the vision thread does no debug
//! work. When it is set, the vision thread arms the fused detector for
//! the frame and sends the [`DebugFrame`] to the preview thread through a
//! bounded drop-oldest queue (A4, A10). The preview thread sends the
//! newest frame at the preview cadence as a `preview.debug` message and
//! encodes the threshold mask as PNG at no more than 5 fps.

use base64::Engine as _;
use oosst_core::vision::debug::{DebugFrame, DebugRequest, MaskThumbnail};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    sync::{
        atomic::{AtomicU64, AtomicU8, Ordering},
        Mutex, OnceLock, PoisonError,
    },
    time::Duration,
};

/// Shortest time between two mask PNGs (5 fps, docs/08 §8.2).
pub const MASK_INTERVAL: Duration = Duration::from_millis(200);
/// Capacity of the queue from the vision thread to the preview thread.
pub const QUEUE_FRAMES: usize = 4;

const ARMED: u8 = 1;
const EDGES: u8 = 2;
const MASK: u8 = 4;

/// A debug view mode of `preview.config` (docs/08 §8.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DebugMode {
    /// The image only: no debug data.
    Raw,
    Roi,
    /// `edges+fit`: D2 edge points and the fitted circle.
    Edges,
    Mask,
    All,
}

impl DebugMode {
    /// The mode for a `preview.config` `debug` value (`none` is `raw`).
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "none" | "raw" => Self::Raw,
            "roi" => Self::Roi,
            "edges" | "edges+fit" => Self::Edges,
            "mask" => Self::Mask,
            "all" => Self::All,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Raw => "raw",
            Self::Roi => "roi",
            Self::Edges => "edges+fit",
            Self::Mask => "mask",
            Self::All => "all",
        }
    }

    fn bits(self) -> u8 {
        match self {
            Self::Raw => 0,
            Self::Roi => ARMED,
            Self::Edges => ARMED | EDGES,
            Self::Mask => ARMED | MASK,
            Self::All => ARMED | EDGES | MASK,
        }
    }
}

/// Sends one `preview.debug` message: frame time (µs) and data.
pub type Publisher = Box<dyn Fn(i64, Value) + Send + Sync>;

/// The debug modes of all clients and the one flag that arms the vision
/// thread.
#[derive(Default)]
pub struct DebugDemand {
    /// Union of the client mode bits; 0 means no debug work.
    bits: AtomicU8,
    clients: Mutex<BTreeMap<u64, u8>>,
    next_client: AtomicU64,
    publisher: OnceLock<Publisher>,
}

impl DebugDemand {
    /// Registers one client in mode `raw`. Dropping the handle removes
    /// the client mode.
    pub fn client(&self) -> DebugClient<'_> {
        DebugClient {
            demand: self,
            key: self.next_client.fetch_add(1, Ordering::Relaxed),
        }
    }

    /// The request for the next frame, or `None` when no client asks for
    /// debug data. It reads one atomic value.
    pub fn request(&self) -> Option<DebugRequest> {
        let bits = self.bits.load(Ordering::Relaxed);
        (bits != 0).then_some(DebugRequest {
            edges: bits & EDGES != 0,
            mask: bits & MASK != 0,
            mask_max_side: oosst_core::vision::debug::DEFAULT_MASK_MAX_SIDE,
        })
    }

    pub fn set_publisher(&self, publisher: Publisher) {
        let _ = self.publisher.set(publisher);
    }

    fn update(&self, key: u64, bits: u8) {
        let mut clients = self.clients.lock().unwrap_or_else(PoisonError::into_inner);
        if bits == 0 {
            clients.remove(&key);
        } else {
            clients.insert(key, bits);
        }
        let union = clients.values().fold(0, |union, bits| union | bits);
        self.bits.store(union, Ordering::Relaxed);
    }
}

/// The debug mode of one WebSocket client.
pub struct DebugClient<'a> {
    demand: &'a DebugDemand,
    key: u64,
}

impl DebugClient<'_> {
    pub fn set(&self, mode: DebugMode) {
        self.demand.update(self.key, mode.bits());
    }
}

impl Drop for DebugClient<'_> {
    fn drop(&mut self) {
        self.demand.update(self.key, 0);
    }
}

/// The debug data of one frame, from the vision thread.
pub struct DebugItem {
    /// Driver sequence number of the frame.
    pub seq: u64,
    /// Frame time on the session clock, µs.
    pub t_us: i64,
    pub width: u32,
    pub height: u32,
    pub frame: DebugFrame,
}

/// Debug channel counters (A10).
#[derive(Default)]
pub struct DebugCounters {
    /// Frames with debug collection on the vision thread.
    pub frames: AtomicU64,
    /// Frames removed from the full queue (drop-oldest).
    pub dropped: AtomicU64,
    /// Frames replaced by a newer frame before the preview cadence.
    pub superseded: AtomicU64,
    pub sent: AtomicU64,
    /// Mask PNGs sent.
    pub masks: AtomicU64,
}

impl DebugCounters {
    pub fn to_json(&self) -> Value {
        let load = |counter: &AtomicU64| counter.load(Ordering::Relaxed);
        json!({"frames": load(&self.frames), "dropped": load(&self.dropped),
            "superseded": load(&self.superseded), "sent": load(&self.sent),
            "masks": load(&self.masks)})
    }
}

/// The preview thread side: the newest frame and the mask rate limit.
#[derive(Default)]
pub struct DebugOutput {
    pending: Option<DebugItem>,
    last_mask: Option<Duration>,
}

impl DebugOutput {
    /// Takes the queued frames and keeps the newest one.
    pub fn collect(
        &mut self,
        queue: &crossbeam_queue::ArrayQueue<DebugItem>,
        counters: &DebugCounters,
    ) {
        while let Some(item) = queue.pop() {
            if self.pending.replace(item).is_some() {
                counters.superseded.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    pub fn has_pending(&self) -> bool {
        self.pending.is_some()
    }

    /// Sends the newest frame, with the mask PNG when 200 ms have passed
    /// since the last one. `now` is the pipeline time. `centres` gives the
    /// calibrated centres for the frame (docs/08 §8.2).
    pub fn publish(
        &mut self,
        now: Duration,
        demand: &DebugDemand,
        counters: &DebugCounters,
        centres: impl FnOnce(&DebugItem) -> Value,
    ) {
        let Some(item) = self.pending.take() else {
            return;
        };
        let mask_due = self
            .last_mask
            .is_none_or(|last| now.saturating_sub(last) >= MASK_INTERVAL);
        let centres = centres(&item);
        let (t_us, data, masked) = message(item, mask_due, centres);
        if masked {
            self.last_mask = Some(now);
            counters.masks.fetch_add(1, Ordering::Relaxed);
        }
        if let Some(publisher) = demand.publisher.get() {
            publisher(t_us, data);
        }
        counters.sent.fetch_add(1, Ordering::Relaxed);
    }
}

/// The `preview.debug` data of one frame. Without `with_mask`, the mask
/// thumbnails are left out. `centres` holds the calibrated centre
/// crosshairs in raw pixels. Returns the frame time, the data and whether
/// the data has a mask PNG.
pub fn message(mut item: DebugItem, with_mask: bool, centres: Value) -> (i64, Value, bool) {
    // Take the raw thumbnails out first, so the JSON has no mask bytes.
    let masks: Vec<Vec<Option<MaskThumbnail>>> = item
        .frame
        .calls
        .iter_mut()
        .map(|call| {
            call.per_method
                .iter_mut()
                .map(|method| method.detail.mask.take())
                .collect()
        })
        .collect();
    let mut calls = serde_json::to_value(&item.frame.calls).unwrap_or(Value::Null);
    let mut masked = false;
    for (call, masks) in calls.as_array_mut().into_iter().flatten().zip(masks) {
        let methods = call.get_mut("per_method").and_then(Value::as_array_mut);
        for (method, mask) in methods.into_iter().flatten().zip(masks) {
            let Some(object) = method.as_object_mut() else {
                continue;
            };
            object.remove("mask");
            if let Some(mask) = mask.filter(|_| with_mask) {
                let png = encode_png(mask.width, mask.height, &mask.data);
                object.insert(
                    "mask".to_owned(),
                    json!({"roi": mask.roi, "scale": mask.scale, "width": mask.width,
                        "height": mask.height,
                        "png": base64::engine::general_purpose::STANDARD.encode(png)}),
                );
                masked = true;
            }
        }
    }
    let data = json!({"frame_seq": item.seq, "w": item.width, "h": item.height,
        "request": item.frame.request, "calls": calls, "centres": centres});
    (item.t_us, data, masked)
}

/// An 8-bit greyscale PNG of `width × height` bytes.
pub fn encode_png(width: u32, height: u32, gray: &[u8]) -> Vec<u8> {
    let row = width as usize;
    let mut raw = Vec::with_capacity((row + 1) * height as usize);
    for line in gray.chunks(row.max(1)).take(height as usize) {
        raw.push(0); // filter type: none
        raw.extend_from_slice(line);
    }
    let mut header = Vec::with_capacity(13);
    header.extend_from_slice(&width.to_be_bytes());
    header.extend_from_slice(&height.to_be_bytes());
    header.extend_from_slice(&[8, 0, 0, 0, 0]);
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    for (kind, body) in [
        (b"IHDR", header),
        (b"IDAT", miniz_oxide::deflate::compress_to_vec_zlib(&raw, 6)),
        (b"IEND", Vec::new()),
    ] {
        png.extend_from_slice(&(body.len() as u32).to_be_bytes());
        let start = png.len();
        png.extend_from_slice(kind);
        png.extend_from_slice(&body);
        let crc = crc32(&png[start..]);
        png.extend_from_slice(&crc.to_be_bytes());
    }
    png
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::*;
    use oosst_core::vision::debug::{DetectionDebug, DetectorDebug, MethodDebug};
    use oosst_core::vision::{Method, Roi};

    fn item(mask: bool) -> DebugItem {
        let roi = Roi {
            x0: 10,
            y0: 20,
            x1: 110,
            y1: 120,
        };
        let thumbnail = MaskThumbnail {
            roi,
            scale: 4,
            width: 25,
            height: 25,
            data: vec![255; 625],
        };
        DebugItem {
            seq: 7,
            t_us: 1_000,
            width: 640,
            height: 480,
            frame: DebugFrame {
                request: DebugRequest::ALL,
                calls: vec![DetectionDebug {
                    roi,
                    predicted: Some((60.0, 70.0)),
                    fused: None,
                    methods: 1,
                    per_method: vec![MethodDebug {
                        method: Method::D1,
                        candidates: Vec::new(),
                        detail: DetectorDebug {
                            edges: Vec::new(),
                            mask: mask.then_some(thumbnail),
                        },
                    }],
                }],
            },
        }
    }

    #[test]
    fn fr_det_012_no_debug_request_without_a_client_mode() {
        let demand = DebugDemand::default();
        assert_eq!(demand.request(), None);
        let (first, second) = (demand.client(), demand.client());
        first.set(DebugMode::Raw);
        assert_eq!(demand.request(), None, "raw is the image only");
        first.set(DebugMode::Edges);
        second.set(DebugMode::Mask);
        let request = demand.request().expect("armed");
        assert!(request.edges && request.mask);
        drop(second);
        assert!(!demand.request().expect("armed").mask);
        first.set(DebugMode::parse("none").expect("none"));
        assert_eq!(demand.request(), None);
        first.set(DebugMode::All);
        drop(first);
        assert_eq!(demand.request(), None, "a closed client disarms");
        assert_eq!(DebugMode::parse("edges+fit"), Some(DebugMode::Edges));
        assert_eq!(DebugMode::parse("blur"), None);
    }

    #[test]
    fn fr_det_012_debug_message_carries_vectors_and_a_png_mask() {
        let centres = json!([{"target_id": "issf_10m_air_pistol", "u": 320.5, "v": 239.5}]);
        let (t_us, data, masked) = message(item(true), true, centres.clone());
        assert!(masked);
        assert_eq!(data["centres"], centres, "calibrated centre crosshair");
        assert_eq!(t_us, 1_000);
        assert_eq!(
            (data["frame_seq"].as_u64(), data["w"].as_u64()),
            (Some(7), Some(640))
        );
        let call = &data["calls"][0];
        assert_eq!(call["roi"]["x1"], 110);
        assert_eq!(call["predicted"], json!([60.0, 70.0]));
        let mask = &call["per_method"][0]["mask"];
        assert_eq!(
            (mask["scale"].as_u64(), mask["width"].as_u64()),
            (Some(4), Some(25))
        );
        assert!(mask.get("data").is_none(), "no raw mask bytes");
        let png = base64::engine::general_purpose::STANDARD
            .decode(mask["png"].as_str().expect("png"))
            .expect("base64");
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(&png[12..16], b"IHDR");
        assert_eq!(&png[16..24], &[0, 0, 0, 25, 0, 0, 0, 25]);
        assert_eq!(crc32(b"IEND"), 0xAE42_6082);
        assert!(png.ends_with(&[0xAE, 0x42, 0x60, 0x82]));
        let (_, data, masked) = message(item(true), false, json!([]));
        assert!(!masked);
        assert!(data["calls"][0]["per_method"][0].get("mask").is_none());
    }

    #[test]
    fn fr_det_012_mask_png_is_limited_to_5_fps() {
        let demand = DebugDemand::default();
        let sent = std::sync::Arc::new(Mutex::new(Vec::new()));
        let log = std::sync::Arc::clone(&sent);
        demand.set_publisher(Box::new(move |_, data: Value| {
            let png = data["calls"][0]["per_method"][0]["mask"]["png"].is_string();
            log.lock().expect("log").push(png);
        }));
        let counters = DebugCounters::default();
        let queue = crossbeam_queue::ArrayQueue::new(QUEUE_FRAMES);
        let mut output = DebugOutput::default();
        // 100 fps for 2 s; the preview cadence is 25 fps.
        for frame in 0..200u64 {
            if queue.force_push(item(true)).is_some() {
                counters.dropped.fetch_add(1, Ordering::Relaxed);
            }
            if frame % 4 == 3 {
                output.collect(&queue, &counters);
                output.publish(
                    Duration::from_millis(frame * 10),
                    &demand,
                    &counters,
                    |_| json!([]),
                );
            }
        }
        let sent = sent.lock().expect("log");
        assert_eq!(sent.len(), 50);
        let masks = sent.iter().filter(|png| **png).count();
        assert_eq!(masks, 10, "at most one mask PNG per 200 ms");
        assert_eq!(counters.masks.load(Ordering::Relaxed), 10);
        assert_eq!(counters.superseded.load(Ordering::Relaxed), 150);
        assert_eq!(counters.dropped.load(Ordering::Relaxed), 0);
    }
}
