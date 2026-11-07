//! Controls of the simulated camera (E2E-08, FR-CAP-005…007, docs/19 §4.5).
//!
//! The simulated camera has one control of every V4L2 type that the UI
//! shows (docs/13 §7.1): integer, 64-bit integer, boolean, menu, integer
//! menu, button and bitmask, plus a read-only control and a control that
//! is inactive while an automatic mode is on. The ids are the V4L2 ids of
//! these controls, or ids in the private range `0x0098_19xx` for controls
//! that V4L2 does not define.
//!
//! Behaviour:
//! - `Auto Exposure` = Aperture Priority Mode makes `Exposure Time,
//!   Absolute` inactive.
//! - `Exposure, Dynamic Framerate` (auto-exposure priority) together with
//!   Aperture Priority Mode halves the delivered frame rate, as a real
//!   camera does in low light (FR-CAP-012).
//! - The `Restore Defaults` button sets every value to its default.
//! - A disconnect fault sets every value to its default, as a real camera
//!   forgets its values when it loses power. The station must re-apply the
//!   stored values when it opens the camera again (FR-CAP-007).

use crate::camera::controls::{
    validate, ControlInput, ControlKind, ControlSpec, FLAG_INACTIVE, FLAG_READ_ONLY,
};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
};

pub const BRIGHTNESS: u32 = 0x0098_0900;
pub const POWER_LINE_FREQUENCY: u32 = 0x0098_0918;
pub const AUTO_EXPOSURE: u32 = 0x009a_0901;
pub const EXPOSURE_ABSOLUTE: u32 = 0x009a_0902;
pub const EXPOSURE_DYNAMIC_FRAMERATE: u32 = 0x009a_0903;
pub const LINK_FREQUENCY: u32 = 0x009f_0901;
pub const PIXEL_RATE: u32 = 0x009f_0902;
pub const RESTORE_DEFAULTS: u32 = 0x0098_1901;
pub const TEST_PATTERN_FLAGS: u32 = 0x0098_1902;
pub const SENSOR_TEMPERATURE: u32 = 0x0098_1903;

/// `Auto Exposure` menu values (V4L2).
pub const EXPOSURE_MANUAL: i64 = 1;
pub const EXPOSURE_APERTURE_PRIORITY: i64 = 3;

fn spec(id: u32, kind: ControlKind, name: &str, range: (i64, i64, i64)) -> ControlSpec {
    ControlSpec {
        id,
        kind,
        name: name.to_owned(),
        minimum: range.0,
        maximum: range.1,
        step: 1,
        default: range.2,
        flags: 0,
        menu: None,
    }
}

/// The control descriptions. `exposure_default` is the scenario exposure
/// in 100 µs units.
fn specs(exposure_default: i64) -> Vec<ControlSpec> {
    let mut list = vec![
        spec(
            BRIGHTNESS,
            ControlKind::Integer,
            "Brightness",
            (0, 255, 128),
        ),
        spec(
            POWER_LINE_FREQUENCY,
            ControlKind::Menu,
            "Power Line Frequency",
            (0, 2, 1),
        ),
        spec(
            AUTO_EXPOSURE,
            ControlKind::Menu,
            "Auto Exposure",
            (0, 3, EXPOSURE_APERTURE_PRIORITY),
        ),
        spec(
            EXPOSURE_ABSOLUTE,
            ControlKind::Integer,
            "Exposure Time, Absolute",
            (1, 10_000, exposure_default),
        ),
        spec(
            EXPOSURE_DYNAMIC_FRAMERATE,
            ControlKind::Boolean,
            "Exposure, Dynamic Framerate",
            (0, 1, 0),
        ),
        spec(
            LINK_FREQUENCY,
            ControlKind::IntegerMenu,
            "Link Frequency",
            (0, 1, 0),
        ),
        spec(
            PIXEL_RATE,
            ControlKind::Integer64,
            "Pixel Rate",
            (0, 1 << 40, 96_000_000),
        ),
        spec(
            RESTORE_DEFAULTS,
            ControlKind::Button,
            "Restore Defaults",
            (0, 0, 0),
        ),
        spec(
            TEST_PATTERN_FLAGS,
            ControlKind::Bitmask,
            "Test Pattern Flags",
            (0, 0b111, 0),
        ),
        spec(
            SENSOR_TEMPERATURE,
            ControlKind::Integer,
            "Sensor Temperature",
            (-40, 125, 41),
        ),
    ];
    for item in &mut list {
        item.menu = match item.id {
            POWER_LINE_FREQUENCY => Some(vec![
                "0: Disabled".to_owned(),
                "1: 50 Hz".to_owned(),
                "2: 60 Hz".to_owned(),
            ]),
            AUTO_EXPOSURE => Some(vec![
                "1: Manual Mode".to_owned(),
                "3: Aperture Priority Mode".to_owned(),
            ]),
            LINK_FREQUENCY => Some(vec!["0: 192000000".to_owned(), "1: 384000000".to_owned()]),
            _ => None,
        };
        if matches!(item.id, PIXEL_RATE | SENSOR_TEMPERATURE) {
            item.flags |= FLAG_READ_ONLY;
        }
    }
    list
}

/// The control values of the simulated camera.
pub struct SimControls {
    exposure_default: i64,
    values: Mutex<BTreeMap<u32, i64>>,
    /// True when the camera delivers half the mode rate (auto-exposure
    /// priority on). The camera thread reads it per frame without a lock.
    half_rate: AtomicBool,
}

impl SimControls {
    pub fn new(exposure_us: u32) -> Self {
        let exposure_default = (i64::from(exposure_us) / 100).clamp(1, 10_000);
        let controls = Self {
            exposure_default,
            values: Mutex::new(BTreeMap::new()),
            half_rate: AtomicBool::new(false),
        };
        controls.reset();
        controls
    }

    /// Sets every value to its default (button or power loss).
    pub fn reset(&self) {
        let mut values = self
            .values
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        values.clear();
        for item in specs(self.exposure_default) {
            if item.kind.has_value() {
                values.insert(item.id, item.default);
            }
        }
        self.update_rate(&values);
    }

    fn update_rate(&self, values: &BTreeMap<u32, i64>) {
        let half = values.get(&AUTO_EXPOSURE) == Some(&EXPOSURE_APERTURE_PRIORITY)
            && values.get(&EXPOSURE_DYNAMIC_FRAMERATE) == Some(&1);
        self.half_rate.store(half, Ordering::Release);
    }

    /// True when auto-exposure priority halves the delivered rate.
    pub fn half_rate(&self) -> bool {
        self.half_rate.load(Ordering::Acquire)
    }

    /// The descriptions with the current flags.
    pub fn specs(&self) -> Vec<ControlSpec> {
        let values = self
            .values
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut list = specs(self.exposure_default);
        for item in &mut list {
            if item.id == EXPOSURE_ABSOLUTE && values.get(&AUTO_EXPOSURE) != Some(&EXPOSURE_MANUAL)
            {
                item.flags |= FLAG_INACTIVE;
            }
        }
        list
    }

    /// The current value of a control as JSON.
    pub fn value(&self, item: &ControlSpec) -> Value {
        let values = self
            .values
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match (item.kind, values.get(&item.id)) {
            (ControlKind::Boolean, Some(value)) => json!(*value != 0),
            (_, Some(value)) => json!(*value),
            (_, None) => Value::Null,
        }
    }

    /// Writes one control and returns the read-back value (FR-CAP-006).
    pub fn set(&self, control_id: u32, value: &Value) -> Result<Value, String> {
        let item = self
            .specs()
            .into_iter()
            .find(|item| item.id == control_id)
            .ok_or_else(|| format!("The simulated camera has no control {control_id}"))?;
        match validate(&item, value)? {
            ControlInput::Press => {
                if item.id == RESTORE_DEFAULTS {
                    self.reset();
                }
                Ok(Value::Null)
            }
            ControlInput::Boolean(state) => {
                self.store(item.id, i64::from(state));
                Ok(self.value(&item))
            }
            ControlInput::Integer(number) => {
                self.store(item.id, number);
                Ok(self.value(&item))
            }
        }
    }

    fn store(&self, id: u32, value: i64) {
        let mut values = self
            .values
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        values.insert(id, value);
        self.update_rate(&values);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn e2e_08_every_control_type_sets_and_reads_back() {
        let controls = SimControls::new(1500);
        let specs = controls.specs();
        let kinds: std::collections::BTreeSet<&str> =
            specs.iter().map(|item| item.kind.name()).collect();
        for kind in ["int", "bool", "menu", "int_menu", "button", "bitmask"] {
            assert!(kinds.contains(kind), "{kind}");
        }
        assert!(specs.iter().any(|item| item.kind == ControlKind::Integer64));
        assert_eq!(controls.set(BRIGHTNESS, &json!(200)), Ok(json!(200)));
        assert_eq!(
            controls.set(EXPOSURE_DYNAMIC_FRAMERATE, &json!(true)),
            Ok(json!(true))
        );
        assert_eq!(controls.set(POWER_LINE_FREQUENCY, &json!(2)), Ok(json!(2)));
        assert_eq!(controls.set(LINK_FREQUENCY, &json!(1)), Ok(json!(1)));
        assert_eq!(controls.set(TEST_PATTERN_FLAGS, &json!(5)), Ok(json!(5)));
        assert!(controls.set(TEST_PATTERN_FLAGS, &json!(8)).is_err());
        assert!(controls.set(PIXEL_RATE, &json!(1)).is_err(), "read-only");
        assert!(controls.set(0x1234, &json!(1)).is_err());
        assert_eq!(
            controls.set(RESTORE_DEFAULTS, &Value::Null),
            Ok(Value::Null)
        );
        let brightness = controls
            .specs()
            .into_iter()
            .find(|item| item.id == BRIGHTNESS)
            .expect("brightness");
        assert_eq!(controls.value(&brightness), json!(128));
    }

    #[test]
    fn fr_cap_012_auto_exposure_priority_halves_the_rate() {
        let controls = SimControls::new(1500);
        assert!(!controls.half_rate());
        let exposure = |controls: &SimControls| {
            controls
                .specs()
                .into_iter()
                .find(|item| item.id == EXPOSURE_ABSOLUTE)
                .expect("exposure")
        };
        assert!(
            exposure(&controls).inactive(),
            "aperture priority by default"
        );
        assert!(controls.set(EXPOSURE_ABSOLUTE, &json!(20)).is_err());
        controls
            .set(EXPOSURE_DYNAMIC_FRAMERATE, &json!(true))
            .expect("priority");
        assert!(controls.half_rate());
        controls
            .set(AUTO_EXPOSURE, &json!(EXPOSURE_MANUAL))
            .expect("manual");
        assert!(!controls.half_rate());
        assert!(!exposure(&controls).inactive());
        assert_eq!(controls.set(EXPOSURE_ABSOLUTE, &json!(20)), Ok(json!(20)));
        controls.reset();
        assert!(!controls.half_rate());
        assert_eq!(controls.value(&exposure(&controls)), json!(15));
    }
}
