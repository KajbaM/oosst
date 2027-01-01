import type { ShotKind } from './types';

/** JSON shape of `oosst_core::analysis::TraceGroupAnalysis` (FR-MET-004). */
export interface TraceGroupStatistics {
  shots: number;
  ef_trace: number | null;
  aim_stability_mm: number | null;
  aim_accuracy_mm: number | null;
}

/** `avg_<metric>` and `sd_<metric>` (FR-MET-005). */
export interface MetricAggregate {
  key: string;
  n: number;
  mean: number;
  sd: number | null;
  min: number;
  max: number;
}

/** JSON shape of `oosst_core::session_stats::SessionStatistics` (FR-MET-005/007). */
export interface SessionStatistics {
  shots: number;
  series_size: number;
  total_int: number;
  total_tenths: number;
  inner_tens: number;
  score: {
    mean_tenths: number;
    mean_int: number;
    median_tenths: number;
    sd_tenths: number | null;
    best_tenths: number;
    best_shot: number;
    worst_tenths: number;
    worst_shot: number;
  } | null;
  ring_counts: { score: number; count: number }[];
  decimal_buckets: { from_tenths: number; to_tenths: number | null; count: number }[];
  series: {
    number: number;
    /** The session actor's series and kind; absent for fixed-size chunks. */
    series_index?: number;
    kind?: ShotKind;
    /** The engine run of the series: the series index starts again in each run. */
    run?: number;
    first_shot: number;
    last_shot: number;
    shots: number;
    complete: boolean;
    total_int: number;
    total_tenths: number;
    average_tenths: number;
    best_tenths: number;
    worst_tenths: number;
    inner_tens: number;
    mpi_x_mm: number | null;
    mpi_y_mm: number | null;
    mean_radius_mm: number | null;
    extreme_spread_mm: number | null;
    ring_counts: { score: number; count: number }[];
    metrics: MetricAggregate[];
  }[];
  /** One entry per engine run (FR-MET-005, FR-MET-007). */
  phases: {
    run: number;
    shots: number;
    total_int: number;
    total_tenths: number;
    average_tenths: number;
    inner_tens: number;
    ring_counts: { score: number; count: number }[];
    metrics: MetricAggregate[];
  }[];
  best_series: number | null;
  worst_series: number | null;
  trend: {
    window: number;
    points: {
      number: number;
      /** `series[].number` of the series that holds the shot. */
      series: number;
      score_tenths: number;
      moving_avg_tenths: number;
      cumulative_avg_tenths: number;
    }[];
    first_half_avg_tenths: number | null;
    second_half_avg_tenths: number | null;
  };
  metrics: MetricAggregate[];
  group: {
    shots: number;
    extreme_spread_mm: number | null;
    mean_radius_mm: number | null;
    mpi_x_mm: number | null;
    mpi_y_mm: number | null;
    r50_mm: number | null;
    sd_x_mm: number | null;
    sd_y_mm: number | null;
    sd_radial_mm?: number | null;
    average_int?: number | null;
    mpi_off_mm?: number | null;
    mpi_dir_deg?: number | null;
    elliptical_factor?: number | null;
    enclosing_circle: { x_mm: number; y_mm: number; r_mm: number } | null;
  };
  /** Trace group values from the metric rows (FR-MET-004, docs/11 §4). */
  trace_group: TraceGroupStatistics;
  timing: {
    duration_s: number;
    average_interval_s: number | null;
    interval_stability_pct: number | null;
  } | null;
}

/** The mean of scores in tenths, with two decimals. */
export const average = (tenths: number | null | undefined) =>
  tenths == null ? '--' : (tenths / 10).toFixed(2);

/**
 * The mark of a series in the series table (FR-MET-005). The core gives a
 * tie to the earliest series. Thus one series that is the best and the
 * worst means that there is no difference to show, and it has no mark.
 */
export const seriesMark = (
  number: number,
  {
    series,
    best_series,
    worst_series,
  }: Pick<SessionStatistics, 'best_series' | 'worst_series'> & { series: unknown[] },
): 'best' | 'worst' | null => {
  if (series.length < 2 || best_series === worst_series) return null;
  return number === best_series ? 'best' : number === worst_series ? 'worst' : null;
};
