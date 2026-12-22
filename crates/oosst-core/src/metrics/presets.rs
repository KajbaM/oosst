//! Metric selection presets (FR-MET-011, docs/11 §2.6). The core defines
//! the default selection and each preset set once, from the keys of the
//! metric registry. The UI reads them through `oosst-wasm`.

use super::registry::{default_visible_keys, DEFINITIONS};

/// One metric selection preset (FR-MET-011, docs/11 §2.6): an id and its
/// metric keys in registry order. The UI shows the label of the id.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct MetricPreset {
    pub id: &'static str,
    pub keys: Vec<String>,
}

/// The id of the default selection (`default_visible` keys).
pub const DEFAULT_PRESET: &str = "default";

/// The preset sets other than the default (FR-MET-011, docs/11 §2.6).
/// Each key is a registry key; `metric_presets` puts them in registry order.
pub const PRESET_SETS: &[(&str, &[&str])] = &[
    (
        "aiming",
        &[
            "aiming_time_s",
            "p10_0",
            "p10a0",
            "p10_5",
            "s1_mm_s",
            "l_mm",
            "hold_mr_mm",
            "hold_sd_mm",
            "hold_ratio_pct",
            "settling",
        ],
    ),
    (
        "shot_release",
        &[
            "s2_mm_s",
            "l250_mm",
            "rel_v_mm_s",
            "rel_a_mm_s2",
            "rel_dir_deg",
            "rel_inward",
            "coord_slope_mm_s",
            "release_quality",
            "followthrough_mm",
            "ft_speed_mm_s",
        ],
    ),
    (
        "scoring",
        &[
            "da_mm",
            "dir_deg",
            "aap_dev_mm",
            "aap_off_mm",
            "shift_best_ms",
            "shift_best_tenths",
            "interval_s",
        ],
    ),
];

/// The default columns of the shot table: the classic column set (docs/11
/// §2). `no`, `d` and `r` are columns of the table itself, the others are
/// registry keys. The metric selection of History has its own default,
/// the `default_visible` keys (FR-MET-011).
pub const SHOT_TABLE_COLUMNS: &[&str] = &[
    "no",
    "d",
    "r",
    "aiming_time_s",
    "p10_0",
    "p10a0",
    "s1_mm_s",
    "s2_mm_s",
    "da_mm",
];

/// The default selection, then each preset of `PRESET_SETS`, with the
/// keys in registry order (FR-MET-011).
pub fn metric_presets() -> Vec<MetricPreset> {
    let ordered = |keys: &[&str]| {
        DEFINITIONS
            .iter()
            .filter(|definition| keys.contains(&definition.key))
            .map(|definition| definition.key.to_owned())
            .collect()
    };
    std::iter::once(MetricPreset {
        id: DEFAULT_PRESET,
        keys: default_visible_keys(),
    })
    .chain(PRESET_SETS.iter().map(|(id, keys)| MetricPreset {
        id,
        keys: ordered(keys),
    }))
    .collect()
}
