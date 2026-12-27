import { useState } from 'react';
import { requestJson } from './api';
import type { MetricValues } from './analysisPreferences';
import { download, downloadFromStation } from './download';
import {
  EXPORT_FORMATS,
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
import { useAppSetting } from './appSettings';
import { statisticsShots } from './shotNumbers';
import type { Target } from './types';

/** Shots per traces request; the station allows at most 200. */
const PAGE = 100;

/** The files that have metric values: they wait for the metric rows. */
const WITH_METRICS: ReadonlySet<ExportFormat> = new Set([
  'shots_csv',
  'shots_csv_comma',
  'summary_json',
  'report_pdf',
]);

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
  const followthroughMs = useAppSetting<number>('metrics.followthrough_ms');
  // Ctrl+P in History opens the PDF report of this session (FR-UI-003, docs/13 §5.1).
  useShortcutAction((action) => {
    if (action !== 'print_report') return;
    if (rows) setReporting(true);
    else onError(t('export.noMetrics'));
  });
  async function traces(): Promise<TraceAnswer[]> {
    const numbers =
      shotNumber !== null ? [shotNumber] : statisticsShots(snapshot.shots).map((shot) => shot.number);
    const id = encodeURIComponent(snapshot.session_id ?? '');
    const out: TraceAnswer[] = [];
    for (let start = 0; start < numbers.length; start += PAGE) {
      const page = numbers.slice(start, start + PAGE).join(',');
      const answer = await requestJson<{ traces: TraceAnswer[] }>(
        `/api/v1/history/sessions/${id}/traces?shots=${page}&before_ms=${controlMs}&after_ms=${followthroughMs}`,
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
      case 'shots_csv_comma':
        return download(
          name,
          new Blob([shotsCsv(shotsExportInput(session, metricRows), format === 'shots_csv_comma')], {
            type: 'text/csv',
          }),
        );
      case 'summary_json':
        return download(
          name,
          new Blob([summaryJson(shotsExportInput(session, metricRows))], { type: 'application/json' }),
        );
      case 'trace_csv':
      case 'trace_csv_comma':
        return download(
          name,
          new Blob(
            [traceCsv(traceExportInput(await traces(), snapshot.shots), format === 'trace_csv_comma')],
            { type: 'text/csv' },
          ),
        );
      case 'target_svg':
        return download(
          name,
          new Blob([targetSvg(target, snapshot.shots, snapshot.faces)], { type: 'image/svg+xml' }),
        );
      case 'report_pdf':
        setReporting(true);
        return;
      case 'session_oosst':
        return downloadFromStation(
          `/api/v1/history/sessions/${encodeURIComponent(snapshot.session_id ?? '')}/export.oosst`,
          { name },
        );
      case 'target_png': {
        const element = canvas();
        if (!element) throw new Error(t('export.noTarget'));
        const blob = await new Promise<Blob | null>((resolve) => element.toBlob(resolve, 'image/png'));
        if (!blob) throw new Error(t('export.noTarget'));
        return download(name, blob);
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
