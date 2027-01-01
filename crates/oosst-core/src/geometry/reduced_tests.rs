//! FR-TOOL-002/003/004 tests: docs/10 §5, §7 worked examples and the spec
//! scenarios of `m8-tools-calculators`.

use super::reduced::*;

const EPS: f64 = 1e-9;

/// 10 m Air Pistol at D = 5.0 m, e = 0.7 m, h_eye = 1.60 m.
fn air_pistol() -> ReducedDistanceInput {
    ReducedDistanceInput {
        nominal_distance_mm: 10_000.0,
        centre_height_mm: 1_400.0,
        practice_distance_mm: 5_000.0,
        eye_offset_mm: 700.0,
        eye_height_mm: 1_600.0,
        card_width_mm: 170.0,
        card_height_mm: 170.0,
        black_diameter_mm: 59.5,
        ten_ring_diameter_mm: 11.5,
    }
}

fn round_to(value: f64, places: i32) -> f64 {
    let factor = libm::pow(10.0, f64::from(places));
    libm::round(value * factor) / factor
}

#[test]
fn fr_tool_003_print_scale_with_eye_offset() {
    let k = print_scale(5_000.0, 10_000.0, 700.0).unwrap();
    assert!((k - 5_700.0 / 10_700.0).abs() < EPS);
    assert_eq!(round_to(k, 4), 0.5327);
}

#[test]
fn fr_tool_003_zero_offset_matches_plain_ratio() {
    assert_eq!(print_scale(5_000.0, 10_000.0, 0.0), Ok(0.5));
    let result = reduced_distance(&ReducedDistanceInput {
        eye_offset_mm: 0.0,
        ..air_pistol()
    })
    .unwrap();
    assert_eq!(result.k, 0.5);
    assert_eq!(round_to(result.black_diameter_mm, 1), 29.8);
}

#[test]
fn fr_tool_003_sizes_and_single_sheet_fit() {
    let result = reduced_distance(&air_pistol()).unwrap();
    assert_eq!(round_to(result.k, 4), 0.5327);
    assert_eq!(round_to(result.card_width_mm, 1), 90.6);
    assert_eq!(round_to(result.card_height_mm, 1), 90.6);
    assert_eq!(round_to(result.black_diameter_mm, 1), 31.7);
    assert_eq!(round_to(result.ten_ring_diameter_mm, 1), 6.1);
    // The full-size card fits A4, so the limit is the nominal distance.
    assert_eq!(result.max_single_sheet_mm.a4, Some(10_000.0));
    assert_eq!(result.max_single_sheet_mm.a3, Some(10_000.0));

    // 25 m Pistol: card 550 mm. A4 usable 198 × 255 (portrait) or
    // 285 × 168 (landscape), so k = 198/550. A3 gives k = 285/550.
    let pistol_25 = ReducedDistanceInput {
        nominal_distance_mm: 25_000.0,
        practice_distance_mm: 5_000.0,
        card_width_mm: 550.0,
        card_height_mm: 550.0,
        black_diameter_mm: 200.0,
        ten_ring_diameter_mm: 50.0,
        ..air_pistol()
    };
    let result = reduced_distance(&pistol_25).unwrap();
    let a4 = result.max_single_sheet_mm.a4.unwrap();
    let a3 = result.max_single_sheet_mm.a3.unwrap();
    assert!(
        (a4 - (198.0 / 550.0 * 25_700.0 - 700.0)).abs() < 1e-6,
        "{a4}"
    );
    assert!(
        (a3 - (285.0 / 550.0 * 25_700.0 - 700.0)).abs() < 1e-6,
        "{a3}"
    );
    assert_eq!(round_to(a4 / 1_000.0, 2), 8.55);
    assert_eq!(round_to(a3 / 1_000.0, 2), 12.62);
}

#[test]
fn fr_tool_003_sheet_fit_uses_the_best_orientation() {
    // A wide card: 380 × 150 mm. The card does not turn, because a turn
    // would change the direction of the rapid-fire aiming lines.
    let usable = Paper::A4.usable_mm();
    assert_eq!(usable, (198.0, 255.0));
    let k = max_single_sheet_scale(380.0, 150.0, Paper::A4).unwrap();
    // Portrait 198 × 255 gives 0.521; landscape 285 × 168 gives
    // min(285/380, 168/150) = 0.75.
    assert!((k - 0.75).abs() < EPS, "{k}");
    // The same card turned (150 × 380) gets only the portrait value.
    let turned = max_single_sheet_scale(150.0, 380.0, Paper::A4).unwrap();
    assert!((turned - 255.0 / 380.0).abs() < EPS, "{turned}");
    // A card that never fits at a positive distance gives no distance.
    assert_eq!(
        max_single_sheet_distance_mm(5_000.0, 5_000.0, Paper::A4, 1_000.0, 700.0),
        Ok(None)
    );
}

#[test]
fn fr_tool_002_mounting_height_and_elevation_angle() {
    let result = reduced_distance(&air_pistol()).unwrap();
    assert_eq!(round_to(result.mounting_height_mm / 1_000.0, 3), 1.493);
    assert_eq!(round_to(result.elevation_deg, 2), -1.07);

    // 50 m Rifle Prone: H = 0.75 m, D = 10 m, h_eye = 0.30 m.
    let prone = ReducedDistanceInput {
        nominal_distance_mm: 50_000.0,
        centre_height_mm: 750.0,
        practice_distance_mm: 10_000.0,
        eye_height_mm: 300.0,
        card_width_mm: 250.0,
        card_height_mm: 250.0,
        black_diameter_mm: 112.4,
        ten_ring_diameter_mm: 10.4,
        ..air_pistol()
    };
    let result = reduced_distance(&prone).unwrap();
    assert_eq!(round_to(result.k, 4), 0.2110);
    assert_eq!(round_to(result.mounting_height_mm / 1_000.0, 3), 0.395);
    assert_eq!(round_to(result.elevation_deg, 2), 0.51);
    // The same angle at both distances.
    let practice_angle = libm::atan2(result.mounting_height_mm - 300.0, 10_000.0 + 700.0);
    assert!((practice_angle.to_degrees() - result.elevation_deg).abs() < 1e-9);
}

#[test]
fn fr_tool_004_focal_and_black_px() {
    let input = LensInput {
        nominal_distance_mm: 10_000.0,
        practice_distance_mm: 5_000.0,
        eye_offset_mm: 700.0,
        pixel_pitch_um: 3.0,
        width_px: 640,
        black_diameter_mm: 59.5,
        given: LensGiven::BlackPx(100.0),
    };
    let result = lens(&input).unwrap();
    assert_eq!(round_to(result.px_per_mm, 2), 1.68);
    assert_eq!(round_to(result.focal_mm, 1), 47.3);
    assert_eq!(round_to(result.fov_x_mm, 0), 381.0);
    assert_eq!(result.black_px, 100.0);
    assert_eq!(result.black_px_range, BlackPxRange::Recommended);

    let result = lens(&LensInput {
        given: LensGiven::FocalMm(50.0),
        ..input
    })
    .unwrap();
    assert_eq!(round_to(result.black_px, 1), 105.7);
    assert_eq!(round_to(result.px_per_mm, 2), 1.78);
    assert_eq!(result.focal_mm, 50.0);

    // docs/10 §5 example with e = 0: f = 50 mm gives 99 px and 384 mm.
    let plain = lens(&LensInput {
        eye_offset_mm: 0.0,
        given: LensGiven::FocalMm(50.0),
        ..input
    })
    .unwrap();
    assert_eq!(round_to(plain.black_px, 0), 99.0);
    assert!((plain.fov_x_mm - 384.0).abs() < 1e-9);
}

#[test]
fn fr_tool_004_black_px_range_classes() {
    let class = |black_px: f64| black_px_range(black_px, 640);
    assert_eq!(class(59.0), BlackPxRange::Outside);
    assert_eq!(class(60.0), BlackPxRange::Acceptable);
    assert_eq!(class(79.0), BlackPxRange::Acceptable);
    assert_eq!(class(80.0), BlackPxRange::Recommended);
    // More pixels are better, up to the image width.
    assert_eq!(class(339.0), BlackPxRange::Recommended);
    assert_eq!(class(640.0), BlackPxRange::Recommended);
    assert_eq!(class(641.0), BlackPxRange::Outside);
}

#[test]
fn fr_tool_003_input_errors_name_the_field() {
    let field = |input: ReducedDistanceInput| reduced_distance(&input).unwrap_err().field;
    assert_eq!(
        field(ReducedDistanceInput {
            practice_distance_mm: 10_001.0,
            ..air_pistol()
        }),
        "practice_distance_mm"
    );
    assert_eq!(
        field(ReducedDistanceInput {
            practice_distance_mm: 0.0,
            ..air_pistol()
        }),
        "practice_distance_mm"
    );
    assert_eq!(
        field(ReducedDistanceInput {
            eye_offset_mm: -1.0,
            ..air_pistol()
        }),
        "eye_offset_mm"
    );
    assert_eq!(
        field(ReducedDistanceInput {
            eye_height_mm: f64::NAN,
            ..air_pistol()
        }),
        "eye_height_mm"
    );
    assert_eq!(
        field(ReducedDistanceInput {
            card_width_mm: f64::INFINITY,
            ..air_pistol()
        }),
        "card_width_mm"
    );
    assert_eq!(
        print_scale(5_000.0, f64::NAN, 0.0).unwrap_err().field,
        "nominal_distance_mm"
    );
    let lens_error = lens(&LensInput {
        nominal_distance_mm: 10_000.0,
        practice_distance_mm: 5_000.0,
        eye_offset_mm: 700.0,
        pixel_pitch_um: 0.0,
        width_px: 640,
        black_diameter_mm: 59.5,
        given: LensGiven::BlackPx(100.0),
    })
    .unwrap_err();
    assert_eq!(lens_error.field, "pixel_pitch_um");
}

fn layout_input(card_mm: f64, k: f64, paper: PrintPaper, copies: Copies) -> PrintLayoutInput {
    PrintLayoutInput {
        card_width_mm: card_mm,
        card_height_mm: card_mm,
        k,
        ruler_measured_mm: 100.0,
        paper,
        copies,
    }
}

#[test]
fn fr_tool_001_layout_single_sheet() {
    // 10 m Air Pistol at k = 0.5: a 85 mm card, centred in the A4 area.
    let layout = print_layout(&layout_input(170.0, 0.5, PrintPaper::A4, Copies::One)).unwrap();
    assert!(!layout.landscape);
    assert_eq!(
        (layout.page_width_mm, layout.page_height_mm),
        (210.0, 297.0)
    );
    assert_eq!(layout.area, Rect::new(6.0, 6.0, 198.0, 255.0));
    assert_eq!(layout.band, Rect::new(6.0, 261.0, 198.0, 30.0));
    assert_eq!((layout.card_width_mm, layout.card_height_mm), (85.0, 85.0));
    assert_eq!((layout.columns, layout.rows), (1, 1));
    assert_eq!(layout.sheets.len(), 1);
    let sheet = &layout.sheets[0];
    assert!(sheet.rulers);
    assert_eq!(sheet.cards, vec![Point::new(6.0 + 56.5, 6.0 + 85.0)]);
    assert_eq!(sheet.clip, Rect::new(62.5, 91.0, 85.0, 85.0));
    assert!(layout.alignment_marks.is_empty());
    assert_eq!(layout.true_ruler_mm, 100.0);
    assert_eq!(layout.nominal_ruler_mm, 50.0);
}

#[test]
fn fr_tool_001_a_narrow_paper_has_room_for_the_ruler() {
    // Photo paper of 100 × 150 mm: portrait has 88 mm for the 100 mm ruler.
    let paper = PrintPaper::Custom {
        width_mm: 100.0,
        height_mm: 150.0,
    };
    for copies in [Copies::One, Copies::Fill] {
        let layout = print_layout(&layout_input(170.0, 0.3, paper, copies)).unwrap();
        assert!(layout.landscape, "{copies:?}");
        assert!(layout.true_ruler_mm < layout.band.width_mm);
    }
    // Fewer sheets and more copies have priority over the ruler.
    let layout = print_layout(&layout_input(170.0, 0.5, paper, Copies::One)).unwrap();
    assert!(!layout.landscape);
    assert_eq!(layout.sheets.len(), 1);
}

#[test]
fn fr_tool_001_layout_tiles_with_overlap() {
    // 25 m card at k = 1 on A4. Portrait needs 3 × 3 sheets; landscape
    // (area 285 × 168, step 275 × 158) needs 2 columns × 4 rows.
    let layout = print_layout(&layout_input(550.0, 1.0, PrintPaper::A4, Copies::One)).unwrap();
    assert!(layout.landscape);
    assert_eq!(
        (layout.page_width_mm, layout.page_height_mm),
        (297.0, 210.0)
    );
    assert_eq!((layout.columns, layout.rows), (2, 4));
    assert_eq!(layout.sheets.len(), 8);
    assert_eq!(layout.overlap_mm, PRINT_OVERLAP_MM);
    // Row-major order, rulers on the first sheet only.
    let labels: Vec<(u32, u32)> = layout.sheets.iter().map(|s| (s.row, s.column)).collect();
    assert_eq!(labels[..3], [(1, 1), (1, 2), (2, 1)]);
    assert!(layout.sheets[0].rulers && layout.sheets[1..].iter().all(|s| !s.rulers));
    // Sheet (2, 2) shows the card from x = 275, y = 158 mm.
    let sheet = &layout.sheets[3];
    assert_eq!((sheet.row, sheet.column), (2, 2));
    assert_eq!(sheet.cards, vec![Point::new(6.0 - 275.0, 6.0 - 158.0)]);
    assert_eq!(sheet.clip, Rect::new(6.0, 6.0, 275.0, 168.0));
    // Each pair of neighbour tiles shares 10 mm of the card.
    let last = &layout.sheets[7];
    assert_eq!(last.clip, Rect::new(6.0, 6.0, 275.0, 550.0 - 3.0 * 158.0));
    // Marks: in the centre of each overlap, once per neighbour tile.
    let marks = &layout.alignment_marks;
    assert!(marks.contains(&Point::new(280.0, 84.0)), "{marks:?}");
    assert!(marks.contains(&Point::new(142.5, 163.0)), "{marks:?}");
    assert_eq!(marks.len(), 4 + 2 * 3);
}

#[test]
fn fr_tool_001_layout_fill_copies() {
    // 10 m Air Pistol at k = 0.3458: a 58.8 mm card, 3 × 4 on A4 portrait.
    let layout = print_layout(&layout_input(170.0, 0.3458, PrintPaper::A4, Copies::Fill)).unwrap();
    assert!(!layout.landscape);
    assert_eq!((layout.columns, layout.rows), (3, 4));
    assert_eq!(layout.sheets.len(), 1);
    let cards = &layout.sheets[0].cards;
    assert_eq!(cards.len(), 12);
    let size = 170.0 * 0.3458;
    let step = size + PRINT_COPY_GAP_MM;
    assert!((cards[1].x_mm - cards[0].x_mm - step).abs() < EPS);
    assert!((cards[3].y_mm - cards[0].y_mm - step).abs() < EPS);
    // The grid is centred in the area.
    let width = 3.0 * size + 2.0 * PRINT_COPY_GAP_MM;
    assert!((cards[0].x_mm - (6.0 + (198.0 - width) / 2.0)).abs() < EPS);
}

#[test]
fn fr_tool_001_layout_printer_correction() {
    // The true ruler measured 99.2 mm: every item grows by 100 / 99.2.
    let input = PrintLayoutInput {
        ruler_measured_mm: 99.2,
        ..layout_input(170.0, 0.5, PrintPaper::A4, Copies::One)
    };
    let layout = print_layout(&input).unwrap();
    let factor = 100.0 / 99.2;
    assert!((layout.factor - factor).abs() < EPS);
    assert!((layout.card_width_mm - 85.0 * factor).abs() < EPS);
    assert!((layout.true_ruler_mm - 100.0 * factor).abs() < EPS);
    assert!((layout.nominal_ruler_mm - 50.0 * factor).abs() < EPS);
    assert_eq!(
        print_layout(&PrintLayoutInput {
            ruler_measured_mm: 0.0,
            ..input
        })
        .unwrap_err()
        .field,
        "ruler_measured_mm"
    );
}

#[test]
fn fr_tool_001_layout_custom_paper_limits() {
    let custom = |width_mm, height_mm| PrintPaper::Custom {
        width_mm,
        height_mm,
    };
    let layout =
        print_layout(&layout_input(170.0, 0.1, custom(100.0, 100.0), Copies::One)).unwrap();
    assert_eq!(layout.area, Rect::new(6.0, 6.0, 88.0, 58.0));
    assert!(print_layout(&layout_input(
        170.0,
        1.0,
        custom(1_000.0, 1_500.0),
        Copies::One
    ))
    .is_ok());
    // No area for the card.
    let error =
        print_layout(&layout_input(170.0, 0.1, custom(40.0, 40.0), Copies::One)).unwrap_err();
    assert_eq!(error.field, "paper");
    // Too many sheets.
    let error =
        print_layout(&layout_input(550.0, 1.0, custom(100.0, 100.0), Copies::One)).unwrap_err();
    assert_eq!(error.field, "paper");
    // k must be in (0, 1].
    assert_eq!(
        print_layout(&layout_input(170.0, 1.2, PrintPaper::A4, Copies::One))
            .unwrap_err()
            .field,
        "k"
    );
}

#[test]
fn fr_tool_001_single_sheet_distance_gives_one_sheet() {
    // 25 m Pistol: the longest A4 distance of the calculator prints on one
    // A4 sheet, and a little more needs tiles.
    let d = max_single_sheet_distance_mm(550.0, 550.0, Paper::A4, 25_000.0, 700.0)
        .unwrap()
        .unwrap();
    let k = print_scale(d, 25_000.0, 700.0).unwrap();
    let layout = print_layout(&layout_input(550.0, k, PrintPaper::A4, Copies::One)).unwrap();
    assert_eq!(layout.sheets.len(), 1);
    let more = print_scale(d + 10.0, 25_000.0, 700.0).unwrap();
    let layout = print_layout(&layout_input(550.0, more, PrintPaper::A4, Copies::One)).unwrap();
    assert!(layout.sheets.len() > 1);
}
