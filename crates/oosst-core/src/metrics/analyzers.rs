//! Shot-context analyzers (FR-EXT-003, docs/18 §5). Each per-shot metric
//! comes from one analyzer in [`ANALYZERS`]. An analyzer is a pure function
//! of the [`ShotContext`]. The context computes the shared window sums one
//! time, when the first analyzer needs them.

use super::centers::ShotCenters;
use super::hold::{extended_hold, weighted_mean_position};
use super::registry::{analyzer_ids, MetricValues, RECOIL};
use super::release::Release;
use super::window::{weighted_mean_distance, weighted_spread, window, Samples, Window};
use super::MetricParams;
use crate::settings::{AimingZone, DaMode, TenACenter};
use crate::stream::StreamKind;
use crate::{analysis::AnalysisShot, geometry::direction_deg, trace::TracePoint, Target};
use core::cell::OnceCell;

/// ft_disp and the start of the ft_return window: W[0, +250 ms]
/// (docs/11 §2.5).
const FT_DISP_US: i64 = 250_000;
/// S1 window W[−1000 ms, 0] (docs/11 §2).
const S1_US: i64 = 1_000_000;
/// Coverage below this percentage sets `low_coverage` (docs/11 §1).
const LOW_COVERAGE_PCT: f64 = 80.0;
/// `settling` compares W[−3000, −1500] with W[−1500, 0] (docs/11 §3.1).
const SETTLING_MS: i64 = 3000;

/// The span of time around the shot that an analyzer reads, in ms
/// relative to the shot (docs/18 §5). `from_ms = None` means "from the
/// start of the episode".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnalysisWindow {
    pub from_ms: Option<i64>,
    pub to_ms: i64,
}

/// Inputs of all analyzers for one shot (docs/18 §5): the aim samples,
/// the target geometry, the shot, the previous shot and the parameters.
pub struct ShotContext<'a> {
    pub points: &'a [TracePoint],
    pub target: &'a Target,
    pub shot: &'a AnalysisShot,
    pub shot_us: i64,
    pub previous_us: Option<i64>,
    /// Absolute-ten centre for 10a0 (docs/11 §2.2): the shot's AAP when
    /// `ten_a_center` is `aap`.
    pub center: (f64, f64),
    /// MPI of the shot's kind group (docs/11 §2.3 `mpi_to_shot`).
    pub mpi: (f64, f64),
    pub params: &'a MetricParams,
    pub(super) samples: Samples<'a>,
    control: OnceCell<Window>,
    s1: OnceCell<Window>,
    s2: OnceCell<Window>,
    ft_disp: OnceCell<Window>,
    ft_full: OnceCell<Window>,
    ft_late: OnceCell<Window>,
}

impl<'a> ShotContext<'a> {
    pub fn new(
        points: &'a [TracePoint],
        target: &'a Target,
        shot: &'a AnalysisShot,
        shot_us: i64,
        previous_us: Option<i64>,
        centers: impl Into<ShotCenters>,
        params: &'a MetricParams,
    ) -> Self {
        let centers = centers.into();
        // One trace can have several shots (FR-TRK-006). The samples up to
        // the previous shot belong to that shot.
        let points = match previous_us.filter(|previous| *previous < shot_us) {
            Some(previous) => &points[points.partition_point(|p| p.t_us <= previous)..],
            None => points,
        };
        let samples = Samples::new(points);
        // The AAP does not depend on the centre (docs/11 §2.4).
        let center = match params.ten_a_center {
            TenACenter::Aap => {
                let start = shot_us - i64::from(params.control_ms) * 1000;
                weighted_mean_position(&samples, start, shot_us).unwrap_or(centers.ten_a)
            }
            _ => centers.ten_a,
        };
        Self {
            points,
            target,
            shot,
            shot_us,
            previous_us,
            center,
            mpi: centers.mpi,
            params,
            samples,
            control: OnceCell::new(),
            s1: OnceCell::new(),
            s2: OnceCell::new(),
            ft_disp: OnceCell::new(),
            ft_full: OnceCell::new(),
            ft_late: OnceCell::new(),
        }
    }

    fn control_us(&self) -> i64 {
        i64::from(self.params.control_ms) * 1000
    }

    fn followthrough_us(&self) -> i64 {
        i64::from(self.params.followthrough_ms) * 1000
    }

    /// W[−C, 0].
    fn control(&self) -> &Window {
        let start = self.shot_us - self.control_us();
        cell_window(self, &self.control, start, self.shot_us)
    }

    fn s1(&self) -> &Window {
        cell_window(self, &self.s1, self.shot_us - S1_US, self.shot_us)
    }

    fn s2(&self) -> &Window {
        let s2_us = i64::from(self.params.s2_window_ms) * 1000;
        cell_window(self, &self.s2, self.shot_us - s2_us, self.shot_us)
    }

    fn ft_disp(&self) -> &Window {
        cell_window(self, &self.ft_disp, self.shot_us, self.shot_us + FT_DISP_US)
    }

    fn ft_full(&self) -> &Window {
        let end = self.shot_us + self.followthrough_us();
        cell_window(self, &self.ft_full, self.shot_us, end)
    }

    fn ft_late(&self) -> &Window {
        let end = self.shot_us + self.followthrough_us();
        cell_window(self, &self.ft_late, self.shot_us + FT_DISP_US, end)
    }

    /// The average aiming point: time-weighted mean over W[−C, 0]
    /// (docs/11 §2.4).
    pub fn aap(&self) -> Option<(f64, f64)> {
        let control = self.control();
        (control.covered > 0).then_some((
            control.x / control.covered as f64,
            control.y / control.covered as f64,
        ))
    }
}

fn cell_window<'c>(
    ctx: &'c ShotContext<'_>,
    cell: &'c OnceCell<Window>,
    start: i64,
    end: i64,
) -> &'c Window {
    cell.get_or_init(|| {
        window(
            &ctx.samples,
            ctx.target,
            start,
            end,
            ctx.center,
            ctx.params.speed_smoothing_ms,
        )
    })
}

/// A shot-context analyzer (FR-EXT-003, docs/18 §5).
pub trait ShotAnalyzer: Sync {
    /// Namespaced id, for example `core.speed`.
    fn id(&self) -> &'static str;
    /// Streams that must be present; the analyzer does not run without them.
    fn required_streams(&self) -> &'static [StreamKind] {
        &[StreamKind::Aim]
    }
    /// The time span around the shot that the analyzer reads.
    fn window(&self, params: &MetricParams) -> AnalysisWindow;
    /// Adds the analyzer's metrics to `out`.
    fn compute(&self, ctx: &ShotContext<'_>, out: &mut MetricValues);
}

fn control_window(params: &MetricParams) -> AnalysisWindow {
    AnalysisWindow {
        from_ms: Some(-i64::from(params.control_ms)),
        to_ms: 0,
    }
}

fn per_second(path: f64, covered_us: i64) -> Option<f64> {
    (covered_us > 0).then_some(path * 1_000_000.0 / covered_us as f64)
}

fn mean_position(w: &Window) -> Option<(f64, f64)> {
    (w.covered > 0).then_some((w.x / w.covered as f64, w.y / w.covered as f64))
}

fn distance(x: f64, y: f64) -> f64 {
    libm::sqrt(x * x + y * y)
}

/// `aiming_time_s` (T, docs/11 §2.1) and `interval_s` (Δt).
pub struct Timing;

impl ShotAnalyzer for Timing {
    fn id(&self) -> &'static str {
        analyzer_ids::TIMING
    }

    fn window(&self, _: &MetricParams) -> AnalysisWindow {
        AnalysisWindow {
            from_ms: None,
            to_ms: 0,
        }
    }

    fn compute(&self, ctx: &ShotContext<'_>, out: &mut MetricValues) {
        let target = ctx.target;
        let card = &target.card;
        // S_min: the outermost ring radius plus the projectile radius.
        let scoring_radius = target
            .rings
            .iter()
            .map(|ring| ring.diameter_mm)
            .fold(0.0, f64::max)
            / 2.0
            + target.default_projectile_diameter_mm / 2.0;
        let episode_gap_us = i64::from(ctx.params.episode_gap_ms) * 1000;
        let mut entry = None;
        for point in ctx.points.iter().filter(|p| p.t_us <= ctx.shot_us).rev() {
            let r = distance(point.x_mm, point.y_mm);
            let inside = match ctx.params.aiming_zone {
                AimingZone::Card => {
                    card.width_mm > 0.0
                        && card.height_mm > 0.0
                        && point.x_mm.abs() <= card.width_mm / 2.0
                        && point.y_mm.abs() <= card.height_mm / 2.0
                }
                AimingZone::ScoringArea => r <= scoring_radius,
                AimingZone::BlackX2 => r <= target.black.diameter_mm,
                AimingZone::Episode => true,
            };
            if !inside {
                break;
            }
            if entry.is_some_and(|last: i64| last - point.t_us > episode_gap_us) {
                break;
            }
            entry = Some(point.t_us);
        }
        out.number(
            "aiming_time_s",
            entry.map(|start| (ctx.shot_us - start) as f64 / 1_000_000.0),
        );
        out.number(
            "interval_s",
            ctx.previous_us
                .filter(|previous| *previous <= ctx.shot_us)
                .map(|previous| (ctx.shot_us - previous) as f64 / 1_000_000.0),
        );
    }
}

/// Zone percentages over W[−C, 0] and the control coverage (docs/11 §2).
pub struct HoldZone;

impl ShotAnalyzer for HoldZone {
    fn id(&self) -> &'static str {
        analyzer_ids::HOLD_ZONE
    }

    fn window(&self, params: &MetricParams) -> AnalysisWindow {
        control_window(params)
    }

    fn compute(&self, ctx: &ShotContext<'_>, out: &mut MetricValues) {
        let control = ctx.control();
        let percent = |duration: i64| {
            (control.covered > 0).then_some(100.0 * duration as f64 / control.covered as f64)
        };
        out.number("p10_0", percent(control.p10));
        out.number("p10a0", percent(control.p10a));
        out.number("p10_5", percent(control.p105));
        out.number("p10a5", percent(control.p10a5));
        let coverage = control.covered as f64 / (f64::from(ctx.params.control_ms) * 10.0);
        out.number("coverage_pct", Some(coverage));
        out.flag("low_coverage", coverage < LOW_COVERAGE_PCT);
    }
}

/// S1, S2, L, L250 and the S2 coverage (docs/11 §2).
pub struct Speed;

impl ShotAnalyzer for Speed {
    fn id(&self) -> &'static str {
        analyzer_ids::SPEED
    }

    fn window(&self, params: &MetricParams) -> AnalysisWindow {
        AnalysisWindow {
            from_ms: Some(-i64::from(params.control_ms.max(1000))),
            to_ms: 0,
        }
    }

    fn compute(&self, ctx: &ShotContext<'_>, out: &mut MetricValues) {
        let (s1, s2) = (ctx.s1(), ctx.s2());
        out.number("s1_mm_s", per_second(s1.path, s1.covered));
        out.number("s2_mm_s", per_second(s2.path, s2.covered));
        // A window without covered time has no trace length. The value 0
        // would mean an aim point that did not move.
        let length = |path: f64, covered_us: i64| (covered_us > 0).then_some(path);
        let control = ctx.control();
        out.number("l_mm", length(control.path, control.covered));
        out.number("l250_mm", length(s2.path, s2.covered));
        out.number(
            "s2_coverage_pct",
            Some(s2.covered as f64 / (f64::from(ctx.params.s2_window_ms) * 10.0)),
        );
    }
}

/// DA, the shot direction and the AAP values (docs/11 §2, §2.3, §2.4).
pub struct Position;

impl ShotAnalyzer for Position {
    fn id(&self) -> &'static str {
        analyzer_ids::POSITION
    }

    fn window(&self, params: &MetricParams) -> AnalysisWindow {
        control_window(params)
    }

    fn compute(&self, ctx: &ShotContext<'_>, out: &mut MetricValues) {
        let (x, y) = (ctx.shot.x_mm, ctx.shot.y_mm);
        let aap = ctx.aap();
        let da = match ctx.params.da_mode {
            DaMode::CenterToShot => Some(distance(x, y)),
            DaMode::AapToShot => aap.map(|p| distance(p.0 - x, p.1 - y)),
            DaMode::MpiToShot => Some(distance(x - ctx.mpi.0, y - ctx.mpi.1)),
        };
        out.number("da_mm", da);
        out.number("dir_deg", Some(direction_deg(x, y)));
        out.number("aap_x_mm", aap.map(|p| p.0));
        out.number("aap_y_mm", aap.map(|p| p.1));
        out.number("aap_dev_mm", aap.map(|p| distance(p.0 - x, p.1 - y)));
        out.number("aap_off_mm", aap.map(|p| distance(p.0, p.1)));
    }
}

/// Hold spread about the AAP over W[−C, 0] (docs/11 §3.1).
pub struct Hold;

impl ShotAnalyzer for Hold {
    fn id(&self) -> &'static str {
        analyzer_ids::HOLD
    }

    fn window(&self, params: &MetricParams) -> AnalysisWindow {
        // `settling` reads W[−3000, 0] (docs/11 §3.1).
        AnalysisWindow {
            from_ms: Some((-i64::from(params.control_ms)).min(-SETTLING_MS)),
            to_ms: 0,
        }
    }

    fn compute(&self, ctx: &ShotContext<'_>, out: &mut MetricValues) {
        let start = ctx.shot_us - ctx.control_us();
        let aap = ctx.aap();
        if ctx.params.extended {
            extended_hold(&ctx.samples, ctx.target, start, ctx.shot_us, aap, out);
        }
        out.number(
            "hold_mr_mm",
            aap.and_then(|c| weighted_mean_distance(&ctx.samples, start, ctx.shot_us, c)),
        );
        let spread = aap.and_then(|c| weighted_spread(&ctx.samples, start, ctx.shot_us, c));
        out.number("hold_sd_x_mm", spread.map(|s| s.0));
        out.number("hold_sd_y_mm", spread.map(|s| s.1));
    }
}

/// ft_disp, ft_speed and ft_return (docs/11 §2.5).
pub struct FollowThrough;

impl ShotAnalyzer for FollowThrough {
    fn id(&self) -> &'static str {
        analyzer_ids::FOLLOW_THROUGH
    }

    fn window(&self, params: &MetricParams) -> AnalysisWindow {
        AnalysisWindow {
            from_ms: Some(-i64::from(params.control_ms)),
            to_ms: i64::from(params.followthrough_ms).max(FT_DISP_US / 1000),
        }
    }

    fn compute(&self, ctx: &ShotContext<'_>, out: &mut MetricValues) {
        out.flag(RECOIL, ctx.params.recoil);
        let (x, y) = (ctx.shot.x_mm, ctx.shot.y_mm);
        out.number(
            "followthrough_mm",
            mean_position(ctx.ft_disp()).map(|p| distance(p.0 - x, p.1 - y)),
        );
        let full = ctx.ft_full();
        out.number("ft_speed_mm_s", per_second(full.path, full.covered));
        let late = (ctx.followthrough_us() > FT_DISP_US)
            .then(|| mean_position(ctx.ft_late()))
            .flatten();
        out.number(
            "ft_return_mm",
            late.zip(ctx.aap())
                .map(|(p, aap)| distance(p.0 - aap.0, p.1 - aap.1)),
        );
    }
}

/// The analyzer registry (FR-EXT-003): every per-shot metric comes from
/// one of these analyzers.
pub static ANALYZERS: &[&dyn ShotAnalyzer] = &[
    &Timing,
    &HoldZone,
    &Speed,
    &Position,
    &Hold,
    &FollowThrough,
    &Release,
];

/// The analyzers whose values depend on the shot centres (docs/11 §2.2,
/// §2.3): the zone percentages and DA.
pub static CENTER_ANALYZERS: &[&dyn ShotAnalyzer] = &[&HoldZone, &Position];

/// Runs only `CENTER_ANALYZERS`. The result is in registry order.
pub fn run_center_analyzers(ctx: &ShotContext<'_>) -> MetricValues {
    let mut out = MetricValues::default();
    for analyzer in CENTER_ANALYZERS {
        analyzer.compute(ctx, &mut out);
    }
    out.sort_by_registry();
    out
}

/// Runs every registered analyzer whose streams are present. The result
/// is in registry order.
pub fn run_analyzers(ctx: &ShotContext<'_>, available: &[StreamKind]) -> MetricValues {
    let mut out = MetricValues::default();
    for analyzer in ANALYZERS {
        if analyzer
            .required_streams()
            .iter()
            .all(|kind| available.contains(kind))
        {
            analyzer.compute(ctx, &mut out);
        }
    }
    out.sort_by_registry();
    out
}
