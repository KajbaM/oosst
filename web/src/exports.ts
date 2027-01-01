import { results_csv_json, shots_csv_json, summary_json, trace_csv_json } from '../pkg/oosst_wasm';
import type { MetricValues } from './analysisPreferences';
import { cardPrimitives, shiftPrimitive, type Primitive, type PrintTarget } from './tools/print/drawing';
import { svgDocument } from './tools/print/svgWriter';
import { t } from './i18n';
import type { ScoreMode } from './scoreMode';
import { faceGroups } from './sessionFace';
import { phaseNumber, statisticsShots } from './shotNumbers';
import type { Shot, Snapshot, Target } from './types';

/**
 * Session exports of History (FR-DATA-004, FR-REP-007, docs/16 §7). The core
 * writes the CSV and JSON files (`oosst_core::export`); this module maps the
 * History data to its input and starts the download.
 */

export type ExportFormat =
  | 'shots_csv'
  | 'trace_csv'
  | 'shots_csv_comma'
  | 'trace_csv_comma'
  | 'summary_json'
  | 'target_png'
  | 'target_svg'
  | 'session_oosst'
  | 'report_pdf';
export const EXPORT_FORMATS: ExportFormat[] = [
  'shots_csv',
  'trace_csv',
  'shots_csv_comma',
  'trace_csv_comma',
  'summary_json',
  'target_png',
  'target_svg',
  'session_oosst',
  'report_pdf',
];

/** The files that a session gives: the exports and the share image (FR-REP-010). */
type SessionFile = ExportFormat | 'share_png';

const SUFFIX: Record<SessionFile, string> = {
  shots_csv: 'shots.csv',
  trace_csv: 'trace.csv',
  shots_csv_comma: 'shots.csv',
  trace_csv_comma: 'trace.csv',
  summary_json: 'summary.json',
  target_png: 'target.png',
  target_svg: 'target.svg',
  session_oosst: 'session.oosst',
  report_pdf: 'report.pdf',
  share_png: 'share.png',
};

/**
 * `<title>-<format>.<ext>`. The letters and digits of each language stay in
 * the name; each other character, except `-` and `_`, becomes `_`.
 */
export function exportFileName(title: string, format: SessionFile): string {
  const base = title.trim().replace(/[^\p{L}\p{M}\p{N}_-]/gu, '_') || 'session';
  return `${base}-${SUFFIX[format]}`;
}

export interface ExportSessionInput {
  snapshot: Snapshot;
  started_utc: string;
  shooterName?: string;
  disciplineName?: string;
}

/** The `ShotsExport` input of the core: session metadata and shots with metrics. */
export function shotsExportInput(
  { snapshot, started_utc, shooterName, disciplineName }: ExportSessionInput,
  rows: { number: number; metrics: MetricValues }[],
) {
  const byNumber = new Map(rows.map((row) => [row.number, row.metrics]));
  return {
    session: {
      id: snapshot.session_id ?? '',
      title: snapshot.title,
      started_utc,
      shooter: shooterName ?? snapshot.shooter_id ?? null,
      discipline: disciplineName ?? snapshot.discipline_id ?? null,
      preset: snapshot.preset_name ?? snapshot.preset_id ?? null,
      target_id: snapshot.target_id,
      status: snapshot.status,
      elapsed_us: snapshot.elapsed_us,
    },
    shots: snapshot.shots.map((shot) => {
      const metrics: Record<string, number | null> = {};
      for (const [key, value] of Object.entries(byNumber.get(shot.number) ?? {}))
        metrics[key] = typeof value === 'number' && Number.isFinite(value) ? value : null;
      return {
        number: shot.number,
        display_number: shot.display_number ?? null,
        // The core writes this value plus 1 as the phase. A target change is no phase.
        run: typeof shot.run === 'number' ? phaseNumber(shot.run, snapshot.summary?.phases ?? []) - 1 : null,
        series_index: shot.series_index ?? null,
        kind: shot.kind ?? null,
        status: shot.status ?? null,
        t_us: shot.t_us,
        x_mm: shot.x_mm,
        y_mm: shot.y_mm,
        score_int: shot.score_int,
        score_tenths: shot.score_tenths,
        counted_tenths: shot.counted_tenths ?? null,
        inner_ten: shot.inner_ten,
        out_of_window: shot.out_of_window ?? false,
        metrics,
      };
    }),
  };
}

export interface TraceAnswer {
  number: number;
  t_us: number;
  points: { t_us: number; x_mm: number; y_mm: number; break_before?: boolean }[];
}

/**
 * The trace input of the core; `shot` is the number that the user sees.
 * Sighters and match shots both start at 1, so the kind is necessary.
 */
export function traceExportInput(traces: TraceAnswer[], shots: Shot[]) {
  const byRecord = new Map(shots.map((shot) => [shot.number, shot]));
  return traces.map((trace) => ({
    shot: byRecord.get(trace.number)?.display_number ?? trace.number,
    kind: byRecord.get(trace.number)?.kind ?? null,
    t_us: trace.t_us,
    points: trace.points.map((point) => ({
      t_us: point.t_us,
      x_mm: point.x_mm,
      y_mm: point.y_mm,
      break_before: point.break_before ?? false,
    })),
  }));
}

function coreText(answer: string): string {
  const parsed = JSON.parse(answer) as { ok: boolean; result?: string; message?: string };
  if (!parsed.ok || typeof parsed.result !== 'string') throw new Error(parsed.message ?? t('export.failed'));
  return parsed.result;
}

/** `decimalComma`: the file is for a spreadsheet of a region with a decimal comma. */
export const shotsCsv = (input: ReturnType<typeof shotsExportInput>, decimalComma: boolean) =>
  coreText(shots_csv_json(JSON.stringify(input), decimalComma));
export const traceCsv = (input: ReturnType<typeof traceExportInput>, decimalComma: boolean) =>
  coreText(trace_csv_json(JSON.stringify(input), decimalComma));
/** One row of the result list of the range hub: `ResultLine` of the core. */
export interface ResultLine {
  event: string | null;
  ranked_by: ScoreMode;
  place: number | null;
  shooter: string | null;
  lane: number | null;
  started_utc: string | null;
  shots: number;
  total_int: number;
  total_tenths: number;
  inner_tens: number;
  series_int: number[];
  series_tenths: number[];
  session_id: string | null;
}
export const resultsCsv = (lines: ResultLine[], decimalComma: boolean) =>
  coreText(results_csv_json(JSON.stringify(lines), decimalComma));
export function summaryJson(input: ReturnType<typeof shotsExportInput>): string {
  const parsed = JSON.parse(summary_json(JSON.stringify(input))) as {
    ok: boolean;
    result?: unknown;
    message?: string;
  };
  if (!parsed.ok) throw new Error(parsed.message ?? t('export.failed'));
  return `${JSON.stringify(parsed.result, null, 2)}\n`;
}

/** Print fields of the target; the History target has no ring line data, so defaults apply. */
function printTarget(target: Target & Partial<PrintTarget>): PrintTarget {
  return {
    id: target.id,
    name: target.name,
    card: target.card,
    black: target.black,
    rings: target.rings,
    ring_line_width_mm: target.ring_line_width_mm ?? 0.1,
    white_center_dot: target.white_center_dot ?? false,
    white_aiming_lines: target.white_aiming_lines ?? null,
  };
}

/** The space (mm) between two target faces in one drawing. */
const FACE_GAP_MM = 10;

/**
 * SVG of the target face in true nominal mm with one circle of the
 * projectile diameter per valid shot (docs/16 §7). +y of the shot is up.
 * After a target swap, the faces are side by side, each with its own shots.
 */
export function targetSvg(target: Target, shots: Shot[], faces?: Snapshot['faces']): string {
  const primitives: Primitive[] = [];
  let left = 0;
  let height = 0;
  for (const group of faceGroups(target, faces, statisticsShots(shots))) {
    if (left > 0) left += FACE_GAP_MM;
    const { card } = group.target;
    const cx = card.width_mm / 2;
    const cy = card.height_mm / 2;
    const r = group.target.default_projectile_diameter_mm / 2;
    const marks: Primitive[] = group.shots
      .filter((shot) => Number.isFinite(shot.x_mm) && Number.isFinite(shot.y_mm))
      .map((shot) => ({
        kind: 'circle',
        cx: cx + shot.x_mm,
        cy: cy - shot.y_mm,
        r,
        fill: 'grey',
        stroke: 'black',
        width: 0.2,
      }));
    const face = cardPrimitives(printTarget(group.target), { style: 'full', outerRings: true, scale: 1 });
    primitives.push(...[...face, ...marks].map((item) => shiftPrimitive(item, left, 0)));
    left += card.width_mm;
    height = Math.max(height, card.height_mm);
  }
  return svgDocument({ width_mm: left, height_mm: height, primitives });
}
