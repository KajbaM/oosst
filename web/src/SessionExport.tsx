import { useState } from 'react';
import { authHeaders, RequestError, requestJson } from './api';
import type { MetricValues } from './analysisPreferences';
import {
  EXPORT_FORMATS,
  download,
  exportFileName,
  shotsCsv,
  shotsExportInput,
  summaryJson,
  targetSvg,
  traceCsv,
  traceExportInput,
  type ExportFormat,
  type ExportSessionInput,
  type TraceAnswer,
} from './exports';
import { t } from './i18n';
import ReportDialog from './report/ReportDialog';
import { useShortcutAction } from './shortcuts';
import { defaultAt } from './settingsSchema';
import { statisticsShots } from './shotNumbers';
import type { Target } from './types';

/** Shots per traces request; the station allows at most 200. */
const PAGE = 100;

/** The files that have metric values: they wait for the metric rows. */
const WITH_METRICS: ReadonlySet<ExportFormat> = new Set(['shots_csv', 'summary_json', 'report_pdf']);

/**
 * Export menu of the History session header (FR-REP-007, FR-DATA-004). The
 * trace export uses the selected shot, or every valid shot without a selection.
 */
export default function SessionExport({
  session,
  target,
  rows,
  shotNumber,
  controlMs,
  canvas,
  onError,
  metricKeys,
}: {
  session: ExportSessionInput;
  target: Target;
  /** The metric rows for `controlMs`, or `null` while they are not loaded. */
  rows: { number: number; metrics: MetricValues }[] | null;
  shotNumber: number | null;
  controlMs: number;
  canvas: () => HTMLCanvasElement | null;
  onError: (message: string) => void;
  /** The metric columns of the report shot tables (FR-PAR-015). */
  metricKeys: string[];
}) {
  const { snapshot } = session;
  const [reporting, setReporting] = useState(false);
  // Ctrl+P in History opens the PDF report of this session (FR-UI-003, docs/13 §5.1).
  useShortcutAction((action) => {
    if (action !== 'print_report') return;
    if (rows) setReporting(true);
    else onError(t('export.noMetrics'));
  });
  async function traces(): Promise<TraceAnswer[]> {
    const numbers =
      shotNumber !== null ? [shotNumber] : statisticsShots(snapshot.shots).map((shot) => shot.number);
    const after = defaultAt<number>('metrics.followthrough_ms');
    const id = encodeURIComponent(snapshot.session_id ?? '');
    const out: TraceAnswer[] = [];
    for (let start = 0; start < numbers.length; start += PAGE) {
      const page = numbers.slice(start, start + PAGE).join(',');
      const answer = await requestJson<{ traces: TraceAnswer[] }>(
        `/api/v1/history/sessions/${id}/traces?shots=${page}&before_ms=${controlMs}&after_ms=${after}`,
      );
      if (Array.isArray(answer.traces)) out.push(...answer.traces);
    }
    return out;
  }
  async function run(format: ExportFormat) {
    const name = exportFileName(snapshot.title, format);
    if (!rows && WITH_METRICS.has(format)) throw new Error(t('export.noMetrics'));
    const metricRows = rows ?? [];
    switch (format) {
      case 'shots_csv':
        return download(name, shotsCsv(shotsExportInput(session, metricRows)), 'text/csv');
      case 'summary_json':
        return download(name, summaryJson(shotsExportInput(session, metricRows)), 'application/json');
      case 'trace_csv':
        return download(name, traceCsv(traceExportInput(await traces(), snapshot.shots)), 'text/csv');
      case 'target_svg':
        return download(name, targetSvg(target, snapshot.shots), 'image/svg+xml');
      case 'report_pdf':
        setReporting(true);
        return;
      case 'session_oosst': {
        // fetch sends the client token of a paired client (FR-DATA-004).
        const response = await fetch(
          `/api/v1/history/sessions/${encodeURIComponent(snapshot.session_id ?? '')}/export.oosst`,
          { headers: authHeaders() },
        );
        if (!response.ok) throw new RequestError(await response.text());
        return download(name, await response.blob(), 'application/vnd.sqlite3');
      }
      case 'target_png': {
        const element = canvas();
        if (!element) throw new Error(t('export.noTarget'));
        const blob = await new Promise<Blob | null>((resolve) => element.toBlob(resolve, 'image/png'));
        if (!blob) throw new Error(t('export.noTarget'));
        return download(name, blob, 'image/png');
      }
    }
  }
  return (
    <>
      <label className="session-export inline-field">
        {t('export.label')}
        <select
          value=""
          onChange={(event) => {
            const format = event.target.value as ExportFormat;
            if (!EXPORT_FORMATS.includes(format)) return;
            run(format).catch((reason: unknown) =>
              onError(reason instanceof Error ? reason.message : String(reason)),
            );
          }}
        >
          <option value="">{t('export.choose')}</option>
          {EXPORT_FORMATS.map((format) => (
            <option key={format} value={format} disabled={!rows && WITH_METRICS.has(format)}>
              {t(`export.${format}`)}
            </option>
          ))}
        </select>
      </label>
      {reporting && rows && (
        <ReportDialog
          session={session}
          target={target}
          rows={rows}
          metricKeys={metricKeys}
          onClose={() => setReporting(false)}
        />
      )}
    </>
  );
}
