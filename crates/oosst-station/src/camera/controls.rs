//! The camera control model that the V4L2 adapter and the simulated camera
//! share (FR-CAP-005, FR-CAP-006, FR-CAP-007, docs/13 §7.1, docs/16 §4.7).
//!
//! A control has a V4L2 type. The station validates a requested value
//! against the control description before it writes the value, and it
//! re-applies stored values in a defined order: automatic modes first,
//! then manual values.

use super::CameraControl;
use serde_json::Value;
use std::collections::BTreeMap;

pub const FLAG_GRABBED: u32 = 0x0000_0002;
pub const FLAG_READ_ONLY: u32 = 0x0000_0004;
pub const FLAG_INACTIVE: u32 = 0x0000_0010;

/// The V4L2 control types (`enum v4l2_ctrl_type`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlKind {
    Integer,
    Boolean,
    Menu,
    Button,
    Integer64,
    Bitmask,
    IntegerMenu,
    /// Strings and compound controls: listed, not editable.
    Unsupported,
}

/// True for a V4L2 control class (type 6), for example "User Controls". It
/// is the heading of a group and not a control, so the station does not
/// list it (FR-CAP-005). Only the V4L2 adapter uses it.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn is_control_class(v4l2_type: u32) -> bool {
    v4l2_type == 6
}

impl ControlKind {
    // Only the V4L2 adapter reads control types.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub fn from_v4l2(kind: u32) -> Self {
        match kind {
            1 => ControlKind::Integer,
            2 => ControlKind::Boolean,
            3 => ControlKind::Menu,
            4 => ControlKind::Button,
            5 => ControlKind::Integer64,
            8 => ControlKind::Bitmask,
            9 => ControlKind::IntegerMenu,
            _ => ControlKind::Unsupported,
        }
    }

    /// The type name of the API (docs/17 §4).
    pub fn name(self) -> &'static str {
        match self {
            ControlKind::Integer | ControlKind::Integer64 => "int",
            ControlKind::Boolean => "bool",
            ControlKind::Menu => "menu",
            ControlKind::Button => "button",
            ControlKind::Bitmask => "bitmask",
            ControlKind::IntegerMenu => "int_menu",
            ControlKind::Unsupported => "unsupported",
        }
    }

    /// True when the control has a value that can be read.
    pub fn has_value(self) -> bool {
        !matches!(self, ControlKind::Button | ControlKind::Unsupported)
    }
}

/// The description of one control.
#[derive(Clone, Debug)]
pub struct ControlSpec {
    pub id: u32,
    pub kind: ControlKind,
    pub name: String,
    pub minimum: i64,
    pub maximum: i64,
    pub step: u64,
    pub default: i64,
    pub flags: u32,
    /// Menu items as `index: label` (menu) or `index: value` (integer
    /// menu). Indexes that the driver does not support are not listed.
    pub menu: Option<Vec<String>>,
}

impl ControlSpec {
    pub fn read_only(&self) -> bool {
        self.flags & FLAG_READ_ONLY != 0
    }

    pub fn inactive(&self) -> bool {
        self.flags & FLAG_INACTIVE != 0
    }

    pub fn grabbed(&self) -> bool {
        self.flags & FLAG_GRABBED != 0
    }

    fn menu_indexes(&self) -> Option<Vec<i64>> {
        self.menu.as_ref().map(|items| {
            items
                .iter()
                .filter_map(|item| item.split(':').next()?.trim().parse().ok())
                .collect()
        })
    }

    /// True for an automatic-mode control (its name contains "auto").
    pub fn is_auto(&self) -> bool {
        self.name.to_ascii_lowercase().contains("auto")
    }
}

/// A validated value to write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlInput {
    Integer(i64),
    Boolean(bool),
    /// A button press (a button has no value).
    Press,
}

/// Checks a requested value against the control description (FR-CAP-006).
pub fn validate(spec: &ControlSpec, value: &Value) -> Result<ControlInput, String> {
    if spec.read_only() {
        return Err(format!("{} is read-only", spec.name));
    }
    if spec.inactive() {
        return Err(format!(
            "{} is inactive: an automatic mode controls it",
            spec.name
        ));
    }
    match spec.kind {
        ControlKind::Boolean => value
            .as_bool()
            .or_else(|| {
                value
                    .as_i64()
                    .filter(|n| *n == 0 || *n == 1)
                    .map(|n| n == 1)
            })
            .map(ControlInput::Boolean)
            .ok_or_else(|| "Boolean control requires true or false".to_owned()),
        ControlKind::Button => Ok(ControlInput::Press),
        ControlKind::Integer | ControlKind::Integer64 => {
            let number = integer(value)?;
            in_range(spec, number)?;
            let step = i64::try_from(spec.step).unwrap_or(1).max(1);
            if (number - spec.minimum).rem_euclid(step) != 0 {
                return Err(format!("Value must use step size {step}"));
            }
            Ok(ControlInput::Integer(number))
        }
        ControlKind::Menu | ControlKind::IntegerMenu => {
            let number = integer(value)?;
            in_range(spec, number)?;
            if spec
                .menu_indexes()
                .is_some_and(|indexes| !indexes.contains(&number))
            {
                return Err(format!("{number} is not a menu item of {}", spec.name));
            }
            Ok(ControlInput::Integer(number))
        }
        ControlKind::Bitmask => {
            let number = integer(value)?;
            if number < 0 || number & !spec.maximum != 0 {
                return Err(format!(
                    "Bitmask value must only use the bits of {:#x}",
                    spec.maximum
                ));
            }
            Ok(ControlInput::Integer(number))
        }
        ControlKind::Unsupported => Err(format!("{} has an unsupported control type", spec.name)),
    }
}

fn integer(value: &Value) -> Result<i64, String> {
    value
        .as_i64()
        .ok_or_else(|| "Numeric control requires an integer value".to_owned())
}

fn in_range(spec: &ControlSpec, number: i64) -> Result<(), String> {
    if number < spec.minimum || number > spec.maximum {
        return Err(format!(
            "Value must be between {} and {}",
            spec.minimum, spec.maximum
        ));
    }
    Ok(())
}

/// The order in which stored values are re-applied on every (re)open
/// (FR-CAP-007, docs/16 §4.7): automatic modes first, then manual values,
/// each group in id order. Buttons are never stored.
pub fn reapply_order<'a>(
    specs: &[ControlSpec],
    saved: &'a BTreeMap<String, Value>,
) -> Vec<(&'a String, &'a Value)> {
    let auto = |id: &str| {
        specs
            .iter()
            .find(|spec| spec.id.to_string() == id)
            .is_some_and(ControlSpec::is_auto)
    };
    let mut entries: Vec<_> = saved.iter().collect();
    entries.sort_by_key(|(id, _)| !auto(id));
    entries
}

/// The value as a number: an older settings file can hold 1 for `true`.
fn number_of(value: &Value) -> Option<i64> {
    value
        .as_bool()
        .map_or_else(|| value.as_i64(), |on| Some(i64::from(on)))
}

/// The error of a re-applied value, or `None` when the camera has it now.
/// A value that the camera reads back differently is an error too
/// (FR-CAP-007, docs/16 §4.7, docs/21 Q-CAP-6).
pub fn reapply_error(saved: &Value, result: Result<Value, String>) -> Option<String> {
    match result {
        Ok(read_back) if number_of(&read_back) == number_of(saved) => None,
        Ok(read_back) => Some(format!(
            "The camera reads back {read_back} instead of {saved}"
        )),
        Err(error) => Some(error),
    }
}

fn significant_words(name: &str) -> Vec<String> {
    name.split(|character: char| !character.is_alphanumeric())
        .map(str::to_ascii_lowercase)
        .filter(|word| word.len() >= 4 && word != "auto" && word != "automatic")
        .collect()
}

/// Why a control cannot be changed, for the UI (docs/13 §7.1).
pub fn disabled_reason(spec: &ControlSpec, all: &[ControlSpec]) -> Option<String> {
    if spec.kind == ControlKind::Unsupported {
        return Some("Not editable: unsupported control type".to_owned());
    }
    if spec.read_only() {
        return Some("Read-only".to_owned());
    }
    if spec.grabbed() {
        return Some("Busy: the running stream holds this control".to_owned());
    }
    if !spec.inactive() {
        return None;
    }
    let words = significant_words(&spec.name);
    let owner = all.iter().find(|other| {
        other.id != spec.id
            && other.is_auto()
            && significant_words(&other.name)
                .iter()
                .any(|word| words.contains(word))
    });
    Some(match owner {
        Some(owner) => format!("Inactive while {} is on", owner.name),
        None => "Inactive while an automatic mode controls it".to_owned(),
    })
}

/// The API description of a control.
pub fn describe(
    spec: &ControlSpec,
    all: &[ControlSpec],
    current: Value,
    saved_value: Option<Value>,
    reapply_error: Option<String>,
) -> CameraControl {
    CameraControl {
        id: spec.id.to_string(),
        name: spec.name.clone(),
        kind: spec.kind.name().to_owned(),
        minimum: spec.minimum,
        maximum: spec.maximum,
        step: spec.step,
        default: spec.default,
        current,
        read_only: spec.read_only(),
        inactive: spec.inactive(),
        grabbed: spec.grabbed(),
        disabled_reason: disabled_reason(spec, all),
        menu: spec.menu.clone(),
        saved_value,
        reapply_error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn spec(id: u32, kind: ControlKind, name: &str, range: (i64, i64), flags: u32) -> ControlSpec {
        ControlSpec {
            id,
            kind,
            name: name.to_owned(),
            minimum: range.0,
            maximum: range.1,
            step: 1,
            default: range.0,
            flags,
            menu: None,
        }
    }

    #[test]
    fn fr_cap_006_values_are_checked_per_control_type() {
        let mut brightness = spec(1, ControlKind::Integer, "Brightness", (0, 255), 0);
        brightness.step = 5;
        assert_eq!(
            validate(&brightness, &json!(10)),
            Ok(ControlInput::Integer(10))
        );
        assert!(validate(&brightness, &json!(11)).is_err(), "step");
        assert!(validate(&brightness, &json!(300)).is_err(), "range");
        assert!(validate(&brightness, &json!("x")).is_err());
        let toggle = spec(2, ControlKind::Boolean, "Power", (0, 1), 0);
        assert_eq!(
            validate(&toggle, &json!(true)),
            Ok(ControlInput::Boolean(true))
        );
        assert_eq!(
            validate(&toggle, &json!(0)),
            Ok(ControlInput::Boolean(false))
        );
        let mut menu = spec(3, ControlKind::Menu, "Auto Exposure", (0, 3), 0);
        menu.menu = Some(vec![
            "1: Manual Mode".to_owned(),
            "3: Aperture Priority Mode".to_owned(),
        ]);
        assert_eq!(validate(&menu, &json!(3)), Ok(ControlInput::Integer(3)));
        assert!(validate(&menu, &json!(2)).is_err(), "not a menu item");
        let mask = spec(4, ControlKind::Bitmask, "Flags", (0, 0b101), 0);
        assert_eq!(validate(&mask, &json!(0b100)), Ok(ControlInput::Integer(4)));
        assert!(validate(&mask, &json!(0b010)).is_err());
        let button = spec(5, ControlKind::Button, "Restore Defaults", (0, 0), 0);
        assert_eq!(validate(&button, &Value::Null), Ok(ControlInput::Press));
        let fixed = spec(
            6,
            ControlKind::Integer64,
            "Pixel Rate",
            (0, 1 << 40),
            FLAG_READ_ONLY,
        );
        assert!(validate(&fixed, &json!(1)).is_err());
        let string = spec(7, ControlKind::Unsupported, "Name", (0, 0), 0);
        assert!(validate(&string, &json!("x")).is_err());
        assert_eq!(ControlKind::from_v4l2(8).name(), "bitmask");
        // A control class is a heading, not a control (FR-CAP-005).
        let classes: Vec<u32> = (1..=9)
            .filter(|&kind| super::is_control_class(kind))
            .collect();
        assert_eq!(classes, [6]);
        assert_eq!(ControlKind::from_v4l2(5).name(), "int");
        assert_eq!(ControlKind::from_v4l2(7).name(), "unsupported");
    }

    #[test]
    fn fr_cap_007_auto_modes_are_reapplied_before_manual_values() {
        let specs = [
            spec(
                10,
                ControlKind::Integer,
                "Exposure Time, Absolute",
                (1, 5000),
                0,
            ),
            spec(20, ControlKind::Menu, "Auto Exposure", (0, 3), 0),
            spec(30, ControlKind::Integer, "Brightness", (0, 255), 0),
        ];
        let saved: BTreeMap<String, Value> = [
            ("10".to_owned(), json!(100)),
            ("20".to_owned(), json!(1)),
            ("30".to_owned(), json!(128)),
        ]
        .into_iter()
        .collect();
        let order: Vec<&str> = reapply_order(&specs, &saved)
            .into_iter()
            .map(|(id, _)| id.as_str())
            .collect();
        assert_eq!(order, ["20", "10", "30"]);
    }

    #[test]
    fn fr_cap_005_disabled_controls_show_the_reason() {
        let specs = [
            spec(
                10,
                ControlKind::Integer,
                "Exposure Time, Absolute",
                (1, 5000),
                FLAG_INACTIVE,
            ),
            spec(20, ControlKind::Menu, "Auto Exposure", (0, 3), 0),
            spec(
                30,
                ControlKind::Integer,
                "Sensor Temperature",
                (0, 99),
                FLAG_READ_ONLY,
            ),
            spec(40, ControlKind::Integer, "Gain", (0, 99), FLAG_INACTIVE),
        ];
        assert_eq!(
            disabled_reason(&specs[0], &specs).as_deref(),
            Some("Inactive while Auto Exposure is on")
        );
        assert_eq!(disabled_reason(&specs[1], &specs), None);
        assert_eq!(
            disabled_reason(&specs[2], &specs).as_deref(),
            Some("Read-only")
        );
        assert_eq!(
            disabled_reason(&specs[3], &specs).as_deref(),
            Some("Inactive while an automatic mode controls it")
        );
        let control = describe(&specs[0], &specs, json!(100), Some(json!(100)), None);
        assert_eq!(control.kind, "int");
        assert!(control.inactive);
    }

    /// FR-CAP-007 "A re-applied value that the camera does not keep": a
    /// different read-back value and a refused write are errors.
    #[test]
    fn fr_cap_007_a_different_read_back_of_a_stored_value_is_an_error() {
        assert_eq!(reapply_error(&json!(200), Ok(json!(200))), None);
        assert_eq!(reapply_error(&json!(1), Ok(json!(true))), None);
        assert_eq!(
            reapply_error(&json!(200), Ok(json!(192))).as_deref(),
            Some("The camera reads back 192 instead of 200")
        );
        assert_eq!(
            reapply_error(&json!(200), Err("Read-only".to_owned())).as_deref(),
            Some("Read-only")
        );
    }
}
