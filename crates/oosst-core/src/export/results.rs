//! The results CSV of the range hub (FR-HUB-012, docs/16 §7).

use super::{format_tenths, header, optional, Cell, CsvFormat};
use serde::Deserialize;

/// Columns of the results CSV.
pub const RESULT_COLUMNS: [&str; 13] = [
    "event",
    "ranked_by",
    "place",
    "shooter",
    "lane",
    "date",
    "shots",
    "total_int",
    "total_dec",
    "inner_tens",
    "series_int",
    "series_dec",
    "session_id",
];

/// One row of the result list, in the order of the ranking.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct ResultLine {
    /// The discipline and the session mode.
    #[serde(default)]
    pub event: Option<String>,
    /// `integer` or `decimal`: the scores that decide the place.
    pub ranked_by: String,
    /// None for a lane without a scored shot.
    #[serde(default)]
    pub place: Option<u32>,
    #[serde(default)]
    pub shooter: Option<String>,
    #[serde(default)]
    pub lane: Option<u32>,
    /// Session start, RFC 3339 UTC. None for the present session of a lane.
    #[serde(default)]
    pub started_utc: Option<String>,
    #[serde(default)]
    pub shots: u32,
    #[serde(default)]
    pub total_int: u32,
    #[serde(default)]
    pub total_tenths: i32,
    #[serde(default)]
    pub inner_tens: u32,
    #[serde(default)]
    pub series_int: Vec<u32>,
    #[serde(default)]
    pub series_tenths: Vec<i32>,
    #[serde(default)]
    pub session_id: Option<String>,
}

/// The results CSV. A series cell has the series totals with a space
/// between them, because the number of series is not equal in all rows.
#[must_use]
pub fn results_csv(lines: &[ResultLine], format: CsvFormat) -> String {
    use Cell::{Number, Text};
    let join = |totals: Vec<String>| totals.join(" ");
    let mut out = format.start() + &format.line(&header(RESULT_COLUMNS.into_iter()));
    for line in lines {
        out.push_str(
            &format.line(&[
                Text(line.event.clone().unwrap_or_default()),
                Text(line.ranked_by.clone()),
                Number(optional(line.place)),
                Text(line.shooter.clone().unwrap_or_default()),
                Number(optional(line.lane)),
                Text(line.started_utc.clone().unwrap_or_default()),
                Number(line.shots.to_string()),
                Number(line.total_int.to_string()),
                Number(format_tenths(line.total_tenths)),
                Number(line.inner_tens.to_string()),
                Number(join(line.series_int.iter().map(u32::to_string).collect())),
                Number(join(
                    line.series_tenths
                        .iter()
                        .map(|tenths| format_tenths(*tenths))
                        .collect(),
                )),
                Text(line.session_id.clone().unwrap_or_default()),
            ]),
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_hub_012_results_csv_has_one_row_for_each_result() {
        let first = ResultLine {
            event: Some("10 m Air Pistol · Final, club".into()),
            ranked_by: "decimal".into(),
            place: Some(1),
            shooter: Some("Žiga \"Z\" Zupan".into()),
            lane: Some(3),
            started_utc: Some("2026-12-29T09:00:00.000Z".into()),
            shots: 20,
            total_int: 191,
            total_tenths: 2005,
            inner_tens: 7,
            series_int: vec![95, 96],
            series_tenths: vec![998, 1007],
            session_id: Some("s-1".into()),
        };
        let without = ResultLine {
            ranked_by: "decimal".into(),
            lane: Some(4),
            ..ResultLine::default()
        };
        let lines = [first, without];
        let head = "event,ranked_by,place,shooter,lane,date,shots,total_int,total_dec,\
            inner_tens,series_int,series_dec,session_id\r\n";
        let standard = results_csv(&lines, CsvFormat::Standard);
        assert_eq!(
            standard,
            format!(
                "{head}\"10 m Air Pistol · Final, club\",decimal,1,\"Žiga \"\"Z\"\" Zupan\",3,\
                2026-12-29T09:00:00.000Z,20,191,200.5,7,95 96,99.8 100.7,s-1\r\n\
                ,decimal,,,4,,0,0,0.0,0,,,\r\n"
            )
        );
        let comma = results_csv(&lines, CsvFormat::DecimalComma);
        assert!(comma.starts_with("\u{feff}event;ranked_by;"), "{comma}");
        assert!(
            comma.contains(";200,5;7;95 96;99,8 100,7;s-1\r\n"),
            "{comma}"
        );
    }
}
