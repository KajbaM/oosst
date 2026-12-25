//! Channel descriptions of the stream-kind registry (docs/18 §1 X1,
//! docs/16 §5.3; FR-EXT-001).
//!
//! Each registered kind lists its channels in record order. A channel has
//! a name, a storage type, a unit, a scale from the stored value to the
//! unit, and semantic tags. A generic reader (timeline lane, export, a
//! sensor view) can plot or convert any channel from this data alone. It
//! does not need code for the kind.

use super::{Layout, StreamKind};
use serde::Serialize;

/// Storage type of one channel value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ValueType {
    U8,
    U16,
    I16,
    U32,
    U64,
    F32,
}

impl ValueType {
    /// Bytes of one value in a fixed-size record.
    #[must_use]
    pub fn size(self) -> u16 {
        match self {
            Self::U8 => 1,
            Self::U16 | Self::I16 => 2,
            Self::U32 | Self::F32 => 4,
            Self::U64 => 8,
        }
    }
}

/// How to convert a stored value to the channel unit:
/// `value_in_unit = stored × factor`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Scale {
    /// The stored value is already in the unit.
    Identity,
    /// A fixed factor that the kind definition sets.
    Fixed { factor: f64 },
    /// The factor is `1 / meta[key]`, from the stream `meta_json`
    /// (for example `imu.v1` `acc_lsb_per_g`).
    PerMetaLsb { key: &'static str },
}

impl Scale {
    /// Converts a stored value. For [`Scale::PerMetaLsb`], `meta_lsb` is the
    /// value of the meta key; `None` or a value that is not positive gives
    /// `None`.
    #[must_use]
    pub fn apply(self, stored: f64, meta_lsb: Option<f64>) -> Option<f64> {
        match self {
            Self::Identity => Some(stored),
            Self::Fixed { factor } => Some(stored * factor),
            Self::PerMetaLsb { .. } => meta_lsb
                .filter(|lsb| lsb.is_finite() && *lsb > 0.0)
                .map(|lsb| stored / lsb),
        }
    }
}

/// One channel of a stream kind (docs/18 §1 X1).
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Channel {
    /// Field name, unique in the kind (for example `x_mm`).
    pub name: &'static str,
    #[serde(rename = "type")]
    pub value_type: ValueType,
    /// Unit after the scale; empty for a dimensionless value or a bit field.
    pub unit: &'static str,
    pub scale: Scale,
    /// Semantic tags (for example `position.x`, `bitfield`, `plot`).
    pub tags: &'static [&'static str],
}

/// The full registry entry of a kind, for clients and exports.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct KindDescriptor {
    pub id: &'static str,
    pub layout: &'static str,
    /// Bytes per record including `dt_us`; 0 for CBOR.
    pub record_size: u16,
    pub nominal_rate_hz: Option<f64>,
    /// Semantic tags of the kind (for example `aim`, `physiology`).
    pub tags: &'static [&'static str],
    pub channels: &'static [Channel],
}

const fn ch(
    name: &'static str,
    value_type: ValueType,
    unit: &'static str,
    scale: Scale,
    tags: &'static [&'static str],
) -> Channel {
    Channel {
        name,
        value_type,
        unit,
        scale,
        tags,
    }
}

use Scale::{Fixed, Identity, PerMetaLsb};
use ValueType::{F32, I16, U16, U64, U8};

/// The per-record time offset of irregular kinds (docs/16 §5.2). It is not
/// a channel: the decoder turns it into the record time.
pub const DT_US_BYTES: u16 = 4;

const AIM: &[Channel] = &[
    ch(
        "x_mm",
        F32,
        "mm",
        Identity,
        &["position.x", "nominal", "plot"],
    ),
    ch(
        "y_mm",
        F32,
        "mm",
        Identity,
        &["position.y", "nominal", "plot"],
    ),
    ch("u_px", F32, "px", Identity, &["image.u", "raw"]),
    ch("v_px", F32, "px", Identity, &["image.v", "raw"]),
    ch(
        "r_px",
        U16,
        "px",
        Fixed { factor: 1.0 / 32.0 },
        &["image.radius", "raw"],
    ),
    ch(
        "conf",
        U8,
        "",
        Fixed {
            factor: 1.0 / 255.0,
        },
        &["confidence", "quality"],
    ),
    ch("methods", U8, "", Identity, &["bitfield", "detector"]),
    ch("flags", U16, "", Identity, &["bitfield", "aim.flags"]),
    ch("frame_seq", U16, "", Identity, &["sequence", "diagnostic"]),
];

const AUDIO_ENV: &[Channel] = &[ch(
    "level",
    U16,
    "FS",
    Fixed {
        factor: 1.0 / 65535.0,
    },
    &["audio.envelope", "plot"],
)];

const SYS_PERF: &[Channel] = &[
    ch("cap_fps", F32, "1/s", Identity, &["camera.rate", "plot"]),
    ch("proc_fps", F32, "1/s", Identity, &["vision.rate", "plot"]),
    ch("drop", U64, "", Identity, &["counter", "camera.drops"]),
    ch("cpu", F32, "%", Identity, &["cpu", "plot"]),
    ch("lat_ms_p50", F32, "ms", Identity, &["latency.p50", "plot"]),
    ch("lat_ms_p95", F32, "ms", Identity, &["latency.p95", "plot"]),
    ch("temp", F32, "°C", Identity, &["temperature", "optional"]),
];

const HR_BPM: &[Channel] = &[
    ch("bpm", U16, "1/min", Identity, &["heart.rate", "plot"]),
    ch("flags", U16, "", Identity, &["bitfield"]),
];

const HR_RR: &[Channel] = &[ch("rr_ms", F32, "ms", Identity, &["heart.rr", "plot"])];

const IMU: &[Channel] = &[
    ch(
        "ax",
        I16,
        "g",
        PerMetaLsb {
            key: "acc_lsb_per_g",
        },
        &["acceleration.x", "plot"],
    ),
    ch(
        "ay",
        I16,
        "g",
        PerMetaLsb {
            key: "acc_lsb_per_g",
        },
        &["acceleration.y", "plot"],
    ),
    ch(
        "az",
        I16,
        "g",
        PerMetaLsb {
            key: "acc_lsb_per_g",
        },
        &["acceleration.z", "plot"],
    ),
    ch(
        "gx",
        I16,
        "deg/s",
        PerMetaLsb {
            key: "gyro_lsb_per_dps",
        },
        &["angular_rate.x", "plot"],
    ),
    ch(
        "gy",
        I16,
        "deg/s",
        PerMetaLsb {
            key: "gyro_lsb_per_dps",
        },
        &["angular_rate.y", "plot"],
    ),
    ch(
        "gz",
        I16,
        "deg/s",
        PerMetaLsb {
            key: "gyro_lsb_per_dps",
        },
        &["angular_rate.z", "plot"],
    ),
];

const RESP: &[Channel] = &[ch("signal", F32, "", Identity, &["respiration", "plot"])];

const TRIGGER_FORCE: &[Channel] = &[ch("force", F32, "N", Identity, &["trigger.force", "plot"])];

const ECG: &[Channel] = &[ch("ecg", I16, "µV", Identity, &["heart.ecg", "plot"])];

const RESP_RATE: &[Channel] = &[
    ch(
        "rate",
        F32,
        "1/min",
        Identity,
        &["respiration.rate", "plot"],
    ),
    ch("flags", U16, "", Identity, &["bitfield"]),
    ch("zero", U16, "", Identity, &["padding"]),
];

impl StreamKind {
    /// Channels in record order (docs/18 §1 X1). Irregular kinds also store
    /// `dt_us` first; it is not listed. Implements FR-EXT-001.
    #[must_use]
    pub fn channels(self) -> &'static [Channel] {
        match self {
            Self::Aim => AIM,
            Self::AudioEnv => AUDIO_ENV,
            Self::SysPerf => SYS_PERF,
            Self::HrBpm => HR_BPM,
            Self::HrRr => HR_RR,
            Self::Imu => IMU,
            Self::Resp => RESP,
            Self::TriggerForce => TRIGGER_FORCE,
            Self::Ecg => ECG,
            Self::RespRate => RESP_RATE,
        }
    }

    /// Semantic tags of the kind (docs/18 §1 X1).
    #[must_use]
    pub fn tags(self) -> &'static [&'static str] {
        match self {
            Self::Aim => &["aim", "camera", "trace"],
            Self::AudioEnv => &["audio", "lane"],
            Self::SysPerf => &["diagnostics"],
            Self::HrBpm | Self::HrRr | Self::Ecg => &["physiology", "heart", "sensor"],
            Self::Resp | Self::RespRate => &["physiology", "respiration", "sensor"],
            Self::Imu => &["motion", "sensor"],
            Self::TriggerForce => &["trigger", "sensor"],
        }
    }

    /// The channel with this name, if any.
    #[must_use]
    pub fn channel(self, name: &str) -> Option<&'static Channel> {
        self.channels().iter().find(|channel| channel.name == name)
    }

    /// The full registry entry. Implements FR-EXT-001.
    #[must_use]
    pub fn descriptor(self) -> KindDescriptor {
        KindDescriptor {
            id: self.id(),
            layout: self.layout().as_str(),
            record_size: self.record_size(),
            nominal_rate_hz: self.nominal_rate_hz(),
            tags: self.tags(),
            channels: self.channels(),
        }
    }
}

/// Every registered kind's descriptor, in registry order.
#[must_use]
pub fn descriptors() -> Vec<KindDescriptor> {
    StreamKind::ALL
        .iter()
        .map(|kind| kind.descriptor())
        .collect()
}

/// Bytes that the channels of a fixed-size kind take, including `dt_us`
/// for irregular kinds. `None` for CBOR.
#[must_use]
pub fn channel_bytes(kind: StreamKind) -> Option<u16> {
    let values: u16 = kind
        .channels()
        .iter()
        .map(|channel| channel.value_type.size())
        .sum();
    match kind.layout() {
        Layout::Irregular => Some(DT_US_BYTES + values),
        Layout::Uniform => Some(values),
        Layout::Cbor => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_ext_001_channels_fill_each_fixed_record_exactly() {
        for kind in StreamKind::ALL {
            assert!(!kind.channels().is_empty(), "{}", kind.id());
            assert!(!kind.tags().is_empty(), "{}", kind.id());
            if let Some(bytes) = channel_bytes(kind) {
                assert_eq!(bytes, kind.record_size(), "{}", kind.id());
            }
            let mut names: Vec<&str> = kind.channels().iter().map(|c| c.name).collect();
            names.sort_unstable();
            names.dedup();
            assert_eq!(names.len(), kind.channels().len(), "{}", kind.id());
            assert!(kind.channels().iter().all(|c| !c.tags.is_empty()));
        }
        assert_eq!(channel_bytes(StreamKind::SysPerf), None);
    }

    #[test]
    fn fr_ext_001_scales_convert_stored_values_to_units() {
        let r = StreamKind::Aim.channel("r_px").unwrap();
        assert_eq!(r.scale.apply(1600.0, None), Some(50.0));
        let conf = StreamKind::Aim.channel("conf").unwrap();
        assert_eq!(conf.scale.apply(255.0, None), Some(1.0));
        let ax = StreamKind::Imu.channel("ax").unwrap();
        assert_eq!(ax.scale.apply(4096.0, Some(4096.0)), Some(1.0));
        assert_eq!(ax.scale.apply(4096.0, None), None);
        assert_eq!(ax.scale.apply(4096.0, Some(0.0)), None);
        assert_eq!(StreamKind::Imu.channel("gz").unwrap().unit, "deg/s");
        assert!(StreamKind::Aim.channel("missing").is_none());
    }

    #[test]
    fn fr_ext_001_descriptors_serialise_with_channels_units_and_tags() {
        let json = serde_json::to_value(descriptors()).unwrap();
        assert_eq!(json.as_array().unwrap().len(), StreamKind::ALL.len());
        let aim = &json[0];
        assert_eq!(aim["id"], "aim.v1");
        assert_eq!(aim["layout"], "irregular");
        assert_eq!(aim["record_size"], 28);
        assert_eq!(aim["channels"][0]["name"], "x_mm");
        assert_eq!(aim["channels"][0]["unit"], "mm");
        assert_eq!(aim["channels"][0]["type"], "f32");
        assert_eq!(aim["channels"][4]["scale"]["factor"], 1.0 / 32.0);
        let imu = &json[5];
        assert_eq!(imu["id"], "imu.v1");
        assert_eq!(imu["channels"][0]["scale"]["type"], "per_meta_lsb");
        assert_eq!(imu["channels"][0]["scale"]["key"], "acc_lsb_per_g");
        assert_eq!(json[1]["nominal_rate_hz"], 500.0);
        let resp_rate = &json[9];
        assert_eq!(resp_rate["id"], "resp.rate.v1");
        assert_eq!(resp_rate["layout"], "irregular");
        assert_eq!(resp_rate["channels"][0]["unit"], "1/min");
        // A station records each kind of the registry: no kind has a mark
        // that keeps it for later.
        assert!(json
            .as_array()
            .unwrap()
            .iter()
            .all(|kind| kind.get("reserved").is_none()));
    }
}
