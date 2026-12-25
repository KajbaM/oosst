//! Settings of the external sensors (docs/18 §7, FR-SEN-002, FR-SEN-005).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(extend("x-scope" = "app", "x-apply" = "live"))]
pub struct SensorSettings {
    /// Use external sensors. While this is false, the station opens no
    /// sensor port, starts no radio and lists no sensor (FR-SEN-002).
    pub enabled: bool,
    /// A live channel of a faster sensor sends the smallest and the largest
    /// value of each interval of `1 / live_max_hz` (FR-SEN-005).
    #[schemars(range(min = 10, max = 200))]
    pub live_max_hz: u32,
    /// The assumed delay of a sensor that sends no time of its own, in ms
    /// (docs/18 §3).
    #[schemars(range(min = 0, max = 500))]
    pub arrival_latency_ms: u32,
}

impl Default for SensorSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            live_max_hz: 100,
            arrival_latency_ms: 30,
        }
    }
}
