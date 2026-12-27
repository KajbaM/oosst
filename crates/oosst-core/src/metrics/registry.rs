//! Metric registry (FR-MET-009, docs/18 §5). Each per-shot metric has a
//! key, a display name, a unit, a format and a help text. The UI makes its
//! shot-table columns, statistics and chart axes from this registry. Thus
//! a new metric needs no UI code.

use serde::ser::{Serialize, SerializeMap, Serializer};

/// One registered per-shot metric (FR-MET-009).
///
/// The JSON form keeps the original fields `key`, `label` and `unit`.
/// `label` is the display name ("name" in docs/18 §5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct MetricDefinition {
    /// Stable key; the key of the value in every metric row.
    pub key: &'static str,
    /// Display name.
    pub label: &'static str,
    /// Unit of the value; empty when the value has no unit.
    pub unit: &'static str,
    /// Short column header (the conventional column name where one exists).
    pub short: &'static str,
    /// Format: number of decimals to show.
    pub decimals: u8,
    /// One-sentence help text.
    pub help: &'static str,
    /// Id of the analyzer that computes the metric (docs/18 §5).
    pub analyzer: &'static str,
    /// The metric is a shot-table column when no preference exists.
    pub default_visible: bool,
}

const fn def(
    key: &'static str,
    label: &'static str,
    unit: &'static str,
    short: &'static str,
    decimals: u8,
    analyzer: &'static str,
    help: &'static str,
) -> MetricDefinition {
    MetricDefinition {
        key,
        label,
        unit,
        short,
        decimals,
        help,
        analyzer,
        default_visible: false,
    }
}

const fn visible(definition: MetricDefinition) -> MetricDefinition {
    MetricDefinition {
        default_visible: true,
        ..definition
    }
}

/// Analyzer ids (docs/18 §5, namespace `core.`).
pub mod analyzer_ids {
    pub const TIMING: &str = "core.timing";
    pub const HOLD_ZONE: &str = "core.hold_zone";
    pub const SPEED: &str = "core.speed";
    pub const POSITION: &str = "core.position";
    pub const HOLD: &str = "core.hold";
    pub const FOLLOW_THROUGH: &str = "core.follow_through";
    pub const RELEASE: &str = "core.release";
}

use analyzer_ids as a;

/// Every numeric per-shot metric in registry order. The first 17 keep the
/// order of the first registry, because statistics use this order.
pub const DEFINITIONS: &[MetricDefinition] = &[
    visible(def(
        "aiming_time_s",
        "Aiming time",
        "s",
        "T",
        2,
        a::TIMING,
        "Time from the last entry of the aim into the aiming zone to the shot (docs/11 §2.1).",
    )),
    visible(def(
        "p10_0",
        "10.0 hold",
        "%",
        "10.0",
        1,
        a::HOLD_ZONE,
        "Share of the covered control interval with the aim in the 10.0 zone.",
    )),
    visible(def(
        "p10a0",
        "10a0 hold",
        "%",
        "10a0",
        1,
        a::HOLD_ZONE,
        "Share of the covered control interval inside radius S10 around the absolute-ten centre.",
    )),
    def(
        "p10_5",
        "10.5 hold",
        "%",
        "10.5",
        1,
        a::HOLD_ZONE,
        "Share of the covered control interval with the aim in the 10.5 zone.",
    ),
    def(
        "p10a5",
        "10a5 hold",
        "%",
        "10a5",
        1,
        a::HOLD_ZONE,
        "As 10a0, with the 10.5 zone radius.",
    ),
    visible(def(
        "s1_mm_s",
        "S1 speed",
        "mm/s",
        "S1",
        2,
        a::SPEED,
        "Mean aim speed over the last 1000 ms before the shot.",
    )),
    def(
        "s2_mm_s",
        "S2 speed",
        "mm/s",
        "S2",
        2,
        a::SPEED,
        "Mean aim speed over the S2 window before the shot (metrics.s2_window_ms).",
    ),
    def(
        "l_mm",
        "L path",
        "mm",
        "L",
        2,
        a::SPEED,
        "Trace length over the control interval.",
    ),
    def(
        "l250_mm",
        "L250 path",
        "mm",
        "L/250",
        2,
        a::SPEED,
        "Trace length over the S2 window (250 ms by default).",
    ),
    def(
        "da_mm",
        "DA distance",
        "mm",
        "DA",
        2,
        a::POSITION,
        "Distance to the shot from the point of the DA setting: the target centre (default), the AAP or the MPI (metrics.da_mode).",
    ),
    visible(def(
        "aap_dev_mm",
        "AAP to shot",
        "mm",
        "AAPd",
        2,
        a::POSITION,
        "Distance from the average aiming point to the shot.",
    )),
    def(
        "aap_off_mm",
        "AAP to centre",
        "mm",
        "AAPc",
        2,
        a::POSITION,
        "Distance from the average aiming point to the target centre.",
    ),
    def(
        "hold_mr_mm",
        "Hold mean radius",
        "mm",
        "MR",
        2,
        a::HOLD,
        "Time-weighted mean distance of the aim from the AAP over the control interval.",
    ),
    def(
        "interval_s",
        "Shot interval",
        "s",
        "Δt",
        2,
        a::TIMING,
        "Time since the previous shot.",
    ),
    def(
        "coverage_pct",
        "Control coverage",
        "%",
        "Cov",
        1,
        a::HOLD_ZONE,
        "Covered time of the control interval in percent of its length.",
    ),
    def(
        "s2_coverage_pct",
        "S2 coverage",
        "%",
        "Cov S2",
        1,
        a::SPEED,
        "Covered time of the S2 window in percent of its length.",
    ),
    def(
        "followthrough_mm",
        "Follow-through displacement",
        "mm",
        "FTd",
        2,
        a::FOLLOW_THROUGH,
        "Distance from the shot to the mean aim over 0 to 250 ms after the shot (ft_disp).",
    ),
    def(
        "dir_deg",
        "Shot direction",
        "deg",
        "D",
        0,
        a::POSITION,
        "Direction of the shot from the target centre, clockwise from 12 o'clock.",
    ),
    def(
        "aap_x_mm",
        "AAP x",
        "mm",
        "AAPx",
        2,
        a::POSITION,
        "Horizontal position of the average aiming point over the control interval.",
    ),
    def(
        "aap_y_mm",
        "AAP y",
        "mm",
        "AAPy",
        2,
        a::POSITION,
        "Vertical position of the average aiming point over the control interval.",
    ),
    def(
        "hold_sd_x_mm",
        "Hold SD x",
        "mm",
        "SDx",
        2,
        a::HOLD,
        "Time-weighted SD of the horizontal aim position about the AAP over the control interval.",
    ),
    def(
        "hold_sd_y_mm",
        "Hold SD y",
        "mm",
        "SDy",
        2,
        a::HOLD,
        "Time-weighted SD of the vertical aim position about the AAP over the control interval.",
    ),
    def(
        "hold_sd_mm",
        "Hold radius SD",
        "mm",
        "SDr",
        2,
        a::HOLD,
        "Time-weighted SD of the distance from the AAP over the control interval.",
    ),
    def(
        "hold_ellipse_area_mm2",
        "Hold ellipse area",
        "mm²",
        "Ell",
        1,
        a::HOLD,
        "Area of the 2σ ellipse of the aim positions over the control interval.",
    ),
    def(
        "hold_ellipse_angle_deg",
        "Hold ellipse angle",
        "deg",
        "EllA",
        0,
        a::HOLD,
        "Direction of the major axis of the hold ellipse, clockwise from 12 o'clock (0 to 180).",
    ),
    def(
        "hold_ratio_pct",
        "Hold ratio",
        "%",
        "HR",
        0,
        a::HOLD,
        "Share of the covered control interval within the 10.0 radius of the AAP.",
    ),
    def(
        "hold_freq_hz",
        "Sway frequency",
        "Hz",
        "Hz",
        1,
        a::HOLD,
        "Dominant sway frequency (1 to 20 Hz) of the aim over the control interval.",
    ),
    def(
        "settling",
        "Settling",
        "",
        "Set",
        2,
        a::HOLD,
        "Mean distance from the AAP over −3.0 to −1.5 s divided by the same over the last 1.5 s. Above 1 means the hold improves.",
    ),
    def(
        "ft_speed_mm_s",
        "Follow-through speed",
        "mm/s",
        "FTv",
        2,
        a::FOLLOW_THROUGH,
        "Mean aim speed over the follow-through window after the shot (metrics.followthrough_ms).",
    ),
    def(
        "ft_return_mm",
        "Follow-through return",
        "mm",
        "FTr",
        2,
        a::FOLLOW_THROUGH,
        "Distance from the AAP to the mean aim over 250 ms to the end of the follow-through window.",
    ),
    def(
        "rel_v_mm_s",
        "Release speed",
        "mm/s",
        "Rv",
        1,
        a::RELEASE,
        "Aim speed over the last 3 sample segments before the shot (smoothed positions).",
    ),
    def(
        "rel_a_mm_s2",
        "Release acceleration",
        "mm/s²",
        "Ra",
        0,
        a::RELEASE,
        "Change of speed between the last two segments before the shot, divided by their mean duration. Large values indicate a flinch.",
    ),
    def(
        "rel_dir_deg",
        "Release direction",
        "deg",
        "Rdir",
        0,
        a::RELEASE,
        "Direction of the aim motion at the shot, clockwise from 12 o'clock.",
    ),
    def(
        "rel_inward",
        "Release inward",
        "",
        "Rin",
        0,
        a::RELEASE,
        "1 if the distance to the AAP decreases at the shot, else 0.",
    ),
    def(
        "rel_since_reversal_ms",
        "Time since reversal",
        "ms",
        "Rrev",
        0,
        a::RELEASE,
        "Time from the last sign change of the x or y aim velocity to the shot, within the control interval.",
    ),
    def(
        "coord_slope_mm_s",
        "Coordination slope",
        "mm/s",
        "Coord",
        1,
        a::RELEASE,
        "Slope of a linear fit of the distance from the centre over the last 200 ms before the shot (coordination).",
    ),
    def(
        "shift_best_ms",
        "Shift best time",
        "ms",
        "ShΔ",
        0,
        a::RELEASE,
        "Time offset from the shot (−1000 to +100 ms) where the aim point scores best (shift curve). Ties go to the offset nearest 0.",
    ),
    def(
        "shift_best_tenths",
        "Shift best score",
        "0.1 ring",
        "ShR",
        0,
        a::RELEASE,
        "Best decimal score of the shift curve, in tenths.",
    ),
    def(
        "release_quality",
        "Release quality",
        "",
        "RQ",
        0,
        a::RELEASE,
        "Experimental score 0 to 100 from the release speed, acceleration, AAP distance, inward motion and hold radius (metrics.release_quality_weights).",
    ),
];

/// Quality flags in every metric row (docs/11 §1). Flags are not metrics:
/// statistics do not use them.
pub const FLAGS: &[&str] = &["low_coverage", RECOIL];

/// The flag of a live-fire shot with recoil. The averages leave out its
/// follow-through values (docs/11 §2.5).
pub const RECOIL: &str = "recoil";

/// The registered metrics in registry order (FR-MET-009).
pub fn definitions() -> Vec<MetricDefinition> {
    DEFINITIONS.to_vec()
}

/// The definition of `key`, if registered.
pub fn definition(key: &str) -> Option<&'static MetricDefinition> {
    DEFINITIONS.iter().find(|definition| definition.key == key)
}

/// If `key` is a follow-through value. The averages leave it out for a shot
/// with recoil: the recoil moves the aim after the shot (docs/11 §2.5).
pub fn is_follow_through(key: &str) -> bool {
    definition(key).is_some_and(|metric| metric.analyzer == analyzer_ids::FOLLOW_THROUGH)
}

/// Keys that are columns when the user has no preference.
pub fn default_visible_keys() -> Vec<String> {
    DEFINITIONS
        .iter()
        .filter(|definition| definition.default_visible)
        .map(|definition| definition.key.to_owned())
        .collect()
}

/// One computed value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MetricValue {
    /// `None` when the metric cannot be computed (for example no samples).
    Number(Option<f64>),
    Flag(bool),
}

/// The values of one shot, in registry order, then the flags
/// (docs/18 §5 `Metric { key, value }`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MetricValues {
    values: Vec<(&'static str, MetricValue)>,
}

impl MetricValues {
    /// Sets a numeric metric. A value that is not finite becomes `None`.
    pub fn number(&mut self, key: &'static str, value: Option<f64>) {
        self.set(key, MetricValue::Number(value.filter(|v| v.is_finite())));
    }

    pub fn flag(&mut self, key: &'static str, value: bool) {
        self.set(key, MetricValue::Flag(value));
    }

    fn set(&mut self, key: &'static str, value: MetricValue) {
        match self.values.iter_mut().find(|(k, _)| *k == key) {
            Some(slot) => slot.1 = value,
            None => self.values.push((key, value)),
        }
    }

    pub fn get(&self, key: &str) -> Option<MetricValue> {
        self.values.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
    }

    pub fn iter(&self) -> impl Iterator<Item = &(&'static str, MetricValue)> {
        self.values.iter()
    }

    /// Puts the values in registry order, then the flags in [`FLAGS`]
    /// order, then other keys in the order they were set.
    pub(super) fn sort_by_registry(&mut self) {
        let rank = |key: &str| {
            DEFINITIONS
                .iter()
                .position(|d| d.key == key)
                .or_else(|| FLAGS.iter().position(|f| *f == key).map(|i| i + 1000))
                .unwrap_or(usize::MAX)
        };
        self.values.sort_by_key(|(key, _)| rank(key));
    }
}

/// The metrics of one shot (FR-MET-001, FR-EXT-003). Every analyzer of
/// the registry adds its values.
///
/// The JSON form is a flat object: each key with its number (or `null`)
/// or flag, plus `control_ms`.
#[derive(Clone, Debug, PartialEq)]
pub struct ShotMetrics {
    pub control_ms: u32,
    pub values: MetricValues,
}

impl ShotMetrics {
    /// The numeric value of `key`; `None` when missing, not computed or a
    /// flag.
    pub fn number(&self, key: &str) -> Option<f64> {
        match self.values.get(key) {
            Some(MetricValue::Number(value)) => value,
            _ => None,
        }
    }

    /// The flag `key`; false when missing.
    pub fn flag(&self, key: &str) -> bool {
        matches!(self.values.get(key), Some(MetricValue::Flag(true)))
    }
}

/// A flat object: each key with its number (or `null`) or flag.
impl Serialize for MetricValues {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.values.len()))?;
        for (key, value) in self.iter() {
            match value {
                MetricValue::Number(number) => map.serialize_entry(key, number)?,
                MetricValue::Flag(flag) => map.serialize_entry(key, flag)?,
            }
        }
        map.end()
    }
}

impl Serialize for ShotMetrics {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.values.values.len() + 1))?;
        for (key, value) in self.values.iter() {
            match value {
                MetricValue::Number(number) => map.serialize_entry(key, number)?,
                MetricValue::Flag(flag) => map.serialize_entry(key, flag)?,
            }
        }
        map.serialize_entry("control_ms", &self.control_ms)?;
        map.end()
    }
}
