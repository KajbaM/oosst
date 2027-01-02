//! Tests of the export files (FR-DATA-004, docs/16 §7).

use super::*;

fn standard_field(text: &str) -> String {
    CsvFormat::Standard.field(&Cell::Text(text.to_owned()))
}

fn shot(number: u32, tenths: i32) -> ExportShot {
    ExportShot {
        counted_tenths: None,
        number,
        display_number: Some(number),
        run: Some(0),
        series_index: Some(1),
        kind: Some("match".into()),
        status: Some("valid".into()),
        t_us: i64::from(number) * 5_000_000 + 250,
        x_mm: 3.0,
        y_mm: -4.0,
        score_int: tenths / 10,
        score_tenths: tenths,
        inner_ten: false,
        out_of_window: false,
        metrics: BTreeMap::from([("aiming_time_s".to_owned(), Some(1.5))]),
    }
}

fn input() -> ShotsExport {
    let mut deleted = shot(3, 90);
    deleted.status = Some("deleted".into());
    deleted.display_number = None;
    ShotsExport {
        session: ExportSession {
            id: "s-1".into(),
            title: "Evening".into(),
            started_utc: "2026-11-20T18:00:00Z".into(),
            shooter: Some("Ana \"A\", Novak".into()),
            discipline: Some("10m_air_pistol".into()),
            ..ExportSession::default()
        },
        shots: vec![
            shot(1, 106),
            shot(2, 100),
            deleted,
            shot(4, 95),
            shot(5, 101),
        ],
    }
}

#[test]
fn fr_data_004_score_is_formatted_from_tenths() {
    assert_eq!(format_tenths(106), "10.6");
    assert_eq!(format_tenths(100), "10.0");
    assert_eq!(format_tenths(5), "0.5");
    assert_eq!(format_tenths(0), "0.0");
    assert_eq!(format_tenths(-12), "-1.2");
}

#[test]
fn fr_data_004_shots_csv_has_the_docs_16_columns_and_one_row_per_shot() {
    let csv = shots_csv(&input(), CsvFormat::Standard);
    let lines: Vec<&str> = csv.split("\r\n").collect();
    // Header, 5 shots and the empty part after the last CRLF.
    assert_eq!(lines.len(), 7);
    assert_eq!(lines[6], "");
    let header: Vec<&str> = lines[0].split(',').collect();
    assert_eq!(&header[..18], &SHOT_COLUMNS);
    assert_eq!(header.len(), 18 + metric_keys().len());
    assert!(header.contains(&"aiming_time_s"));
    assert!(!csv.replace("\r\n", "").contains('\n'));
}

#[test]
fn fr_data_004_shots_csv_fields() {
    let csv = shots_csv(&input(), CsvFormat::Standard);
    let row = csv.split("\r\n").nth(1).unwrap();
    assert!(row.starts_with(
        "s-1,2026-11-20T18:00:00Z,\"Ana \"\"A\"\", Novak\",10m_air_pistol,1,1,1,match,valid,5.000250,3.000,-4.000,5.000,143.1,10,10.6,false,false,"
    ));
    let header: Vec<&str> = csv.split("\r\n").next().unwrap().split(',').collect();
    let column = header
        .iter()
        .position(|key| *key == "aiming_time_s")
        .unwrap();
    // The shooter field holds one comma inside its quotes.
    let fields: Vec<&str> = row.split(',').collect();
    assert_eq!(fields[column + 1], "1.5");
    // The deleted shot keeps its row with an empty number.
    let deleted = csv.split("\r\n").nth(3).unwrap();
    assert!(deleted.contains(",1,1,,match,deleted,"));
}

#[test]
fn fr_data_004_fields_without_special_characters_are_not_quoted() {
    assert_eq!(standard_field("plain"), "plain");
    assert_eq!(standard_field("a,b"), "\"a,b\"");
    assert_eq!(standard_field("line\nbreak"), "\"line\nbreak\"");
    assert_eq!(fixed(-0.0001, 3), "0.000");
    assert_eq!(fixed(f64::NAN, 3), "");
    assert_eq!(seconds(-1_500_000), "-1.500000");
}

#[test]
fn fr_data_004_trace_csv_marks_the_first_sample_after_a_gap() {
    let point = |t_us: i64, break_before: bool| ExportTracePoint {
        t_us,
        x_mm: 1.0,
        y_mm: 2.0,
        break_before,
    };
    let traces = vec![ExportTrace {
        shot: 7,
        kind: Some("sighter".into()),
        t_us: 10_000_000,
        points: vec![
            point(9_000_000, true),
            point(9_010_000, false),
            point(9_500_000, true),
        ],
    }];
    let csv = trace_csv(&traces, CsvFormat::Standard);
    assert_eq!(
        csv,
        "shot,t_s,rel_s,x_mm,y_mm,flags,kind\r\n\
         7,9.000000,-1.000000,1.000,2.000,,sighter\r\n\
         7,9.010000,-0.990000,1.000,2.000,,sighter\r\n\
         7,9.500000,-0.500000,1.000,2.000,break,sighter\r\n"
    );
}

#[test]
fn fr_data_004_summary_is_versioned_and_has_no_raw_streams() {
    let value = summary(&input());
    assert_eq!(value["schema"], SUMMARY_SCHEMA);
    assert_eq!(value["core_version"], crate::VERSION);
    assert_eq!(value["session"]["id"], "s-1");
    assert_eq!(value["shots"].as_array().unwrap().len(), 5);
    assert_eq!(value["shots"][0]["score_tenths"], 106);
    assert_eq!(value["shots"][0]["metrics"]["aiming_time_s"], 1.5);
    // One series of the 4 valid match shots: 106 + 100 + 95 + 101.
    assert_eq!(
        value["series"],
        json!([{ "phase": 1, "kind": "match", "series": 1, "shots": 4, "total_tenths": 402 }])
    );
    let text = value.to_string();
    assert!(!text.contains("points"));
    assert!(!text.contains("audio"));
}

#[test]
fn fr_data_004_centred_shot_has_no_direction() {
    let mut centred = shot(1, 109);
    centred.x_mm = 0.0;
    centred.y_mm = 0.0;
    let csv = shots_csv(
        &ShotsExport {
            session: ExportSession::default(),
            shots: vec![centred],
        },
        CsvFormat::Standard,
    );
    assert!(csv
        .split("\r\n")
        .nth(1)
        .unwrap()
        .contains(",0.000,0.000,0.000,,10,10.9,"));
}

/// FR-SES-005, FR-SCO-005: the series of the summary have the shots that
/// count, with their counted values.
#[test]
fn fr_data_004_summary_series_use_the_counted_values() {
    let mut data = input();
    data.shots.truncate(2);
    let series = |data: &ShotsExport| summary(data)["series"][0].clone();
    assert_eq!(series(&data)["total_tenths"], 206);
    data.shots[1].counted_tenths = Some(0);
    let mut excluded = shot(4, 100);
    excluded.status = Some("excluded".into());
    data.shots.push(excluded);
    assert_eq!(series(&data)["shots"], 2);
    assert_eq!(series(&data)["total_tenths"], 106);
}

/// FR-CAL-010: calibration shots are in the shot list, not in a series.
#[test]
fn fr_cal_010_summary_has_no_series_of_calibration_shots() {
    let mut calibration = shot(1, 106);
    calibration.kind = Some("calibration".into());
    let value = summary(&ShotsExport {
        session: ExportSession::default(),
        shots: vec![calibration, shot(2, 100)],
    });
    assert_eq!(value["shots"].as_array().unwrap().len(), 2);
    assert_eq!(value["shots"][0]["kind"], "calibration");
    assert_eq!(
        value["series"],
        json!([{ "phase": 1, "kind": "match", "series": 1, "shots": 1, "total_tenths": 100 }])
    );
}

/// A spreadsheet of a region with a decimal comma reads "1.250" as 1250
/// and can put a line with commas in one column.
#[test]
fn fr_data_004_csv_for_a_spreadsheet_with_a_decimal_comma() {
    let mut input = input();
    input.session.shooter = Some("Črt; Novak, ml.".into());
    let csv = shots_csv(&input, CsvFormat::DecimalComma);
    let csv = csv.strip_prefix('\u{feff}').expect("UTF-8 mark");
    let lines: Vec<&str> = csv.split("\r\n").collect();
    assert!(lines[0].starts_with("session_id;date;shooter;"));
    assert!(lines[1].starts_with(
        "s-1;2026-11-20T18:00:00Z;\"Črt; Novak, ml.\";10m_air_pistol;1;1;1;match;valid;\
         5,000250;3,000;-4,000;5,000;"
    ));
    assert!(lines[1].contains(";10;10,6;false;false;"));
    assert!(lines[1].contains(";1,5;"));
    // Only the separator, the decimal sign and the mark are different.
    let columns = lines[0].split(';').count();
    assert_eq!(
        lines[2]
            .replace("\"Črt; Novak, ml.\"", "")
            .split(';')
            .count(),
        columns
    );

    let trace = ExportTrace {
        shot: 1,
        kind: Some("match".into()),
        t_us: 2_000_000,
        points: vec![ExportTracePoint {
            t_us: 1_500_000,
            x_mm: 1.25,
            y_mm: -0.5,
            break_before: false,
        }],
    };
    assert_eq!(
        trace_csv(&[trace], CsvFormat::DecimalComma),
        "\u{feff}shot;t_s;rel_s;x_mm;y_mm;flags;kind\r\n1;1,500000;-0,500000;1,250;-0,500;;match\r\n"
    );
}

/// A shot on an axis has a direction. A shot without a position and a metric
/// that is not finite give empty fields (CSV has no number for them).
#[test]
fn fr_data_004_edge_values_of_the_shot_fields() {
    let direction = |x_mm: f64, y_mm: f64| {
        let mut shot = shot(1, 100);
        (shot.x_mm, shot.y_mm) = (x_mm, y_mm);
        derived(&shot).direction
    };
    assert_eq!(direction(0.0, 5.0), Some(0.0));
    assert_eq!(direction(5.0, 0.0), Some(90.0));
    assert_eq!(direction(f64::NAN, 5.0), None);
    assert_eq!(direction(5.0, f64::INFINITY), None);

    assert_eq!(metric(Some(-0.25)), "-0.25");
    for value in [None, Some(f64::NAN), Some(f64::INFINITY)] {
        assert_eq!(metric(value), "");
    }
    assert_eq!(seconds(0), "0.000000");
    assert_eq!(seconds(-1_250_000), "-1.250000");
}
