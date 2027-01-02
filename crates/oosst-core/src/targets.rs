//! Target definition loading and validation (FR-SCO-001, docs/07 §3) and
//! projectile-diameter precedence (FR-SCO-006, docs/07 §4).

use crate::Target;
use std::fmt;

/// Uniform-step tolerance for `decimal.model = linear` (docs/07 §3).
const LINEAR_STEP_TOLERANCE_UM: i64 = 50;

/// Why a target definition was rejected. Each variant names the offending
/// field so the custom-target editor can show it.
#[derive(Clone, Debug, PartialEq)]
pub enum TargetError {
    Parse(String),
    Schema(String),
    Id(String),
    Name,
    Rings(String),
    Black,
    DetectionReference,
    InnerTen(String),
    Projectile,
    Gauging(String),
    Decimal(String),
    Card,
}

impl fmt::Display for TargetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(e) => write!(f, "target JSON: {e}"),
            Self::Schema(s) => write!(f, "schema must be `oosst.target.v1`, got `{s}`"),
            Self::Id(id) => write!(f, "id `{id}` must match ^[a-z0-9_]+$"),
            Self::Name => f.write_str("name must not be empty"),
            Self::Rings(why) => write!(f, "rings: {why}"),
            Self::Black => write!(f, "black.diameter_mm must be {SIZE}"),
            Self::DetectionReference => write!(
                f,
                "detection_reference must be a black_disk, and its diameter_mm must be {SIZE}"
            ),
            Self::InnerTen(why) => write!(f, "inner_ten: {why}"),
            Self::Projectile => write!(f, "default_projectile_diameter_mm must be {SIZE}"),
            Self::Gauging(g) => write!(f, "gauging must be `outward` or `inward`, got `{g}`"),
            Self::Decimal(why) => write!(f, "decimal: {why}"),
            Self::Card => write!(f, "each card dimension must be {SIZE}"),
        }
    }
}

impl std::error::Error for TargetError {}

/// The largest size in a target definition, mm (docs/07 §3). The scoring
/// calculates with integer micrometres (docs/07 §4). This limit keeps each
/// product in the range of an `i64`.
pub const MAX_SIZE_MM: f64 = 10_000.0;

/// The rule of a size in the error texts.
const SIZE: &str = "more than 0 mm and 10000 mm or less";

/// True for a size that a target definition can have, mm.
fn is_size(value: f64) -> bool {
    value > 0.0 && value <= MAX_SIZE_MM
}

fn radius_um(diameter_mm: f64) -> i64 {
    (diameter_mm * 500.0).round() as i64
}

impl Target {
    /// Parses and validates a target definition (built-in or custom).
    /// Implements FR-SCO-001 (docs/07 §3).
    pub fn load(json: &str) -> Result<Target, TargetError> {
        let target: Target =
            serde_json::from_str(json).map_err(|e| TargetError::Parse(e.to_string()))?;
        target.validate()?;
        Ok(target)
    }

    /// Parses and validates the target document of a client (FR-SCO-001,
    /// NFR-SEC-003). The error names the path of each refused field.
    ///
    /// # Errors
    ///
    /// As [`Target::load`].
    pub fn from_client(document: serde_json::Value) -> Result<Target, TargetError> {
        let target: Target = crate::settings::parse_client_value(document)
            .map_err(|errors| TargetError::Parse(errors.join("; ")))?;
        target.validate()?;
        Ok(target)
    }

    /// The target with the effective projectile diameter of a session
    /// (FR-SCO-006). Scores, corrections, metrics and drawings read
    /// `default_projectile_diameter_mm`, so all of them use this diameter.
    /// `None` and a value that is not a size (`MAX_SIZE_MM`) keep the default.
    #[must_use]
    pub fn with_projectile(mut self, projectile_mm: Option<f64>) -> Target {
        if let Some(mm) = projectile_mm.filter(|mm| is_size(*mm)) {
            self.default_projectile_diameter_mm = mm;
        }
        self
    }

    /// Checks every rule of docs/07 §3 and `schemas/target.v1.schema.json`
    /// that serde's types do not already enforce.
    pub fn validate(&self) -> Result<(), TargetError> {
        if self.schema != "oosst.target.v1" {
            return Err(TargetError::Schema(self.schema.clone()));
        }
        if self.id.is_empty()
            || !self
                .id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        {
            return Err(TargetError::Id(self.id.clone()));
        }
        if self.name.trim().is_empty() {
            return Err(TargetError::Name);
        }
        self.validate_rings()?;
        if !is_size(self.black.diameter_mm) {
            return Err(TargetError::Black);
        }
        match &self.detection_reference {
            Some(r) if r.feature == "black_disk" && is_size(r.diameter_mm) => {}
            _ => return Err(TargetError::DetectionReference),
        }
        self.validate_inner_ten()?;
        if !is_size(self.default_projectile_diameter_mm) {
            return Err(TargetError::Projectile);
        }
        if !["outward", "inward"].contains(&self.gauging.as_str()) {
            return Err(TargetError::Gauging(self.gauging.clone()));
        }
        self.validate_decimal()?;
        let card = &self.card;
        // An absent card deserializes as 0×0; a present one must be positive.
        let absent = card.width_mm == 0.0 && card.height_mm == 0.0;
        if !absent && !(is_size(card.width_mm) && is_size(card.height_mm)) {
            return Err(TargetError::Card);
        }
        Ok(())
    }

    fn validate_rings(&self) -> Result<(), TargetError> {
        let rings = &self.rings;
        if rings.is_empty() {
            return Err(TargetError::Rings("at least one ring is required".into()));
        }
        for ring in rings {
            if !(1..=10).contains(&ring.score) {
                return Err(TargetError::Rings(format!(
                    "score {} is outside 1-10",
                    ring.score
                )));
            }
            if !is_size(ring.diameter_mm) {
                return Err(TargetError::Rings(format!(
                    "the diameter of ring {} must be {SIZE}",
                    ring.score
                )));
            }
        }
        for pair in rings.windows(2) {
            if pair[1].score >= pair[0].score {
                return Err(TargetError::Rings(
                    "scores must be strictly decreasing outwards".into(),
                ));
            }
            if pair[1].diameter_mm <= pair[0].diameter_mm {
                return Err(TargetError::Rings(
                    "diameters must be strictly increasing outwards".into(),
                ));
            }
        }
        Ok(())
    }

    fn validate_inner_ten(&self) -> Result<(), TargetError> {
        let inner = &self.inner_ten;
        match inner.rule.as_str() {
            "none" => Ok(()),
            "touch" | "shot_out" if is_size(inner.reference_diameter_mm) => Ok(()),
            "touch" | "shot_out" => Err(TargetError::InnerTen(format!(
                "for touch and shot_out, reference_diameter_mm must be {SIZE}"
            ))),
            "decimal_threshold" => match inner.threshold_tenths {
                Some(t) if (10..=109).contains(&t) => Ok(()),
                _ => Err(TargetError::InnerTen(
                    "decimal_threshold needs threshold_tenths in 10-109".into(),
                )),
            },
            other => Err(TargetError::InnerTen(format!("unknown rule `{other}`"))),
        }
    }

    fn validate_decimal(&self) -> Result<(), TargetError> {
        let decimal = &self.decimal;
        if !(10..=109).contains(&decimal.max_tenths) {
            return Err(TargetError::Decimal("max_tenths must be in 10-109".into()));
        }
        match decimal.model.as_str() {
            "linear" | "equal_tenths_of_10band" => {
                if self.rings.len() < 2 {
                    return Err(TargetError::Decimal(format!(
                        "model `{}` needs at least two rings for the ring step",
                        decimal.model
                    )));
                }
                let radii: Vec<i64> = self
                    .rings
                    .iter()
                    .map(|r| radius_um(r.diameter_mm))
                    .collect();
                let step = radii[1] - radii[0];
                if radii
                    .windows(2)
                    .any(|p| ((p[1] - p[0]) - step).abs() > LINEAR_STEP_TOLERANCE_UM)
                {
                    return Err(TargetError::Decimal(
                        "ring radius step is not uniform within ±0.05 mm; use model `per_band`"
                            .into(),
                    ));
                }
                Ok(())
            }
            "per_band" if self.rings.len() >= 2 => Ok(()),
            "per_band" => Err(TargetError::Decimal(
                "model `per_band` needs at least two rings".into(),
            )),
            other => Err(TargetError::Decimal(format!("unknown model `{other}`"))),
        }
    }
}

/// The projectile diameters that can set the effective value, mm
/// (FR-SCO-006). `None` means that the source gives no value.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ProjectileSources {
    /// `projectile_diameter_mm` of the discipline (`data/disciplines.json`).
    pub discipline_mm: Option<f64>,
    /// The projectile override of the equipment profile.
    pub equipment_mm: Option<f64>,
    /// The projectile override of the New session dialog.
    pub session_mm: Option<f64>,
}

/// Effective projectile diameter: session override > equipment override >
/// discipline > target default (FR-SCO-006, docs/07 §4). Non-positive or
/// non-finite values are ignored in favour of the next source.
pub fn effective_projectile_mm(target: &Target, sources: ProjectileSources) -> f64 {
    [
        sources.session_mm,
        sources.equipment_mm,
        sources.discipline_mm,
    ]
    .into_iter()
    .flatten()
    .find(|value| is_size(*value))
    .unwrap_or(target.default_projectile_diameter_mm)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::score_shot;
    use serde_json::{json, Value};

    const BUILT_IN: [&str; 5] = [
        include_str!("../../../data/targets/issf_10m_air_rifle.json"),
        include_str!("../../../data/targets/issf_10m_air_pistol.json"),
        include_str!("../../../data/targets/issf_25m_precision_pistol.json"),
        include_str!("../../../data/targets/issf_25m_rapid_fire_pistol.json"),
        include_str!("../../../data/targets/issf_50m_rifle.json"),
    ];

    fn custom() -> Value {
        json!({
            "schema": "oosst.target.v1", "id": "club_custom", "name": "Club custom",
            "rings": [{"score": 10, "diameter_mm": 10.0}, {"score": 9, "diameter_mm": 30.0},
                      {"score": 8, "diameter_mm": 60.0}],
            "black": {"diameter_mm": 30.0},
            "inner_ten": {"rule": "none"},
            "default_projectile_diameter_mm": 4.5, "gauging": "outward",
            "decimal": {"model": "per_band", "max_tenths": 109},
            "detection_reference": {"feature": "black_disk", "diameter_mm": 30.0}
        })
    }

    fn rejects(mutate: impl FnOnce(&mut Value)) -> TargetError {
        let mut value = custom();
        mutate(&mut value);
        Target::load(&value.to_string()).expect_err("target should be rejected")
    }

    #[test]
    fn fr_sco_001_all_built_in_targets_load_and_validate() {
        for json in BUILT_IN {
            let target = Target::load(json).unwrap_or_else(|e| panic!("{e}"));
            assert!(target.detection_reference.is_some());
        }
    }

    /// NFR-SEC-003: the target document of a client gives the same target
    /// as the parse of a stored one, and an error names each refused field.
    #[test]
    fn nfr_sec_003_a_client_target_goes_through_the_schema() {
        for json in BUILT_IN {
            let stored = Target::load(json).expect("built-in target");
            let client = Target::from_client(serde_json::from_str(json).expect("json"));
            assert_eq!(
                format!("{:?}", client.expect("target")),
                format!("{stored:?}")
            );
        }
        let mut wrong = custom();
        wrong["rings"][0]["score"] = json!("ten");
        wrong["black"]["diameter_mm"] = json!(null);
        let error = Target::from_client(wrong).expect_err("refused").to_string();
        assert!(error.contains("rings[0].score"), "{error}");
        assert!(error.contains("black.diameter_mm"), "{error}");
    }

    #[test]
    fn fr_sco_001_custom_target_validation_rules() {
        assert!(Target::load(&custom().to_string()).is_ok());
        assert!(matches!(
            rejects(|v| v["schema"] = json!("oosst.target.v2")),
            TargetError::Schema(_)
        ));
        assert!(matches!(
            rejects(|v| v["id"] = json!("Club-1")),
            TargetError::Id(_)
        ));
        assert_eq!(rejects(|v| v["name"] = json!(" ")), TargetError::Name);
        assert!(matches!(
            rejects(|v| v["rings"][1]["score"] = json!(10)),
            TargetError::Rings(m) if m.contains("decreasing")
        ));
        assert!(matches!(
            rejects(|v| v["rings"][2]["diameter_mm"] = json!(20.0)),
            TargetError::Rings(m) if m.contains("increasing")
        ));
        assert!(matches!(
            rejects(|v| v["rings"] = json!([])),
            TargetError::Rings(_)
        ));
        assert!(matches!(
            rejects(|v| v["rings"][0]["score"] = json!(11)),
            TargetError::Rings(_)
        ));
        assert_eq!(
            rejects(|v| v["black"]["diameter_mm"] = json!(0.0)),
            TargetError::Black
        );
        assert_eq!(
            rejects(|v| v["detection_reference"]["diameter_mm"] = json!(-1.0)),
            TargetError::DetectionReference
        );
        assert!(matches!(
            rejects(|v| v["inner_ten"] = json!({"rule": "touch", "reference_diameter_mm": 0.0})),
            TargetError::InnerTen(_)
        ));
        assert!(matches!(
            rejects(|v| v["inner_ten"] =
                json!({"rule": "decimal_threshold", "reference_diameter_mm": 0.0})),
            TargetError::InnerTen(_)
        ));
        assert!(matches!(
            rejects(|v| v["gauging"] = json!("sideways")),
            TargetError::Gauging(_)
        ));
        assert_eq!(
            rejects(|v| v["default_projectile_diameter_mm"] = json!(0.0)),
            TargetError::Projectile
        );
        // A larger size would leave the range of the integer calculation.
        assert_eq!(
            rejects(|v| v["black"]["diameter_mm"] = json!(MAX_SIZE_MM + 1.0)),
            TargetError::Black
        );
        assert_eq!(
            rejects(|v| v["default_projectile_diameter_mm"] = json!(1e300)),
            TargetError::Projectile
        );
        assert!(TargetError::Black
            .to_string()
            .contains(&format!("{MAX_SIZE_MM} mm")));
        assert!(matches!(
            rejects(|v| v["decimal"]["max_tenths"] = json!(110)),
            TargetError::Decimal(_)
        ));
        assert!(matches!(
            rejects(|v| v["decimal"]["model"] = json!("quadratic")),
            TargetError::Decimal(_)
        ));
        assert_eq!(
            rejects(|v| v["card"] = json!({"width_mm": 100.0, "height_mm": -1.0})),
            TargetError::Card
        );
        assert!(matches!(
            rejects(|v| v["black"] = json!(null)),
            TargetError::Parse(_)
        ));
    }

    /// The limits of the fields that only some rules and models use.
    #[test]
    fn fr_sco_001_the_limits_of_the_inner_ten_the_rings_and_the_card() {
        let loads = |mutate: &dyn Fn(&mut Value)| {
            let mut value = custom();
            mutate(&mut value);
            Target::load(&value.to_string())
        };
        for (tenths, valid) in [(9, false), (10, true), (109, true), (110, false)] {
            let result = loads(&|v| {
                v["inner_ten"] = json!({"rule": "decimal_threshold",
                    "reference_diameter_mm": 0.0, "threshold_tenths": tenths});
            });
            assert_eq!(result.is_ok(), valid, "{tenths}");
        }
        for model in ["per_band", "linear"] {
            for (rings, valid) in [(1, false), (2, true)] {
                let result = loads(&|v| {
                    v["decimal"]["model"] = json!(model);
                    let list = v["rings"].as_array().expect("rings")[..rings].to_vec();
                    v["rings"] = json!(list);
                });
                assert_eq!(result.is_ok(), valid, "{model} with {rings} rings");
            }
        }
        // A card without one of its sizes is an error. No card is correct.
        for (width, height, valid) in [(0.0, 0.0, true), (100.0, 0.0, false), (0.0, 100.0, false)] {
            let result = loads(&|v| v["card"] = json!({"width_mm": width, "height_mm": height}));
            assert_eq!(result.is_ok(), valid, "{width} × {height}");
        }
    }

    #[test]
    fn fr_sco_001_linear_model_requires_uniform_ring_step() {
        // Radii 5, 15, 30 mm: steps 10 and 15 are not uniform.
        let error = rejects(|v| v["decimal"]["model"] = json!("linear"));
        assert!(matches!(error, TargetError::Decimal(m) if m.contains("per_band")));
        // Within ±0.05 mm is accepted.
        let mut uniform = custom();
        uniform["decimal"]["model"] = json!("linear");
        uniform["rings"][2]["diameter_mm"] = json!(50.08);
        assert!(Target::load(&uniform.to_string()).is_ok());
    }

    #[test]
    fn fr_sco_003_per_band_decimal_for_non_uniform_rings() {
        // S10 = 7.25, S9 = 17.25, S8 = 32.25 mm (outward, r_p = 2.25).
        let target = Target::load(&custom().to_string()).unwrap();
        let tenths = |d: f64| score_shot(&target, d, 0.0, 4.5).unwrap().score_tenths;
        assert_eq!(tenths(0.0), 107); // top ring borrows b = S9 − S10 = 10 mm
        assert_eq!(tenths(7.25), 100);
        assert_eq!(tenths(7.251), 99);
        assert_eq!(tenths(12.25), 95); // 90 + floor(10·5/10)
        assert_eq!(tenths(20.0), 88); // 80 + floor(10·12.25/15)
        assert_eq!(tenths(32.25), 80);
        assert_eq!(tenths(32.251), 0);
    }

    /// docs/07 §4.2: the decimal score of a shot is in the ring of its
    /// integer score, also when the highest ring is not 10, when the steps
    /// use the ±0.05 mm tolerance, and when the target has no odd rings.
    #[test]
    fn fr_sco_003_decimal_score_stays_in_the_ring_of_the_integer_score() {
        let rings: [&[(u8, f64)]; 4] = [
            &[(5, 20.0), (4, 30.0), (3, 40.0)],
            &[(10, 11.5), (9, 27.5), (8, 43.6)],
            &[(10, 11.5), (9, 27.5), (8, 43.4), (7, 59.4)],
            &[(10, 20.0), (8, 40.0), (6, 60.0)],
        ];
        for rings in rings {
            for model in ["linear", "per_band", "equal_tenths_of_10band"] {
                let mut value = custom();
                value["decimal"]["model"] = json!(model);
                value["rings"] = rings
                    .iter()
                    .map(|(score, diameter)| json!({"score": score, "diameter_mm": diameter}))
                    .collect();
                let target = Target::load(&value.to_string()).unwrap();
                for d_um in 0..35_000 {
                    let d_mm = f64::from(d_um) / 1000.0;
                    let score = score_shot(&target, d_mm, 0.0, 4.5).unwrap();
                    assert_eq!(
                        score.score_tenths / 10,
                        u16::from(score.score_int),
                        "{model} {rings:?}: {d_mm} mm gives {} tenths",
                        score.score_tenths
                    );
                }
            }
        }
    }

    /// Inward gauging (docs/07 §4): S_n = R_n − r_p. Here r_p = 2.25 mm,
    /// so S10 = 2.75, S9 = 12.75 and S8 = 27.75 mm.
    #[test]
    fn fr_sco_002_inward_gauging_subtracts_the_projectile_radius() {
        let mut value = custom();
        value["gauging"] = json!("inward");
        let target = Target::load(&value.to_string()).unwrap();
        let score = |d: f64| {
            let score = score_shot(&target, d, 0.0, 4.5).unwrap();
            (score.score_int, score.score_tenths)
        };
        assert_eq!(score(0.0), (10, 102)); // 100 + floor(10·2.75/10)
        assert_eq!(score(2.75), (10, 100));
        assert_eq!(score(2.751), (9, 99));
        assert_eq!(score(12.75), (9, 90));
        assert_eq!(score(12.751), (8, 89));
        assert_eq!(score(27.75), (8, 80));
        assert_eq!(score(27.751), (0, 0));
    }

    /// Inward gauging with a ring that is smaller than the projectile:
    /// S_n is negative, so no shot scores the ring at any distance.
    #[test]
    fn fr_sco_002_inward_ring_smaller_than_the_projectile_scores_no_shot() {
        for model in ["per_band", "linear", "equal_tenths_of_10band"] {
            let mut value = custom();
            value["gauging"] = json!("inward");
            value["decimal"]["model"] = json!(model);
            // R10 = 1, R9 = 6 and R8 = 11 mm: S10 = −1.25, S9 = 3.75, S8 = 8.75 mm.
            value["rings"] = json!([{"score": 10, "diameter_mm": 2.0},
                {"score": 9, "diameter_mm": 12.0}, {"score": 8, "diameter_mm": 22.0}]);
            value["inner_ten"] = json!({"rule": "touch", "reference_diameter_mm": 2.0});
            let target = Target::load(&value.to_string()).unwrap();
            for (d, int, tenths) in [
                (0.0, 9, 97), // 90 + floor(10·3.75/5)
                (3.75, 9, 90),
                (3.751, 8, 89),
                (8.75, 8, 80),
                (8.751, 0, 0),
                (100.0, 0, 0),
                (1e300, 0, 0),
            ] {
                let score = score_shot(&target, d, 0.0, 4.5).unwrap();
                assert_eq!(
                    (score.score_int, score.score_tenths),
                    (int, tenths),
                    "{model} {d} mm"
                );
                assert!(!score.inner_ten, "{model} {d} mm");
            }
            let limit = |ring| crate::ring_score_limit_mm(&target, ring, 4.5);
            assert_eq!((limit(10), limit(9)), (None, Some(3.75)));
        }
    }

    /// The rule `decimal_threshold` gives an inner ten from the decimal
    /// score (docs/07 §4.4). A threshold below 100 needs a ten too.
    #[test]
    fn fr_sco_004_decimal_threshold_rule_uses_the_decimal_score() {
        let inner = |threshold: u16, d: f64| {
            let mut value = custom();
            value["inner_ten"] = json!({"rule": "decimal_threshold", "reference_diameter_mm": 0.0,
                "threshold_tenths": threshold});
            let target = Target::load(&value.to_string()).unwrap();
            let score = score_shot(&target, d, 0.0, 4.5).unwrap();
            (score.score_tenths, score.inner_ten)
        };
        // S10 = 7.25 mm and the band is 10 mm wide: 105 ends at 2.25 mm.
        assert_eq!(inner(105, 0.0), (107, true));
        assert_eq!(inner(105, 2.25), (105, true));
        assert_eq!(inner(105, 2.251), (104, false));
        assert_eq!(inner(90, 7.25), (100, true));
        assert_eq!(inner(90, 7.251), (99, false));
    }

    #[test]
    fn fr_sco_003_equal_tenths_of_10band_splits_the_top_zone() {
        // Q-SCO-1 alternative on the 25 m precision face: S10 = 25 + 2.8 = 27.8 mm.
        let mut value: Value = serde_json::from_str(BUILT_IN[2]).unwrap();
        value["decimal"]["model"] = json!("equal_tenths_of_10band");
        let target = Target::load(&value.to_string()).unwrap();
        let tenths = |d: f64| score_shot(&target, d, 0.0, 5.6).unwrap().score_tenths;
        assert_eq!(tenths(0.0), 109);
        assert_eq!(tenths(13.9), 105);
        assert_eq!(tenths(27.8), 100);
        // Outside the 10 zone the linear model applies (S9 = 52.8, w = 25).
        assert_eq!(tenths(27.801), 99);
        assert_eq!(tenths(52.8), 90);
    }

    #[test]
    fn fr_sco_006_projectile_override_precedence() {
        let target = Target::load(BUILT_IN[1]).unwrap();
        let mm = |discipline_mm, equipment_mm| {
            effective_projectile_mm(
                &target,
                ProjectileSources {
                    discipline_mm,
                    equipment_mm,
                    session_mm: None,
                },
            )
        };
        assert_eq!(mm(None, None), 4.5);
        assert_eq!(mm(Some(5.6), None), 5.6);
        assert_eq!(mm(Some(5.6), Some(9.65)), 9.65);
        assert_eq!(mm(Some(5.6), Some(0.0)), 5.6);
        assert_eq!(mm(Some(f64::NAN), None), 4.5);
    }

    /// Session override > equipment override > discipline > target.
    /// FR-SCO-006: a target with the effective projectile gives it to the
    /// scores and to a correction. An invalid value keeps the default.
    #[test]
    fn fr_sco_006_a_target_with_the_effective_projectile() {
        let target = || -> Target {
            serde_json::from_str(include_str!(
                "../../../data/targets/issf_10m_air_pistol.json"
            ))
            .expect("target")
        };
        let at = crate::AimPosition {
            x_mm: 8.3,
            y_mm: 0.0,
        };
        let score = |target: &Target| crate::correction::rescore(target, at).expect("score");
        assert_eq!(score(&target()).score_int, 9);
        let wide = target().with_projectile(Some(5.6));
        assert_eq!(wide.default_projectile_diameter_mm, 5.6);
        assert_eq!(score(&wide).score_int, 10);
        for invalid in [None, Some(0.0), Some(-1.0), Some(f64::NAN), Some(1e300)] {
            let kept = target().with_projectile(invalid);
            assert_eq!(kept.default_projectile_diameter_mm, 4.5);
        }
    }

    #[test]
    fn fr_sco_006_override_order() {
        let target = Target::load(BUILT_IN[1]).unwrap();
        let all = ProjectileSources {
            discipline_mm: Some(5.6),
            equipment_mm: Some(7.62),
            session_mm: Some(9.65),
        };
        assert_eq!(effective_projectile_mm(&target, all), 9.65);
        let no_session = ProjectileSources {
            session_mm: None,
            ..all
        };
        assert_eq!(effective_projectile_mm(&target, no_session), 7.62);
        let invalid_session = ProjectileSources {
            session_mm: Some(-1.0),
            ..all
        };
        assert_eq!(effective_projectile_mm(&target, invalid_session), 7.62);
        let discipline_only = ProjectileSources {
            discipline_mm: Some(5.6),
            ..ProjectileSources::default()
        };
        assert_eq!(effective_projectile_mm(&target, discipline_only), 5.6);
    }
}
