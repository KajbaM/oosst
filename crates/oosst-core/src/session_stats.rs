//! Whole-session statistics (docs/11 §4 group and session statistics,
//! §5 sequence/trend). Implements FR-MET-005 (series and session aggregates,
//! ring counts, `avg_<metric>`/`sd_<metric>`) and FR-MET-007 (moving average,
//! first vs second half).
//!
//! Pure and deterministic: the output depends only on the inputs, in shot
//! order. Scores stay integer tenths (A16); only means and SDs are real.

use crate::analysis::{
    group_analysis, trace_group_analysis, AnalysisShot, GroupAnalysis, ShotHold, TraceGroupAnalysis,
};
use crate::metrics::{
    angles, default_control_ms, definitions, is_follow_through, timing_analysis, TimingAnalysis,
    RECOIL,
};
use crate::session::ShotKind;
use crate::settings::ScoreMode;
use serde::{Deserialize, Serialize};
use std::borrow::Borrow;
use std::collections::BTreeMap;

/// Shots per display series unless the caller chooses otherwise (ISSF series).
pub const DEFAULT_SERIES_SIZE: usize = 10;
/// Moving-average window of the sequence/trend analysis (docs/11 §5).
pub const DEFAULT_TREND_WINDOW: usize = 5;

/// One scored shot of the scope. Extra fields of the station's shot JSON
/// are ignored, so `Shot[]` can be passed unchanged.
#[derive(Clone, Debug, Deserialize)]
pub struct SessionShot {
    pub number: u32,
    pub x_mm: f64,
    pub y_mm: f64,
    pub score_int: u8,
    pub score_tenths: u16,
    pub inner_ten: bool,
    /// The values of the shot in the totals (docs/07 §4.5). `None` is the
    /// score.
    #[serde(default)]
    pub counted_int: Option<u32>,
    #[serde(default)]
    pub counted_tenths: Option<u32>,
    /// Shot time; timing statistics need it on every shot.
    #[serde(default)]
    pub t_us: Option<i64>,
    /// Series of the session actor (docs/12 §4, FR-SES-007). When every
    /// shot has it, series follow it; else they are `series_size` chunks.
    #[serde(default)]
    pub series_index: Option<u32>,
    /// Shot kind and engine run: series of different kinds or runs stay
    /// apart, for example sighter series 1 and match series 1.
    #[serde(default)]
    pub kind: Option<ShotKind>,
    #[serde(default)]
    pub run: Option<usize>,
    /// The shots of a full series in the phase of the shot (preset
    /// `series_size`). `None` is the `series_size` of the options.
    #[serde(default)]
    pub series_size: Option<u32>,
}

impl SessionShot {
    /// The shot with whole points only: 9.8 becomes 9.0 (FR-SCO-010). Each
    /// average, best value and series order of these shots is then the
    /// result of integer scoring, and not a rounded decimal result.
    #[must_use]
    pub fn whole_points(mut self) -> Self {
        self.score_tenths = u16::from(self.score_int) * 10;
        self.counted_tenths = self.counted_int.map(|points| points * 10);
        self
    }
}

/// One row of `GET /api/v1/history/sessions/{id}/metrics`.
#[derive(Clone, Debug, Deserialize)]
pub struct MetricRow {
    pub number: u32,
    pub metrics: BTreeMap<String, serde_json::Value>,
}

#[derive(Clone, Copy, Debug)]
pub struct SessionStatsOptions {
    pub series_size: usize,
    pub trend_window: usize,
    /// `Integer` counts whole points only: the `*_tenths` values are then
    /// ten times the integer values (FR-SCO-010).
    pub score_mode: ScoreMode,
}

impl Default for SessionStatsOptions {
    fn default() -> Self {
        Self {
            series_size: DEFAULT_SERIES_SIZE,
            trend_window: DEFAULT_TREND_WINDOW,
            score_mode: ScoreMode::default(),
        }
    }
}

#[derive(Debug, PartialEq, Serialize)]
pub struct ScoreSummary {
    /// The means of the counted values: the total divided by the shots.
    /// The other values use the real scores.
    pub mean_tenths: f64,
    pub mean_int: f64,
    pub median_tenths: f64,
    /// Sample SD; `None` below two shots.
    pub sd_tenths: Option<f64>,
    pub best_tenths: u16,
    /// Earliest shot with the best score.
    pub best_shot: u32,
    pub worst_tenths: u16,
    pub worst_shot: u32,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct RingCount {
    pub score: u8,
    pub count: usize,
}

/// Half-point decimal bucket `[from_tenths, to_tenths]`; the top bucket is
/// open (`to_tenths = None`, "10.5+").
#[derive(Debug, PartialEq, Serialize)]
pub struct DecimalBucket {
    pub from_tenths: u16,
    pub to_tenths: Option<u16>,
    pub count: usize,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct SeriesStats {
    /// 1-based series number in the order of the first shot of each series.
    pub number: usize,
    /// The session actor's series and kind (FR-SES-007); absent for
    /// `series_size` chunks.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub series_index: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<ShotKind>,
    /// The engine run of the series: `series_index` starts again in each run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run: Option<usize>,
    pub first_shot: u32,
    pub last_shot: u32,
    pub shots: usize,
    /// The series is full: it holds at least the `series_size` shots of its
    /// phase (else of the options). Shots outside the window can come on top.
    pub complete: bool,
    pub total_int: u64,
    pub total_tenths: u64,
    pub average_tenths: f64,
    pub best_tenths: u16,
    pub worst_tenths: u16,
    pub inner_tens: usize,
    pub mpi_x_mm: Option<f64>,
    pub mpi_y_mm: Option<f64>,
    pub mean_radius_mm: Option<f64>,
    pub extreme_spread_mm: Option<f64>,
    /// Shots per ring (FR-MET-005).
    pub ring_counts: Vec<RingCount>,
    /// Mean and SD of every metric of the series (FR-MET-005).
    pub metrics: Vec<MetricAggregate>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct TrendPoint {
    pub number: u32,
    /// `SeriesStats::number` of the series that holds the shot.
    pub series: usize,
    pub score_tenths: u16,
    /// Trailing mean of the last `trend_window` shots (fewer at the start).
    pub moving_avg_tenths: f64,
    pub cumulative_avg_tenths: f64,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Trend {
    pub window: usize,
    pub points: Vec<TrendPoint>,
    /// Mean of the first ⌊n/2⌋ shots; with odd n the middle shot is in
    /// neither half.
    pub first_half_avg_tenths: Option<f64>,
    /// Mean of the last ⌊n/2⌋ shots.
    pub second_half_avg_tenths: Option<f64>,
}

/// The values of one phase: the shots of one engine run (FR-MET-005,
/// FR-MET-007, docs/12).
#[derive(Debug, PartialEq, Serialize)]
pub struct PhaseStats {
    pub run: usize,
    pub shots: usize,
    pub total_int: u64,
    pub total_tenths: u64,
    pub average_tenths: f64,
    pub inner_tens: usize,
    pub ring_counts: Vec<RingCount>,
    pub metrics: Vec<MetricAggregate>,
}

/// One point of a metric trend (FR-MET-007).
#[derive(Debug, PartialEq, Serialize)]
pub struct MetricTrendPoint {
    pub number: u32,
    pub value: f64,
    pub moving_avg: f64,
    pub cumulative_avg: f64,
}

/// A metric versus the shot number (FR-MET-007, docs/11 §5).
#[derive(Debug, PartialEq, Serialize)]
pub struct MetricTrend {
    pub window: usize,
    pub points: Vec<MetricTrendPoint>,
    pub first_half_mean: Option<f64>,
    pub second_half_mean: Option<f64>,
}

/// The trend of a metric: a trailing moving average over `window` values
/// (fewer at the start), the cumulative average, and the means of the
/// first and the last ⌊n/2⌋ values. Shots without a finite value are left
/// out. `key` is the metric: the averages of a direction are mean
/// directions (docs/11 §4).
pub fn metric_trend(points: &[(u32, Option<f64>)], window: usize, key: &str) -> MetricTrend {
    let window = window.max(1);
    let period = angles::period_deg(key);
    let mean = |values: &[f64]| angles::mean(values, period);
    let values: Vec<(u32, f64)> = points
        .iter()
        .filter_map(|(number, value)| value.filter(|v| v.is_finite()).map(|v| (*number, v)))
        .collect();
    let only: Vec<f64> = values.iter().map(|(_, v)| *v).collect();
    let mut running = 0.0;
    let mut running_direction = angles::AngleSum::default();
    let trend_points = values
        .iter()
        .enumerate()
        .map(|(index, (number, value))| {
            running += value;
            let average = match period {
                None => Some(running / (index + 1) as f64),
                Some(period) => {
                    running_direction.add(*value, 1.0, period);
                    running_direction.mean(period)
                }
            };
            let start = (index + 1).saturating_sub(window);
            MetricTrendPoint {
                number: *number,
                value: *value,
                moving_avg: mean(&only[start..=index]).unwrap_or(*value),
                cumulative_avg: average.unwrap_or(*value),
            }
        })
        .collect();
    let half = only.len() / 2;
    MetricTrend {
        window,
        points: trend_points,
        first_half_mean: (half > 0).then(|| mean(&only[..half])).flatten(),
        second_half_mean: (half > 0)
            .then(|| mean(&only[only.len() - half..]))
            .flatten(),
    }
}

/// The metric rows by shot number. The first row wins if a number repeats.
type RowsByShot<'a> = BTreeMap<u32, &'a MetricRow>;

/// The statistics read the rows for each series and each phase, so the map
/// is made one time for a session (NFR-PERF-014).
fn rows_by_shot(rows: &[MetricRow]) -> RowsByShot<'_> {
    let mut by_number = BTreeMap::new();
    for row in rows {
        by_number.entry(row.number).or_insert(row);
    }
    by_number
}

fn phase_stats(shots: &[SessionShot], rows: &RowsByShot<'_>) -> Vec<PhaseStats> {
    let mut runs: Vec<usize> = shots.iter().map(|shot| shot.run.unwrap_or(0)).collect();
    runs.sort_unstable();
    runs.dedup();
    runs.into_iter()
        .map(|run| {
            let phase: Vec<&SessionShot> = shots
                .iter()
                .filter(|shot| shot.run.unwrap_or(0) == run)
                .collect();
            let analysis: Vec<_> = phase.iter().map(|shot| analysis_shot(shot)).collect();
            let group = group_analysis(&analysis);
            PhaseStats {
                run,
                shots: phase.len(),
                total_int: group.total_int,
                total_tenths: group.total_tenths,
                average_tenths: group.total_tenths as f64 / phase.len().max(1) as f64,
                inner_tens: group.inner_tens,
                ring_counts: ring_counts(&phase),
                metrics: metric_aggregates(&phase, rows),
            }
        })
        .collect()
}

/// `avg_<metric>` / `sd_<metric>` with the range (docs/11 §4). For a
/// direction, `min` and `max` are the ends of the sector of the values.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MetricAggregate {
    pub key: String,
    /// Shots with a finite numeric value for this metric.
    pub n: usize,
    pub mean: f64,
    /// Sample SD; `None` below two values.
    pub sd: Option<f64>,
    pub min: f64,
    pub max: f64,
}

#[derive(Serialize)]
pub struct SessionStatistics {
    pub shots: usize,
    pub series_size: usize,
    pub total_int: u64,
    pub total_tenths: u64,
    pub inner_tens: usize,
    pub score: Option<ScoreSummary>,
    /// Count per integer score, highest first, down to 0 (miss).
    pub ring_counts: Vec<RingCount>,
    /// Half-point buckets "10.5+", 10.0–10.4, 9.5–9.9, 9.0–9.4, then one
    /// bucket for everything below 9.0 (0.0–8.9).
    pub decimal_buckets: Vec<DecimalBucket>,
    pub series: Vec<SeriesStats>,
    /// One entry per engine run (FR-MET-005, FR-MET-007).
    pub phases: Vec<PhaseStats>,
    /// 1-based series with the highest/lowest decimal total; ties go to the
    /// earliest series.
    pub best_series: Option<usize>,
    pub worst_series: Option<usize>,
    pub trend: Trend,
    /// Registered metrics in registry order, then other keys alphabetically.
    pub metrics: Vec<MetricAggregate>,
    pub group: GroupAnalysis,
    /// `ef_trace`, `aim_stability` and `aim_accuracy` from the metric rows
    /// of the shots in scope (docs/11 §4).
    pub trace_group: TraceGroupAnalysis,
    /// Present when every shot carries `t_us`.
    pub timing: Option<TimingAnalysis>,
}

fn analysis_shot(shot: &SessionShot) -> AnalysisShot {
    AnalysisShot {
        x_mm: shot.x_mm,
        y_mm: shot.y_mm,
        score_int: shot.score_int,
        score_tenths: shot.score_tenths,
        inner_ten: shot.inner_ten,
        counted_int: shot.counted_int,
        counted_tenths: shot.counted_tenths,
    }
}

fn mean(values: &[f64]) -> Option<f64> {
    (!values.is_empty()).then(|| values.iter().sum::<f64>() / values.len() as f64)
}

fn sample_sd(values: &[f64]) -> Option<f64> {
    let average = mean(values)?;
    (values.len() > 1).then(|| {
        libm::sqrt(
            values
                .iter()
                .map(|value| (value - average) * (value - average))
                .sum::<f64>()
                / (values.len() - 1) as f64,
        )
    })
}

fn tenths_mean(shots: &[SessionShot]) -> Option<f64> {
    let values: Vec<f64> = shots
        .iter()
        .map(|shot| f64::from(shot.score_tenths))
        .collect();
    mean(&values)
}

fn score_summary(shots: &[SessionShot]) -> Option<ScoreSummary> {
    let tenths: Vec<f64> = shots
        .iter()
        .map(|shot| f64::from(shot.score_tenths))
        .collect();
    if shots.is_empty() {
        return None;
    }
    let group: Vec<_> = shots.iter().map(analysis_shot).collect();
    let group = group_analysis(&group);
    let mut sorted: Vec<u16> = shots.iter().map(|shot| shot.score_tenths).collect();
    sorted.sort_unstable();
    let middle = sorted.len() / 2;
    let median_tenths = if sorted.len().is_multiple_of(2) {
        (f64::from(sorted[middle - 1]) + f64::from(sorted[middle])) * 0.5
    } else {
        f64::from(sorted[middle])
    };
    // `max_by_key` returns the last maximum, so it runs in reverse;
    // `min_by_key` returns the first minimum. Ties go to the earliest shot.
    let best = shots.iter().rev().max_by_key(|shot| shot.score_tenths)?;
    let worst = shots.iter().min_by_key(|shot| shot.score_tenths)?;
    Some(ScoreSummary {
        mean_tenths: group.average_tenths?,
        mean_int: group.average_int?,
        median_tenths,
        sd_tenths: sample_sd(&tenths),
        best_tenths: best.score_tenths,
        best_shot: best.number,
        worst_tenths: worst.score_tenths,
        worst_shot: worst.number,
    })
}

fn ring_counts(shots: &[impl Borrow<SessionShot>]) -> Vec<RingCount> {
    let scores = || shots.iter().map(|shot| shot.borrow().score_int);
    let top = scores().max().unwrap_or(10).max(10);
    (0..=top)
        .rev()
        .map(|score| RingCount {
            score,
            count: scores().filter(|&other| other == score).count(),
        })
        .collect()
}

fn decimal_buckets(shots: &[SessionShot]) -> Vec<DecimalBucket> {
    const TOP: u16 = 105;
    const STEP: u16 = 5;
    const FLOOR: u16 = 90;
    let count = |range: std::ops::RangeInclusive<u16>| {
        shots
            .iter()
            .filter(|shot| range.contains(&shot.score_tenths))
            .count()
    };
    let mut buckets = vec![DecimalBucket {
        from_tenths: TOP,
        to_tenths: None,
        count: count(TOP..=u16::MAX),
    }];
    let mut from = TOP;
    while from > FLOOR {
        from -= STEP;
        buckets.push(DecimalBucket {
            from_tenths: from,
            to_tenths: Some(from + STEP - 1),
            count: count(from..=from + STEP - 1),
        });
    }
    // Everything below 9.0 in one bucket; `ring_counts` has the detail.
    buckets.push(DecimalBucket {
        from_tenths: 0,
        to_tenths: Some(FLOOR - 1),
        count: count(0..=FLOOR - 1),
    });
    buckets
}

/// Series key of the session actor: run, kind and `series_index`.
pub type SeriesKey = (Option<usize>, Option<ShotKind>, u32);

/// The 0-based series of each shot (FR-SES-007). Shots group by the
/// session actor's series when every shot carries `series_index`, in the
/// order of the first shot of each series. Else they form `series_size`
/// chunks in shot order (sessions recorded before `series_index`).
fn series_of_shots(shots: &[SessionShot], series_size: usize) -> Vec<usize> {
    if shots.iter().any(|shot| shot.series_index.is_none()) {
        return (0..shots.len()).map(|index| index / series_size).collect();
    }
    let mut keys: BTreeMap<SeriesKey, usize> = BTreeMap::new();
    shots
        .iter()
        .map(|shot| {
            let key = (shot.run, shot.kind, shot.series_index.unwrap_or(1));
            let next = keys.len();
            *keys.entry(key).or_insert(next)
        })
        .collect()
}

/// The shots of one series of `shots`, in shot order. `number` is
/// [`SeriesStats::number`] of the statistics of the same shots with the
/// same `series_size`. The result is empty when no series has the number.
pub fn shots_of_series(
    shots: &[SessionShot],
    series_size: usize,
    number: usize,
) -> Vec<SessionShot> {
    let shots = shots_in_results(shots);
    let membership = series_of_shots(&shots, series_size.max(1));
    shots
        .into_iter()
        .zip(membership)
        .filter(|(_, series)| series + 1 == number)
        .map(|(shot, _)| shot)
        .collect()
}

/// `shots` without the calibration shots (FR-CAL-010, docs/10 §6.6).
fn shots_in_results(shots: &[SessionShot]) -> Vec<SessionShot> {
    shots
        .iter()
        .filter(|shot| shot.kind != Some(ShotKind::Calibration))
        .cloned()
        .collect()
}

fn series_stats(
    shots: &[SessionShot],
    membership: &[usize],
    series_size: usize,
    rows: &RowsByShot<'_>,
) -> Vec<SeriesStats> {
    let mut groups: Vec<Vec<&SessionShot>> = Vec::new();
    for (shot, &series) in shots.iter().zip(membership) {
        if groups.len() <= series {
            groups.resize_with(series + 1, Vec::new);
        }
        groups[series].push(shot);
    }
    groups
        .iter()
        .enumerate()
        .filter_map(|(index, chunk)| {
            let first = chunk.first()?;
            let last = chunk.last()?;
            let analysis: Vec<_> = chunk.iter().map(|shot| analysis_shot(shot)).collect();
            let group = group_analysis(&analysis);
            Some(SeriesStats {
                number: index + 1,
                series_index: first.series_index,
                kind: first.series_index.and(first.kind),
                run: first.series_index.and(first.run),
                first_shot: first.number,
                last_shot: last.number,
                shots: chunk.len(),
                complete: chunk.len()
                    >= first.series_size.map_or(series_size, |size| size as usize),
                total_int: group.total_int,
                total_tenths: group.total_tenths,
                average_tenths: group.total_tenths as f64 / chunk.len() as f64,
                best_tenths: chunk.iter().map(|shot| shot.score_tenths).max()?,
                worst_tenths: chunk.iter().map(|shot| shot.score_tenths).min()?,
                inner_tens: group.inner_tens,
                mpi_x_mm: group.mpi_x_mm,
                mpi_y_mm: group.mpi_y_mm,
                mean_radius_mm: group.mean_radius_mm,
                extreme_spread_mm: group.extreme_spread_mm,
                ring_counts: ring_counts(chunk),
                metrics: metric_aggregates(chunk, rows),
            })
        })
        .collect()
}

fn trend(shots: &[SessionShot], membership: &[usize], window: usize) -> Trend {
    let mut running = 0_u64;
    let points = shots
        .iter()
        .zip(membership)
        .enumerate()
        .map(|(index, (shot, &series))| {
            running += u64::from(shot.score_tenths);
            let start = (index + 1).saturating_sub(window);
            TrendPoint {
                number: shot.number,
                series: series + 1,
                score_tenths: shot.score_tenths,
                moving_avg_tenths: tenths_mean(&shots[start..=index]).unwrap_or(0.0),
                cumulative_avg_tenths: running as f64 / (index + 1) as f64,
            }
        })
        .collect();
    let half = shots.len() / 2;
    Trend {
        window,
        points,
        first_half_avg_tenths: (half > 0).then(|| tenths_mean(&shots[..half])).flatten(),
        second_half_avg_tenths: (half > 0)
            .then(|| tenths_mean(&shots[shots.len() - half..]))
            .flatten(),
    }
}

/// Hold values of the shots in scope that have a trace (FR-MET-004). A
/// row needs `aap_x_mm`, `aap_y_mm`, `hold_sd_x_mm`, `hold_sd_y_mm` and
/// `coverage_pct`; `control_ms` defaults to the schema default.
fn shot_holds(shots: &[SessionShot], rows: &RowsByShot<'_>) -> Vec<ShotHold> {
    shots
        .iter()
        .filter_map(|shot| {
            let metrics = &rows.get(&shot.number)?.metrics;
            let number = |key: &str| metrics.get(key)?.as_f64().filter(|v| v.is_finite());
            let control_ms = number("control_ms").unwrap_or(f64::from(default_control_ms()));
            Some(ShotHold {
                aap_x_mm: number("aap_x_mm")?,
                aap_y_mm: number("aap_y_mm")?,
                sd_x_mm: number("hold_sd_x_mm")?,
                sd_y_mm: number("hold_sd_y_mm")?,
                covered_us: number("coverage_pct")? * control_ms * 10.0,
            })
        })
        .collect()
}

/// The aggregate of a direction (docs/11 §4): the SD is the one of the
/// shortest turns from the mean direction, and the range is the sector of
/// the values, clockwise from `min` to `max`. `None` when the directions
/// cancel out, because then there is no mean direction.
fn direction_aggregate(key: &str, samples: &[f64], period: f64) -> Option<MetricAggregate> {
    let mean = angles::mean(samples, Some(period))?;
    let turns: Vec<(f64, f64)> = samples
        .iter()
        .map(|value| (angles::turn(mean, *value, period), *value))
        .collect();
    let squares = turns.iter().map(|(turn, _)| turn * turn).sum::<f64>();
    let by_turn = |a: &&(f64, f64), b: &&(f64, f64)| a.0.total_cmp(&b.0);
    Some(MetricAggregate {
        key: key.to_owned(),
        n: samples.len(),
        mean,
        sd: (turns.len() > 1).then(|| libm::sqrt(squares / (turns.len() - 1) as f64)),
        min: turns.iter().min_by(by_turn)?.1,
        max: turns.iter().max_by(by_turn)?.1,
    })
}

fn metric_aggregates(
    shots: &[impl Borrow<SessionShot>],
    rows: &RowsByShot<'_>,
) -> Vec<MetricAggregate> {
    let mut values: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
    for shot in shots {
        let Some(row) = rows.get(&shot.borrow().number) else {
            continue;
        };
        let recoil = row.metrics.get(RECOIL).and_then(serde_json::Value::as_bool) == Some(true);
        for (key, value) in &row.metrics {
            if recoil && is_follow_through(key) {
                continue;
            }
            // Flags (`low_coverage`, `recoil`) and missing values (null) are not
            // numeric metrics; non-finite numbers cannot occur in JSON.
            if let Some(number) = value.as_f64().filter(|number| number.is_finite()) {
                values.entry(key.as_str()).or_default().push(number);
            }
        }
    }
    let registry: Vec<&str> = definitions().iter().map(|metric| metric.key).collect();
    let mut keys: Vec<&str> = registry
        .iter()
        .copied()
        .filter(|key| values.contains_key(key))
        .collect();
    keys.extend(values.keys().copied().filter(|key| !registry.contains(key)));
    keys.into_iter()
        .filter_map(|key| {
            let samples = values.get(key)?;
            if let Some(period) = angles::period_deg(key) {
                return direction_aggregate(key, samples, period);
            }
            Some(MetricAggregate {
                key: key.to_owned(),
                n: samples.len(),
                mean: mean(samples)?,
                sd: sample_sd(samples),
                min: samples.iter().copied().fold(f64::INFINITY, f64::min),
                max: samples.iter().copied().fold(f64::NEG_INFINITY, f64::max),
            })
        })
        .collect()
}

/// Statistics of the given shots (in shot order) and their per-shot metric
/// rows. Rows for shots outside `shots` are ignored, so a filtered scope
/// can pass the session's full metric collection. Calibration shots are
/// not in the results (FR-CAL-010, docs/10 §6.6), so they are ignored too.
///
/// # Errors
/// Returns an error when `series_size` or `trend_window` is zero.
pub fn session_statistics(
    shots: &[SessionShot],
    metric_rows: &[MetricRow],
    options: &SessionStatsOptions,
) -> Result<SessionStatistics, String> {
    if options.series_size == 0 {
        return Err("series_size must be at least 1".into());
    }
    if options.trend_window == 0 {
        return Err("trend_window must be at least 1".into());
    }
    let mut results = shots_in_results(shots);
    if options.score_mode == ScoreMode::Integer {
        results = results.into_iter().map(SessionShot::whole_points).collect();
    }
    let shots = results.as_slice();
    let rows = &rows_by_shot(metric_rows);
    let analysis: Vec<_> = shots.iter().map(analysis_shot).collect();
    let group = group_analysis(&analysis);
    let membership = series_of_shots(shots, options.series_size);
    let series = series_stats(shots, &membership, options.series_size, rows);
    let best_series = series
        .iter()
        .rev()
        .max_by_key(|series| series.total_tenths)
        .map(|series| series.number);
    // A series that is not full has a low total, so it is never the worst.
    let worst_series = series
        .iter()
        .filter(|series| series.complete)
        .min_by_key(|series| series.total_tenths)
        .map(|series| series.number);
    let times: Option<Vec<i64>> = shots.iter().map(|shot| shot.t_us).collect();
    Ok(SessionStatistics {
        shots: shots.len(),
        series_size: options.series_size,
        total_int: group.total_int,
        total_tenths: group.total_tenths,
        inner_tens: group.inner_tens,
        score: score_summary(shots),
        ring_counts: ring_counts(shots),
        decimal_buckets: decimal_buckets(shots),
        series,
        phases: phase_stats(shots, rows),
        best_series,
        worst_series,
        trend: trend(shots, &membership, options.trend_window),
        metrics: metric_aggregates(shots, rows),
        trace_group: trace_group_analysis(&shot_holds(shots, rows)),
        timing: times
            .filter(|times| !times.is_empty())
            .map(|times| timing_analysis(&times)),
        group,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shot(number: u32, x_mm: f64, y_mm: f64, score_int: u8, score_tenths: u16) -> SessionShot {
        SessionShot {
            number,
            x_mm,
            y_mm,
            score_int,
            score_tenths,
            inner_ten: score_tenths >= 105,
            t_us: Some(i64::from(number - 1) * 10_000_000),
            series_index: None,
            kind: None,
            run: None,
            series_size: None,
            counted_int: None,
            counted_tenths: None,
        }
    }

    /// Hand-computed vector: five shots, two-shot series, window 2.
    fn vector() -> Vec<SessionShot> {
        vec![
            shot(1, 0.0, 0.0, 10, 109),
            shot(2, 2.0, 0.0, 10, 104),
            shot(3, 0.0, 2.0, 9, 96),
            shot(4, -4.0, 0.0, 8, 88),
            shot(5, 0.0, -6.0, 7, 75),
        ]
    }

    fn options() -> SessionStatsOptions {
        SessionStatsOptions {
            series_size: 2,
            trend_window: 2,
            score_mode: ScoreMode::Decimal,
        }
    }

    /// FR-SCO-010 "Whole points in the statistics": integer scoring is not
    /// the rounded decimal result, so the best series can be another one.
    #[test]
    fn fr_sco_010_integer_mode_counts_whole_points() {
        let shots = [
            shot(1, 0.0, 0.0, 10, 109),
            shot(2, 0.0, 0.0, 9, 99),
            shot(3, 0.0, 0.0, 10, 100),
            shot(4, 0.0, 0.0, 10, 101),
        ];
        let decimal = session_statistics(&shots, &[], &options()).expect("decimal");
        assert_eq!((decimal.total_tenths, decimal.best_series), (409, Some(1)));
        let integer = SessionStatsOptions {
            score_mode: ScoreMode::Integer,
            ..options()
        };
        let whole = session_statistics(&shots, &[], &integer).expect("integer");
        assert_eq!((whole.total_int, whole.total_tenths), (39, 390));
        assert_eq!(whole.best_series, Some(2));
        let score = whole.score.expect("score");
        assert!(close(Some(score.mean_tenths), 97.5));
        assert_eq!((score.best_tenths, score.best_shot), (100, 1));
        assert_eq!((score.worst_tenths, score.worst_shot), (90, 2));
        assert!(whole
            .trend
            .points
            .iter()
            .all(|point| point.score_tenths % 10 == 0));
        // The position values and the inner tens do not change.
        assert_eq!(whole.inner_tens, decimal.inner_tens);
        assert_eq!(whole.ring_counts, decimal.ring_counts);
        // A counted value (docs/07 §4.5) also becomes whole points.
        let mut counted = shot(1, 0.0, 0.0, 10, 105);
        (counted.counted_int, counted.counted_tenths) = (Some(8), Some(85));
        let whole = session_statistics(&[counted], &[], &integer).expect("integer");
        assert_eq!((whole.total_int, whole.total_tenths), (8, 80));
    }

    fn close(actual: Option<f64>, expected: f64) -> bool {
        actual.is_some_and(|value| (value - expected).abs() < 1e-9)
    }

    fn aim_row(number: u32, aiming_time_s: f64) -> MetricRow {
        MetricRow {
            number,
            metrics: [("aiming_time_s".to_owned(), serde_json::json!(aiming_time_s))].into(),
        }
    }

    /// FR-MET-005 "Recoil is not in the averages" (docs/11 §2.5): the
    /// follow-through values of a live-fire shot do not count, its other
    /// values do.
    #[test]
    fn fr_met_005_averages_leave_out_the_follow_through_of_a_recoil_shot() {
        let shots: Vec<SessionShot> = (1..=3).map(|n| shot(n, 0.0, 0.0, 10, 100)).collect();
        let row = |number: u32, follow: f64, aiming: f64, recoil: Option<bool>| {
            let mut row = aim_row(number, aiming);
            for key in ["followthrough_mm", "ft_speed_mm_s", "ft_return_mm"] {
                row.metrics.insert(key.to_owned(), follow.into());
            }
            if let Some(recoil) = recoil {
                row.metrics.insert("recoil".to_owned(), recoil.into());
            }
            row
        };
        // The row of shot 3 comes from a core without the flag.
        let rows = [
            row(1, 2.0, 4.0, Some(false)),
            row(2, 90.0, 6.0, Some(true)),
            row(3, 4.0, 8.0, None),
        ];
        let options = SessionStatsOptions {
            series_size: 10,
            trend_window: 5,
            score_mode: ScoreMode::Decimal,
        };
        let stats = session_statistics(&shots, &rows, &options).expect("stats");
        let of = |key: &str| {
            let metric = stats.metrics.iter().find(|m| m.key == key).expect("metric");
            (metric.n, metric.mean)
        };
        assert_eq!(of("aiming_time_s"), (3, 6.0));
        for key in ["followthrough_mm", "ft_speed_mm_s", "ft_return_mm"] {
            assert_eq!(of(key), (2, 3.0), "{key}");
        }
        // Only live-fire shots: there is no follow-through average.
        let stats = session_statistics(&shots[1..2], &rows, &options).expect("stats");
        assert!(stats.metrics.iter().all(|m| m.key != "ft_speed_mm_s"));
    }

    /// FR-SCO-005, docs/07 §4.5: a shot out of the window counts as 0 in
    /// the totals and the averages. The rings and the spread use its score.
    #[test]
    fn fr_sco_005_totals_and_averages_use_the_counted_values() {
        let mut shots = vec![shot(1, 0.0, 0.0, 10, 109), shot(2, 0.0, 0.0, 10, 109)];
        shots[1].counted_int = Some(0);
        shots[1].counted_tenths = Some(0);
        let stats = session_statistics(&shots, &[], &options()).expect("stats");
        assert_eq!((stats.total_int, stats.total_tenths), (10, 109));
        assert_eq!(stats.series[0].total_tenths, 109);
        assert_eq!(stats.phases[0].total_tenths, 109);
        assert_eq!(stats.inner_tens, 1);
        let score = stats.score.expect("score");
        assert!((score.mean_tenths - 54.5).abs() < 1e-9);
        assert_eq!(score.sd_tenths, Some(0.0));
        assert_eq!((score.worst_tenths, stats.ring_counts[0].count), (109, 2));
    }

    #[test]
    fn fr_met_005_series_metric_aggregates_and_ring_counts() {
        let shots: Vec<SessionShot> = [(1, 104), (2, 98), (3, 109), (4, 100), (5, 100)]
            .into_iter()
            .map(|(number, tenths)| SessionShot {
                series_index: Some(if number <= 3 { 1 } else { 2 }),
                kind: Some(ShotKind::Match),
                run: Some(0),
                ..shot(number, 0.0, 0.0, (tenths / 10) as u8, tenths)
            })
            .collect();
        let rows: Vec<MetricRow> = [4.0, 6.0, 8.0, 5.0, 7.0]
            .into_iter()
            .enumerate()
            .map(|(i, value)| aim_row(i as u32 + 1, value))
            .collect();
        let options = SessionStatsOptions {
            series_size: 10,
            trend_window: 5,
            score_mode: ScoreMode::Decimal,
        };
        let stats = session_statistics(&shots, &rows, &options).expect("stats");
        let aggregate = |metrics: &[MetricAggregate]| {
            metrics
                .iter()
                .find(|m| m.key == "aiming_time_s")
                .cloned()
                .expect("aiming_time_s")
        };
        let first = aggregate(&stats.series[0].metrics);
        assert_eq!((first.n, first.mean), (3, 6.0));
        assert!(close(first.sd, 2.0));
        let second = aggregate(&stats.series[1].metrics);
        assert_eq!((second.n, second.mean), (2, 6.0));
        assert!(close(second.sd, 2.0_f64.sqrt()));
        let session = aggregate(&stats.metrics);
        assert_eq!((session.n, session.mean), (5, 6.0));
        let rings = |counts: &[RingCount], score: u8| {
            counts
                .iter()
                .find(|r| r.score == score)
                .map_or(0, |r| r.count)
        };
        assert_eq!(rings(&stats.series[0].ring_counts, 10), 2);
        assert_eq!(rings(&stats.series[0].ring_counts, 9), 1);
    }

    #[test]
    fn fr_met_005_phase_aggregates() {
        let shots: Vec<SessionShot> = (1..=5)
            .map(|number| SessionShot {
                kind: Some(if number <= 2 {
                    ShotKind::Sighter
                } else {
                    ShotKind::Match
                }),
                run: Some(if number <= 2 { 0 } else { 1 }),
                series_index: Some(1),
                ..shot(number, 0.0, 0.0, 10, 100 + number as u16)
            })
            .collect();
        let rows: Vec<MetricRow> = (1..=5).map(|n| aim_row(n, f64::from(n))).collect();
        let options = SessionStatsOptions {
            series_size: 10,
            trend_window: 5,
            score_mode: ScoreMode::Decimal,
        };
        let stats = session_statistics(&shots, &rows, &options).expect("stats");
        assert_eq!(stats.phases.len(), 2);
        let (sighters, match_phase) = (&stats.phases[0], &stats.phases[1]);
        assert_eq!(
            (sighters.run, sighters.shots, sighters.total_tenths),
            (0, 2, 203)
        );
        assert_eq!(
            (match_phase.run, match_phase.shots, match_phase.total_tenths),
            (1, 3, 312)
        );
        assert!(close(Some(match_phase.average_tenths), 104.0));
        let mean = match_phase
            .metrics
            .iter()
            .find(|m| m.key == "aiming_time_s")
            .map(|m| m.mean);
        assert!(close(mean, 4.0));
        assert_eq!(
            match_phase
                .ring_counts
                .iter()
                .map(|r| r.count)
                .sum::<usize>(),
            3
        );
    }

    #[test]
    fn fr_met_007_metric_trend() {
        let points: Vec<(u32, Option<f64>)> = [10.0, 12.0, 14.0, 16.0, 18.0, 20.0]
            .into_iter()
            .enumerate()
            .map(|(i, value)| (i as u32 + 1, Some(value)))
            .collect();
        let trend = metric_trend(&points, 5, "s1_mm_s");
        let averages: Vec<f64> = trend.points.iter().map(|p| p.moving_avg).collect();
        assert_eq!(averages, vec![10.0, 11.0, 12.0, 13.0, 14.0, 16.0]);
        assert!(close(trend.first_half_mean, 12.0));
        assert!(close(trend.second_half_mean, 18.0));
        assert!(close(trend.points.last().map(|p| p.cumulative_avg), 15.0));
    }

    #[test]
    fn fr_met_007_metric_trend_skips_missing() {
        let points = [
            (1, Some(2.0)),
            (2, None),
            (3, Some(4.0)),
            (4, Some(f64::NAN)),
        ];
        let trend = metric_trend(&points, 5, "s1_mm_s");
        assert_eq!(
            trend.points.iter().map(|p| p.number).collect::<Vec<_>>(),
            vec![1, 3]
        );
        assert!(close(trend.points[1].moving_avg.into(), 3.0));
    }

    #[test]
    fn fr_cal_010_calibration_shots_are_excluded() {
        // Calibration shots between the practice shots change no total,
        // series, statistic or metric (docs/10 §6.6).
        let practice: Vec<SessionShot> = vector()
            .into_iter()
            .map(|shot| SessionShot {
                kind: Some(ShotKind::Practice),
                ..shot
            })
            .collect();
        let calibration = |number: u32| SessionShot {
            kind: Some(ShotKind::Calibration),
            t_us: Some(i64::from(number) * 1_000_000),
            ..shot(number, 30.0, -20.0, 3, 31)
        };
        let mut mixed = vec![calibration(6), calibration(7)];
        mixed.extend(practice.iter().cloned());
        mixed.push(calibration(8));
        let row = |number: u32, value: f64| MetricRow {
            number,
            metrics: [("hold_mm".to_owned(), serde_json::json!(value))].into(),
        };
        let mut rows: Vec<MetricRow> = (1..=5).map(|n| row(n, 1.0)).collect();
        rows.extend((6..=8).map(|n| row(n, 50.0)));
        let expected = session_statistics(&practice, &rows, &options()).expect("practice");
        let actual = session_statistics(&mixed, &rows, &options()).expect("mixed");
        assert_eq!(actual.shots, 5);
        assert_eq!(actual.total_tenths, expected.total_tenths);
        assert_eq!(actual.series.len(), expected.series.len());
        assert_eq!(
            serde_json::to_value(&actual).expect("json"),
            serde_json::to_value(&expected).expect("json")
        );
    }

    #[test]
    fn fr_met_005_session_score_summary_and_distributions() {
        let stats = session_statistics(&vector(), &[], &options()).expect("stats");
        assert_eq!(stats.shots, 5);
        assert_eq!((stats.total_int, stats.total_tenths), (44, 472));
        assert_eq!(stats.inner_tens, 1);
        let score = stats.score.expect("score summary");
        assert!(close(Some(score.mean_tenths), 94.4));
        assert!(close(Some(score.mean_int), 8.8));
        assert!(close(Some(score.median_tenths), 96.0));
        // Deviations 14.6, 9.6, 1.6, −6.4, −19.4 → Σd² = 725.2; /4 = 181.3.
        assert!(close(score.sd_tenths, libm::sqrt(181.3)));
        assert_eq!((score.best_tenths, score.best_shot), (109, 1));
        assert_eq!((score.worst_tenths, score.worst_shot), (75, 5));
        let rings: Vec<_> = stats
            .ring_counts
            .iter()
            .map(|ring| (ring.score, ring.count))
            .collect();
        assert_eq!(
            rings,
            [
                (10, 2),
                (9, 1),
                (8, 1),
                (7, 1),
                (6, 0),
                (5, 0),
                (4, 0),
                (3, 0),
                (2, 0),
                (1, 0),
                (0, 0)
            ]
        );
        let buckets: Vec<_> = stats
            .decimal_buckets
            .iter()
            .map(|bucket| (bucket.from_tenths, bucket.to_tenths, bucket.count))
            .collect();
        assert_eq!(
            buckets,
            [
                (105, None, 1),
                (100, Some(104), 1),
                (95, Some(99), 1),
                (90, Some(94), 0),
                (0, Some(89), 2)
            ]
        );
        assert_eq!(stats.ring_counts.iter().map(|r| r.count).sum::<usize>(), 5);
        assert_eq!(
            stats.decimal_buckets.iter().map(|b| b.count).sum::<usize>(),
            5
        );
    }

    #[test]
    fn fr_met_005_series_table_with_group_per_series() {
        let stats = session_statistics(&vector(), &[], &options()).expect("stats");
        assert_eq!(stats.series.len(), 3);
        let first = &stats.series[0];
        assert_eq!(
            (
                first.first_shot,
                first.last_shot,
                first.shots,
                first.complete
            ),
            (1, 2, 2, true)
        );
        assert_eq!((first.total_int, first.total_tenths), (20, 213));
        assert!(close(Some(first.average_tenths), 106.5));
        assert_eq!((first.best_tenths, first.worst_tenths), (109, 104));
        assert!(close(first.mpi_x_mm, 1.0) && close(first.mpi_y_mm, 0.0));
        assert!(close(first.mean_radius_mm, 1.0));
        assert!(close(first.extreme_spread_mm, 2.0));
        let second = &stats.series[1];
        assert_eq!((second.total_int, second.total_tenths), (17, 184));
        assert!(close(Some(second.average_tenths), 92.0));
        assert!(close(second.mpi_x_mm, -2.0) && close(second.mpi_y_mm, 1.0));
        assert!(close(second.mean_radius_mm, libm::sqrt(5.0)));
        assert!(close(second.extreme_spread_mm, libm::sqrt(20.0)));
        let third = &stats.series[2];
        assert_eq!(
            (third.shots, third.complete, third.total_tenths),
            (1, false, 75)
        );
        assert!(close(third.mean_radius_mm, 0.0));
        // The third series is not full, so it is not the worst one.
        assert_eq!((stats.best_series, stats.worst_series), (Some(1), Some(2)));
        // Whole-session group reuses `group_analysis` (MPI −0.4/−0.8, ES 8).
        assert!(close(stats.group.mpi_x_mm, -0.4) && close(stats.group.mpi_y_mm, -0.8));
        assert!(close(stats.group.extreme_spread_mm, 8.0));
        assert_eq!(stats.group.total_tenths, 472);
    }

    #[test]
    fn fr_met_007_trend_moving_cumulative_and_halves() {
        let stats = session_statistics(&vector(), &[], &options()).expect("stats");
        let moving: Vec<_> = stats
            .trend
            .points
            .iter()
            .map(|point| point.moving_avg_tenths)
            .collect();
        assert_eq!(moving, [109.0, 106.5, 100.0, 92.0, 81.5]);
        let cumulative: Vec<_> = stats
            .trend
            .points
            .iter()
            .map(|point| point.cumulative_avg_tenths)
            .collect();
        assert_eq!(cumulative, [109.0, 106.5, 103.0, 99.25, 94.4]);
        assert_eq!(stats.trend.first_half_avg_tenths, Some(106.5));
        assert_eq!(stats.trend.second_half_avg_tenths, Some(81.5));
        assert_eq!(stats.trend.window, 2);
        // The documented default window is 5 (docs/11 §5).
        let default =
            session_statistics(&vector(), &[], &SessionStatsOptions::default()).expect("stats");
        assert_eq!(default.trend.window, 5);
        assert!(close(
            default.trend.points.last().map(|p| p.moving_avg_tenths),
            94.4
        ));
        assert_eq!(default.series.len(), 1);
    }

    #[test]
    fn fr_met_005_metric_aggregates_mean_sd_range_in_registry_order() {
        let rows: Vec<MetricRow> = serde_json::from_str(
            r#"[
              {"number":1,"metrics":{"extra_key":2.0,"da_mm":1.0,"aiming_time_s":4.0,"low_coverage":false,"s1_mm_s":null}},
              {"number":2,"metrics":{"aiming_time_s":6.0,"da_mm":3.0}},
              {"number":3,"metrics":{"aiming_time_s":8.0}},
              {"number":99,"metrics":{"aiming_time_s":100.0}}
            ]"#,
        )
        .expect("rows");
        let stats = session_statistics(&vector(), &rows, &options()).expect("stats");
        let keys: Vec<_> = stats.metrics.iter().map(|m| m.key.as_str()).collect();
        assert_eq!(keys, ["aiming_time_s", "da_mm", "extra_key"]);
        let aiming = &stats.metrics[0];
        assert_eq!(
            (aiming.n, aiming.mean, aiming.min, aiming.max),
            (3, 6.0, 4.0, 8.0)
        );
        assert!(close(aiming.sd, 2.0));
        let da = &stats.metrics[1];
        assert_eq!((da.n, da.mean, da.min, da.max), (2, 2.0, 1.0, 3.0));
        assert!(close(da.sd, libm::sqrt(2.0)));
        assert_eq!((stats.metrics[2].n, stats.metrics[2].sd), (1, None));
    }

    #[test]
    fn fr_met_005_direction_aggregates() {
        let rows: Vec<MetricRow> = serde_json::from_str(
            r#"[
              {"number":1,"metrics":{"dir_deg":350.0,"hold_ellipse_angle_deg":178.0,"rel_dir_deg":0.0}},
              {"number":2,"metrics":{"dir_deg":20.0,"hold_ellipse_angle_deg":2.0,"rel_dir_deg":180.0}},
              {"number":3,"metrics":{"dir_deg":5.0}}
            ]"#,
        )
        .expect("rows");
        let stats = session_statistics(&vector(), &rows, &options()).expect("stats");
        // The opposite release directions have no mean direction.
        let keys: Vec<_> = stats.metrics.iter().map(|m| m.key.as_str()).collect();
        assert_eq!(keys, ["dir_deg", "hold_ellipse_angle_deg"]);
        let direction = &stats.metrics[0];
        assert!(close(Some(direction.mean), 5.0));
        assert!(close(direction.sd, 15.0));
        assert_eq!(
            (direction.n, direction.min, direction.max),
            (3, 350.0, 20.0)
        );
        let axis = &stats.metrics[1];
        assert!(angles::turn(0.0, axis.mean, 180.0).abs() < 1e-9);
        assert!(close(axis.sd, libm::sqrt(8.0)));
        assert_eq!((axis.min, axis.max), (178.0, 2.0));
    }

    #[test]
    fn fr_met_007_trend_of_a_direction() {
        let points = [(1, Some(350.0)), (2, Some(20.0)), (3, Some(5.0))];
        let trend = metric_trend(&points, 2, "dir_deg");
        let averages: Vec<_> = trend
            .points
            .iter()
            .map(|p| (libm::round(p.moving_avg), libm::round(p.cumulative_avg)))
            .collect();
        assert_eq!(averages, [(350.0, 350.0), (5.0, 5.0), (13.0, 5.0)]);
    }

    #[test]
    fn fr_met_004_trace_group_statistics_come_from_the_metric_rows() {
        let rows: Vec<MetricRow> = serde_json::from_str(
            r#"[
              {"number":1,"metrics":{"aap_x_mm":3.0,"aap_y_mm":0.0,"hold_sd_x_mm":2.0,"hold_sd_y_mm":1.0,"coverage_pct":25.0,"control_ms":1000}},
              {"number":2,"metrics":{"aap_x_mm":-3.0,"aap_y_mm":4.0,"hold_sd_x_mm":0.0,"hold_sd_y_mm":1.0,"coverage_pct":75.0}},
              {"number":3,"metrics":{"aap_x_mm":null,"aap_y_mm":null}},
              {"number":99,"metrics":{"aap_x_mm":50.0,"aap_y_mm":0.0,"hold_sd_x_mm":1.0,"hold_sd_y_mm":1.0,"coverage_pct":100.0}}
            ]"#,
        )
        .expect("rows");
        let stats = session_statistics(&vector(), &rows, &options()).expect("stats");
        let group = &stats.trace_group;
        // Shot 3 has no trace and shot 99 is not in scope.
        assert_eq!(group.shots, 2);
        assert!(close(group.ef_trace, 1.0));
        assert!(close(group.aim_stability_mm, libm::sqrt(52.0)));
        assert!(close(group.aim_accuracy_mm, 2.0));
        let empty = session_statistics(&vector(), &[], &options()).expect("stats");
        assert_eq!(empty.trace_group, TraceGroupAnalysis::default());
    }

    #[test]
    fn fr_met_005_timing_empty_scope_and_invalid_options() {
        let stats = session_statistics(&vector(), &[], &options()).expect("stats");
        let timing = stats.timing.expect("timing");
        assert!(close(Some(timing.duration_s), 40.0));
        assert!(close(timing.average_interval_s, 10.0));
        let mut untimed = vector();
        untimed[2].t_us = None;
        assert!(session_statistics(&untimed, &[], &options())
            .expect("stats")
            .timing
            .is_none());

        let empty = session_statistics(&[], &[], &SessionStatsOptions::default()).expect("empty");
        assert_eq!((empty.shots, empty.total_tenths), (0, 0));
        assert!(empty.score.is_none() && empty.timing.is_none());
        assert!(empty.series.is_empty() && empty.trend.points.is_empty());
        assert_eq!(empty.ring_counts.len(), 11);
        assert_eq!(empty.decimal_buckets.len(), 5);
        assert!(empty.trend.first_half_avg_tenths.is_none());

        let zero_series = SessionStatsOptions {
            series_size: 0,
            ..SessionStatsOptions::default()
        };
        assert!(session_statistics(&vector(), &[], &zero_series).is_err());
        let zero_window = SessionStatsOptions {
            trend_window: 0,
            score_mode: ScoreMode::Decimal,
            ..SessionStatsOptions::default()
        };
        assert!(session_statistics(&vector(), &[], &zero_window).is_err());
    }

    #[test]
    fn fr_met_005_decimal_bucket_edges_are_inclusive_tenths() {
        let shots: Vec<_> = [109, 105, 104, 100, 99, 95, 94, 90, 89, 0]
            .into_iter()
            .zip(1..)
            .map(|(tenths, number)| shot(number, 0.0, 0.0, (tenths / 10) as u8, tenths))
            .collect();
        let stats =
            session_statistics(&shots, &[], &SessionStatsOptions::default()).expect("stats");
        let counts: Vec<_> = stats.decimal_buckets.iter().map(|b| b.count).collect();
        assert_eq!(counts, [2, 2, 2, 2, 2]);
        assert_eq!(stats.ring_counts[0].count, 4);
        assert_eq!(stats.ring_counts[10].count, 1);
    }

    /// Run, kind and `series_index` of the session actor.
    type Series<'a> = Option<(usize, &'a str, u32)>;

    /// Station shot JSON: record `number`, then the session actor's run,
    /// kind and `series_index` when `series` is `Some`.
    fn station_shots(rows: &[(u32, Series<'_>, u16)]) -> Vec<SessionShot> {
        let json: Vec<serde_json::Value> = rows
            .iter()
            .map(|(number, series, tenths)| {
                let mut shot = serde_json::json!({
                    "number": number, "x_mm": 0.0, "y_mm": 0.0,
                    "score_int": tenths / 10, "score_tenths": tenths, "inner_ten": false,
                });
                if let Some((run, kind, index)) = series {
                    shot["run"] = serde_json::json!(run);
                    shot["kind"] = serde_json::json!(kind);
                    shot["series_index"] = serde_json::json!(index);
                }
                shot
            })
            .collect();
        serde_json::from_value(serde_json::Value::Array(json)).expect("shots")
    }

    #[test]
    fn fr_ses_007_statistics_group_series_by_series_index() {
        // Record 3 was deleted. The session actor puts records 1 and 2 in
        // series 1 and record 4 in series 2 (a series size of 2).
        let shots = station_shots(&[
            (1, Some((0, "practice", 1)), 100),
            (2, Some((0, "practice", 1)), 90),
            (4, Some((0, "practice", 2)), 80),
        ]);
        let stats =
            session_statistics(&shots, &[], &SessionStatsOptions::default()).expect("stats");
        let series: Vec<_> = stats
            .series
            .iter()
            .map(|s| (s.number, s.first_shot, s.last_shot, s.shots, s.total_tenths))
            .collect();
        assert_eq!(series, [(1, 1, 2, 2, 190), (2, 4, 4, 1, 80)]);
        let json = serde_json::to_value(&stats).expect("JSON");
        assert_eq!(json["series"][1]["series_index"], 2);
        let trend: Vec<_> = (0..3)
            .map(|i| json["trend"]["points"][i]["series"].clone())
            .collect();
        assert_eq!(trend, [1, 1, 2]);

        // Sighters and match shots of the same series_index are two series.
        let mixed = station_shots(&[
            (1, Some((0, "sighter", 1)), 100),
            (2, Some((1, "match", 1)), 90),
            (3, Some((1, "match", 1)), 80),
        ]);
        let stats =
            session_statistics(&mixed, &[], &SessionStatsOptions::default()).expect("stats");
        let series: Vec<_> = stats
            .series
            .iter()
            .map(|s| (s.first_shot, s.last_shot))
            .collect();
        assert_eq!(series, [(1, 1), (2, 3)]);

        // Shots without series_index (older sessions) use the series size.
        let older = station_shots(&[(1, None, 100), (2, None, 90), (4, None, 80)]);
        let options = SessionStatsOptions {
            series_size: 2,
            trend_window: 5,
            score_mode: ScoreMode::Decimal,
        };
        let stats = session_statistics(&older, &[], &options).expect("stats");
        let series: Vec<_> = stats
            .series
            .iter()
            .map(|s| (s.first_shot, s.last_shot, s.complete))
            .collect();
        assert_eq!(series, [(1, 2, true), (4, 4, false)]);
        let json = serde_json::to_value(&stats).expect("JSON");
        assert!(json["series"][0].get("series_index").is_none());
    }

    /// FR-SES-007: the preset phase gives the size of a full series, for
    /// example 5 shots in a 25 m match and 10 shots in a 10 m match.
    #[test]
    fn fr_ses_007_a_full_series_has_the_size_of_its_phase() {
        let five: Vec<SessionShot> = (1..=12)
            .map(|number| SessionShot {
                series_index: Some((number - 1) / 5 + 1),
                series_size: Some(5),
                kind: Some(ShotKind::Match),
                run: Some(0),
                ..shot(number, 0.0, 0.0, 10, 100 + (number / 6) as u16)
            })
            .collect();
        let stats = session_statistics(&five, &[], &SessionStatsOptions::default()).expect("stats");
        let complete: Vec<_> = stats.series.iter().map(|s| (s.shots, s.complete)).collect();
        assert_eq!(complete, [(5, true), (5, true), (2, false)]);
        // The two shots of the last series have the lowest total.
        assert_eq!((stats.best_series, stats.worst_series), (Some(2), Some(1)));
        assert_eq!(stats.series[0].run, Some(0));

        // A sixth shot outside the window counts with the policy `flag`. The
        // series stays full.
        let mut extra = five;
        extra[5].series_index = Some(1);
        let stats =
            session_statistics(&extra, &[], &SessionStatsOptions::default()).expect("stats");
        assert_eq!((stats.series[0].shots, stats.series[0].complete), (6, true));
    }

    #[test]
    fn fr_met_005_ties_go_to_the_earliest_shot_and_series() {
        let shots = [shot(1, 0.0, 0.0, 10, 100), shot(2, 1.0, 0.0, 10, 100)];
        let stats = session_statistics(
            &shots,
            &[],
            &SessionStatsOptions {
                series_size: 1,
                trend_window: 5,
                score_mode: ScoreMode::Decimal,
            },
        )
        .expect("stats");
        let score = stats.score.expect("score");
        assert_eq!((score.best_shot, score.worst_shot), (1, 1));
        assert_eq!((stats.best_series, stats.worst_series), (Some(1), Some(1)));
        assert!(close(Some(score.median_tenths), 100.0));
    }

    /// The standard deviation of a sample divides by n − 1.
    #[test]
    fn fr_met_004_standard_deviation_of_a_sample() {
        assert_eq!(sample_sd(&[2.0, 4.0, 9.0]), Some(libm::sqrt(13.0)));
        assert_eq!(sample_sd(&[101.0, 101.0]), Some(0.0));
        assert_eq!(sample_sd(&[101.0]), None);
        assert_eq!(sample_sd(&[]), None);
    }

    /// The median of an even number of shots is between the two middle ones.
    #[test]
    fn fr_met_004_median_of_an_even_number_of_shots() {
        let mut shots = vector();
        shots.truncate(4);
        let median = |shots: &[SessionShot]| score_summary(shots).expect("shots").median_tenths;
        assert!(close(Some(median(&shots)), 100.0));
        assert!(close(Some(median(&vector())), 96.0));
    }

    /// The shots of one series, without the calibration shots. The numbers
    /// are those of the series statistics.
    #[test]
    fn fr_met_004_shots_of_one_series() {
        let mut shots = vector();
        shots[1].kind = Some(ShotKind::Calibration);
        let numbers = |number: usize| -> Vec<u32> {
            shots_of_series(&shots, 2, number)
                .iter()
                .map(|shot| shot.number)
                .collect()
        };
        assert_eq!(numbers(1), [1, 3]);
        assert_eq!(numbers(2), [4, 5]);
        assert!(numbers(0).is_empty() && numbers(3).is_empty());
    }

    /// A hold counts with the time that its trace covers.
    #[test]
    fn fr_met_004_the_weight_of_a_hold_is_its_covered_time() {
        let row = |control_ms: Option<f64>| {
            let mut row = aim_row(1, 1.0);
            for key in ["aap_x_mm", "aap_y_mm", "hold_sd_x_mm", "hold_sd_y_mm"] {
                row.metrics.insert(key.to_owned(), 1.0.into());
            }
            row.metrics.insert("coverage_pct".to_owned(), 50.0.into());
            if let Some(control_ms) = control_ms {
                row.metrics
                    .insert("control_ms".to_owned(), control_ms.into());
            }
            row
        };
        for (control_ms, covered_us) in [
            (Some(600.0), 300_000.0),
            (None, f64::from(default_control_ms()) * 500.0),
        ] {
            let rows = [row(control_ms)];
            let holds = shot_holds(&vector(), &rows_by_shot(&rows));
            assert_eq!(holds.len(), 1, "only shot 1 has a trace");
            assert!(close(Some(holds[0].covered_us), covered_us));
        }
    }
}
