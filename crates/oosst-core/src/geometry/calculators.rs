//! Calculators that answer a question of the shooter: which lens to buy,
//! where to stand with an existing card, and how many clicks the sight
//! needs (FR-TOOL-006/007/008, docs/06 §3, docs/10 §7).
//!
//! Pure functions only (A1). "Nominal" millimetres are millimetres on the
//! full-size target (A8).

use super::reduced::{
    black_px_for_focal, black_px_range, positive, print_scale, BlackPxRange, ToolInputError,
};
use serde::{Deserialize, Serialize};

/// The usual focal lengths of M12 and CS lenses, mm.
pub const LENS_FOCALS_MM: [f64; 10] = [6.0, 8.0, 12.0, 16.0, 25.0, 35.0, 50.0, 75.0, 90.0, 100.0];

/// The inputs of the lens comparison (FR-TOOL-006).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LensTableInput {
    pub nominal_distance_mm: f64,
    pub practice_distance_mm: f64,
    pub eye_offset_mm: f64,
    pub pixel_pitch_um: f64,
    pub width_px: u32,
    pub height_px: u32,
    pub black_diameter_mm: f64,
    /// The black diameter in the image that the user wants.
    pub wanted_black_px: f64,
}

/// One lens of the comparison.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LensRow {
    pub focal_mm: f64,
    pub black_px: f64,
    pub black_px_range: BlackPxRange,
    /// The field of view in nominal mm.
    pub fov_x_mm: f64,
    pub fov_y_mm: f64,
    /// How far the aim can move from the centre while the whole black stays
    /// in the image, in nominal mm. Zero when the black does not fit.
    pub travel_mm: f64,
    /// The first choice for this discipline and camera.
    pub best: bool,
}

/// The usual lenses for a discipline and a camera (FR-TOOL-006). The first
/// choice has a recommended black diameter, lets the aim move by one black
/// diameter, and gives the black diameter nearest to the wanted one (as a
/// ratio). Without such a lens, no row is the first choice.
pub fn lens_table(input: &LensTableInput) -> Result<Vec<LensRow>, ToolInputError> {
    let k = print_scale(
        input.practice_distance_mm,
        input.nominal_distance_mm,
        input.eye_offset_mm,
    )?;
    let pitch_mm = positive("pixel_pitch_um", input.pixel_pitch_um)? / 1_000.0;
    let black_mm = positive("black_diameter_mm", input.black_diameter_mm)?;
    let wanted = positive("wanted_black_px", input.wanted_black_px)?;
    if input.width_px == 0 {
        return Err(ToolInputError { field: "width_px" });
    }
    if input.height_px == 0 {
        return Err(ToolInputError { field: "height_px" });
    }
    let short_side = input.width_px.min(input.height_px);
    let mut rows = Vec::with_capacity(LENS_FOCALS_MM.len());
    for focal_mm in LENS_FOCALS_MM {
        let black_px =
            black_px_for_focal(focal_mm, black_mm, input.practice_distance_mm, pitch_mm, k)?;
        let px_per_mm = black_px / black_mm;
        rows.push(LensRow {
            focal_mm,
            black_px,
            black_px_range: black_px_range(black_px, short_side),
            fov_x_mm: f64::from(input.width_px) / px_per_mm,
            fov_y_mm: f64::from(input.height_px) / px_per_mm,
            travel_mm: ((f64::from(short_side) / px_per_mm - black_mm) / 2.0).max(0.0),
            best: false,
        });
    }
    // The ratio is 1 for the wanted diameter and larger on both sides.
    let ratio = |row: &LensRow| (row.black_px / wanted).max(wanted / row.black_px);
    if let Some(best) = rows
        .iter_mut()
        .filter(|row| row.black_px_range == BlackPxRange::Recommended && row.travel_mm >= black_mm)
        .min_by(|a, b| ratio(a).total_cmp(&ratio(b)))
    {
        best.best = true;
    }
    Ok(rows)
}

/// The inputs of the distance for an existing card (FR-TOOL-007).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CardDistanceInput {
    pub nominal_distance_mm: f64,
    pub eye_offset_mm: f64,
    /// The black diameter of the full-size target.
    pub black_diameter_mm: f64,
    /// The black diameter that the user measured on the card.
    pub measured_black_mm: f64,
}

/// The distance for an existing card.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CardDistance {
    pub k: f64,
    /// From the muzzle to the card.
    pub practice_distance_mm: f64,
}

/// The practice distance at which a card with a known black diameter looks
/// like the full-size target at the official distance (FR-TOOL-007):
/// `D = k · (D_nom + e) − e` with `k = measured / black`.
pub fn card_distance(input: &CardDistanceInput) -> Result<CardDistance, ToolInputError> {
    let nominal = positive("nominal_distance_mm", input.nominal_distance_mm)?;
    let black = positive("black_diameter_mm", input.black_diameter_mm)?;
    let measured = positive("measured_black_mm", input.measured_black_mm)?;
    if !input.eye_offset_mm.is_finite() || input.eye_offset_mm < 0.0 {
        return Err(ToolInputError {
            field: "eye_offset_mm",
        });
    }
    let k = measured / black;
    let distance = k * (nominal + input.eye_offset_mm) - input.eye_offset_mm;
    // A card that is larger than the target, or so small that the muzzle
    // would touch it, has no practice distance.
    if k > 1.0 || distance <= 0.0 {
        return Err(ToolInputError {
            field: "measured_black_mm",
        });
    }
    Ok(CardDistance {
        k,
        practice_distance_mm: distance,
    })
}

/// The inputs of the sight adjustment (FR-TOOL-008).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SightInput {
    /// The mean point of impact relative to the centre, nominal mm: right
    /// and up are positive.
    pub mpi_x_mm: f64,
    pub mpi_y_mm: f64,
    /// How far one click moves the impact at `click_distance_mm`, mm.
    pub click_mm: f64,
    /// The distance for which the manual of the gun gives `click_mm`.
    pub click_distance_mm: f64,
    pub nominal_distance_mm: f64,
}

/// The sight adjustment. A positive value moves the impact to the right or up.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SightClicks {
    pub clicks_x: i32,
    pub clicks_y: i32,
    /// How far one click moves the impact on the official target, mm.
    pub click_nominal_mm: f64,
    /// The mean point of impact after the clicks, nominal mm.
    pub rest_x_mm: f64,
    pub rest_y_mm: f64,
}

/// The most clicks of one axis: more is an input error, not a correction.
const MAX_CLICKS: f64 = 1_000.0;

/// The clicks that move the mean point of impact to the centre (FR-TOOL-008).
/// The effect of a click is an angle, so its size on the target grows with
/// the distance: `c_nom = click · D_nom / D_click`.
pub fn sight_clicks(input: &SightInput) -> Result<SightClicks, ToolInputError> {
    let click_nominal_mm = positive("click_mm", input.click_mm)?
        * positive("nominal_distance_mm", input.nominal_distance_mm)?
        / positive("click_distance_mm", input.click_distance_mm)?;
    let axis = |field: &'static str, mpi: f64| -> Result<(i32, f64), ToolInputError> {
        let clicks = libm::round(-mpi / click_nominal_mm);
        if !clicks.is_finite() || clicks.abs() > MAX_CLICKS {
            return Err(ToolInputError { field });
        }
        // At most 1000, so the cast is exact.
        #[allow(clippy::cast_possible_truncation)]
        let count = clicks as i32;
        Ok((count, mpi + clicks * click_nominal_mm))
    };
    let (clicks_x, rest_x_mm) = axis("mpi_x_mm", input.mpi_x_mm)?;
    let (clicks_y, rest_y_mm) = axis("mpi_y_mm", input.mpi_y_mm)?;
    Ok(SightClicks {
        clicks_x,
        clicks_y,
        click_nominal_mm,
        rest_x_mm,
        rest_y_mm,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tolerance: f64) -> bool {
        (a - b).abs() <= tolerance
    }

    /// 10 m Air Pistol at the official distance, a camera with 3 µm pixels.
    fn air_pistol() -> LensTableInput {
        LensTableInput {
            nominal_distance_mm: 10_000.0,
            practice_distance_mm: 10_000.0,
            eye_offset_mm: 700.0,
            pixel_pitch_um: 3.0,
            width_px: 1280,
            height_px: 800,
            black_diameter_mm: 59.5,
            wanted_black_px: 100.0,
        }
    }

    fn row(rows: &[LensRow], focal_mm: f64) -> LensRow {
        *rows.iter().find(|row| row.focal_mm == focal_mm).unwrap()
    }

    #[test]
    fn fr_tool_006_the_table_shows_the_black_and_the_travel_of_each_lens() {
        let rows = lens_table(&air_pistol()).unwrap();
        assert_eq!(rows.len(), LENS_FOCALS_MM.len());
        // docs/06 §3: 50 mm gives 99 px for the air pistol target.
        let fifty = row(&rows, 50.0);
        assert!(close(fifty.black_px, 99.17, 0.01), "{}", fifty.black_px);
        assert!(close(fifty.fov_x_mm, 768.0, 1e-6));
        assert!(close(fifty.fov_y_mm, 480.0, 1e-6));
        assert!(close(fifty.travel_mm, (480.0 - 59.5) / 2.0, 1e-6));
        assert_eq!(row(&rows, 25.0).black_px_range, BlackPxRange::Outside);
        assert_eq!(row(&rows, 35.0).black_px_range, BlackPxRange::Acceptable);
    }

    #[test]
    fn fr_tool_006_the_first_choice_is_nearest_to_the_wanted_black() {
        let best = |input: &LensTableInput| {
            let rows = lens_table(input).unwrap();
            assert!(rows.iter().filter(|row| row.best).count() <= 1);
            rows.iter().find(|row| row.best).map(|row| row.focal_mm)
        };
        assert_eq!(best(&air_pistol()), Some(50.0));
        // The smaller black of the air rifle target needs a longer lens.
        let rifle = LensTableInput {
            black_diameter_mm: 30.5,
            ..air_pistol()
        };
        assert_eq!(best(&rifle), Some(100.0));
        let large = LensTableInput {
            wanted_black_px: 200.0,
            ..air_pistol()
        };
        assert_eq!(best(&large), Some(100.0));
        // 160 px in height let the aim move by only 18 mm with 50 mm.
        let small = LensTableInput {
            width_px: 320,
            height_px: 160,
            ..air_pistol()
        };
        assert_eq!(best(&small), None);
    }

    #[test]
    fn fr_tool_006_a_black_that_does_not_fit_has_no_travel() {
        let rows = lens_table(&LensTableInput {
            width_px: 160,
            height_px: 120,
            ..air_pistol()
        })
        .unwrap();
        let long = row(&rows, 75.0);
        assert_eq!(long.travel_mm, 0.0);
        assert_eq!(long.black_px_range, BlackPxRange::Outside);
    }

    #[test]
    fn fr_tool_007_the_distance_of_a_card_reverses_the_print_scale() {
        let input = CardDistanceInput {
            nominal_distance_mm: 10_000.0,
            eye_offset_mm: 700.0,
            black_diameter_mm: 59.5,
            measured_black_mm: 0.0,
        };
        for distance in [2_000.0, 5_000.0, 10_000.0] {
            let k = print_scale(distance, 10_000.0, 700.0).unwrap();
            let back = card_distance(&CardDistanceInput {
                measured_black_mm: 59.5 * k,
                ..input
            })
            .unwrap();
            assert!(close(back.practice_distance_mm, distance, 1e-6));
            assert!(close(back.k, k, 1e-12));
        }
        // An eye at the muzzle has the offset 0. A negative offset is an error.
        let eye = |eye_offset_mm: f64| {
            card_distance(&CardDistanceInput {
                measured_black_mm: 11.9,
                eye_offset_mm,
                ..input
            })
        };
        assert!(close(eye(0.0).unwrap().practice_distance_mm, 2_000.0, 1e-6));
        assert_eq!(eye(-1.0).unwrap_err().field, "eye_offset_mm");
        // Larger than the official target, and too small to stand anywhere.
        for measured_black_mm in [60.0, 3.0, 0.0, f64::NAN] {
            let error = card_distance(&CardDistanceInput {
                measured_black_mm,
                ..input
            })
            .unwrap_err();
            assert_eq!(error.field, "measured_black_mm");
        }
    }

    #[test]
    fn fr_tool_008_clicks_move_the_group_to_the_centre() {
        let input = SightInput {
            mpi_x_mm: -8.0,
            mpi_y_mm: 5.0,
            click_mm: 1.5,
            click_distance_mm: 10_000.0,
            nominal_distance_mm: 10_000.0,
        };
        // The group is left and high: 5 clicks to the right, 3 clicks down.
        let clicks = sight_clicks(&input).unwrap();
        assert_eq!((clicks.clicks_x, clicks.clicks_y), (5, -3));
        assert!(close(clicks.rest_x_mm, -0.5, 1e-9));
        assert!(close(clicks.rest_y_mm, 0.5, 1e-9));
        // The same sight at 25 m: one click is 2.5 times as large.
        let far = sight_clicks(&SightInput {
            nominal_distance_mm: 25_000.0,
            ..input
        })
        .unwrap();
        assert!(close(far.click_nominal_mm, 3.75, 1e-12));
        assert_eq!((far.clicks_x, far.clicks_y), (2, -1));
    }

    #[test]
    fn fr_tool_008_a_wrong_input_names_its_field() {
        let input = SightInput {
            mpi_x_mm: 0.0,
            mpi_y_mm: 0.0,
            click_mm: 1.0,
            click_distance_mm: 10_000.0,
            nominal_distance_mm: 10_000.0,
        };
        let field = |input: SightInput| sight_clicks(&input).unwrap_err().field;
        assert_eq!(
            field(SightInput {
                click_mm: 0.0,
                ..input
            }),
            "click_mm"
        );
        assert_eq!(
            field(SightInput {
                mpi_x_mm: 5_000.0,
                ..input
            }),
            "mpi_x_mm"
        );
        assert_eq!(
            field(SightInput {
                mpi_y_mm: f64::NAN,
                ..input
            }),
            "mpi_y_mm"
        );
        // 1000 clicks are the most.
        let most = sight_clicks(&SightInput {
            mpi_x_mm: -1_000.0,
            ..input
        });
        assert_eq!(most.unwrap().clicks_x, 1_000);
        let still = sight_clicks(&input).unwrap();
        assert_eq!((still.clicks_x, still.clicks_y), (0, 0));
    }
}
