import { useRef, useState } from 'react';
import { Download, X } from 'lucide-react';
import { core_version } from '../../pkg/oosst_wasm';
import type { MetricValues } from '../analysisPreferences';
import { appSetting, useAppSetting } from '../appSettings';
import { download } from '../download';
import { exportFileName, type ExportSessionInput } from '../exports';
import { t } from '../i18n';
import { useDialogFocus } from '../keyboard';
import { useScoreMode } from '../scoreMode';
import { pdfDocument } from '../tools/print/pdfWriter';
import type { Target } from '../types';
import { jsonCodec, useViewSetting } from '../viewSettings';
import { reportInput } from './reportData';
import { REPORT_SECTIONS, reportPages, type ReportSection } from './sessionReport';

const isSections = (value: unknown): value is ReportSection[] =>
  Array.isArray(value) && value.every((item) => REPORT_SECTIONS.includes(item as ReportSection));
const sectionsCodec = jsonCodec(isSections);

/**
 * The section choice and the download of the PDF report (FR-PAR-015,
 * docs/13 §8). The choice is the view setting `history.report_sections`.
 */
export default function ReportDialog({
  session,
  target,
  rows,
  metricKeys,
  onClose,
}: {
  session: ExportSessionInput;
  target: Target;
  rows: { number: number; metrics: MetricValues }[];
  metricKeys: string[];
  onClose: () => void;
}) {
  const [sections, setSections] = useViewSetting<ReportSection[]>(
    'history',
    'report_sections',
    sectionsCodec,
    REPORT_SECTIONS,
  );
  const [scoreMode] = useScoreMode();
  const trendWindow = useAppSetting<number>('analysis.moving_average_window');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const dialog = useRef<HTMLDivElement | null>(null);
  // NFR-USA-003: the section choice takes the focus; Escape cancels it.
  useDialogFocus(dialog, { trap: false, onEscape: onClose });

  async function make() {
    setBusy(true);
    setError('');
    try {
      const input = await reportInput({
        session,
        target,
        rows,
        metricKeys,
        minN: appSetting<number>('analysis.min_n_correlation'),
        version: core_version(),
        scoreMode,
        trendWindow,
      });
      const bytes = pdfDocument(reportPages(input, new Set(sections)));
      download(
        exportFileName(session.snapshot.title, 'report_pdf'),
        new Blob([bytes], { type: 'application/pdf' }),
      );
      onClose();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div ref={dialog} className="report-dialog" role="dialog" aria-label={t('report.dialog')}>
      <fieldset>
        <legend>{t('report.sections')}</legend>
        {REPORT_SECTIONS.map((section) => (
          <label key={section}>
            <input
              type="checkbox"
              checked={sections.includes(section)}
              onChange={(event) =>
                setSections(
                  REPORT_SECTIONS.filter((item) =>
                    item === section ? event.target.checked : sections.includes(item),
                  ),
                )
              }
            />
            {t(`report.section.${section}`)}
          </label>
        ))}
      </fieldset>
      <div className="library-form-actions">
        <button type="button" className="button button-secondary" onClick={onClose}>
          <X size={14} /> {t('report.cancel')}
        </button>
        <button
          type="button"
          className="button button-primary"
          disabled={busy || sections.length === 0}
          onClick={() => void make()}
        >
          <Download size={14} /> {t('report.download')}
        </button>
      </div>
      {error && (
        <p className="settings-warning" role="alert">
          {error}
        </p>
      )}
    </div>
  );
}
