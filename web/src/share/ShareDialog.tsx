import { useEffect, useMemo, useRef, useState } from 'react';
import { Download, Share2 } from 'lucide-react';
import { LiveTrace, display_settings_json } from '../../pkg/oosst_wasm';
import type { MetricValues } from '../analysisPreferences';
import { errorMessage, requestJson } from '../api';
import type { DisplayPreferences } from '../displayPreferences';
import { download } from '../download';
import { exportFileName, type ExportSessionInput } from '../exports';
import { t } from '../i18n';
import { useDialogFocus } from '../keyboard';
import type { ProgressEntry } from '../progressData';
import type { ShotDetail } from '../recordedShot';
import { formatShotScore, useScoreMode } from '../scoreMode';
import { shotFace, shotsOnFace } from '../sessionFace';
import { resultShots } from '../shotNumbers';
import { styledTrace } from '../traceSegments';
import type { Target } from '../types';
import { useLoad } from '../useLoad';
import {
  chosenComparison,
  comparisonSentence,
  comparisonText,
  scaleLabels,
  sessionComparisons,
  type ImportedResults,
} from './comparison';
import ComparisonFile from './ComparisonFile';
import { fireText, highlightText, sessionHighlights } from './highlights';
import ShareChoices from './ShareChoices';
import { SHARE_HEIGHT, SHARE_WIDTH, drawShareImage, type ShareContent } from './shareImage';
import { shareFacts, useShareOptions } from './shareOptions';
import './ShareDialog.css';

/** The part of the trace around the shot that the image shows, µs. */
const BEFORE_US = 4_000_000;
const AFTER_US = 300_000;
/** The view fits this last part of the hold, µs. The approach can leave it. */
const HOLD_US = 1_500_000;

/** The coloured trace of a stored shot and its reach around the shot time. */
function shotTrace(detail: ShotDetail, target: Target, controlMs: number) {
  const { t_us: shotUs } = detail.shot;
  const points = detail.points.filter(
    (point) => point.t_us >= shotUs - BEFORE_US && point.t_us <= shotUs + AFTER_US,
  );
  if (points.length < 2) return null;
  const model = new LiveTrace();
  try {
    model.configure_target_json(JSON.stringify(target));
    model.set_control_ms(controlMs);
    model.load_recorded_json(JSON.stringify(points), shotUs);
    const settings = JSON.parse(display_settings_json('')) as DisplayPreferences;
    const { segments } = styledTrace(model, target, settings, null, 0, 0);
    const hold = points.filter((point) => point.t_us >= shotUs - HOLD_US);
    return {
      segments,
      radiusMm: Math.max(0, ...hold.map((point) => Math.hypot(point.x_mm, point.y_mm))),
    };
  } finally {
    model.free();
  }
}

/**
 * The share image of a stored session (FR-REP-010): the preview, the
 * choices, and the buttons that save the image or give it to another app.
 * The station sends the image nowhere (A14).
 */
export default function ShareDialog({
  session,
  target: sessionTarget,
  rows,
  controlMs,
  canImport,
  onClose,
}: {
  session: ExportSessionInput;
  target: Target;
  rows: { number: number; metrics: MetricValues }[];
  controlMs: number;
  /** The role can import comparison results (FR-NET-003). */
  canImport: boolean;
  onClose: () => void;
}) {
  const { snapshot, started_utc: started, shooterName, disciplineName } = session;
  const sessionId = snapshot.session_id ?? '';
  const [options, setOptions] = useShareOptions();
  const { format, picture, headline, facts, showDate, showTitle } = options;
  const [showName, setShowName] = useState(false);
  const [scoreMode] = useScoreMode();
  const scores = options.scores ?? scoreMode;
  const [error, setError] = useState('');
  const canvas = useRef<HTMLCanvasElement | null>(null);
  const dialog = useRef<HTMLDivElement | null>(null);
  useDialogFocus(dialog, { onEscape: onClose });

  const progress = useLoad<ProgressEntry[]>('/api/v1/history/progress');
  const about = useLoad<{ repository: string | null }>('/api/v1/about');
  const ownResults = useLoad<{ imported: ImportedResults | null }>('/api/v1/comparisons');
  const imported = ownResults.data?.imported ?? null;
  const shots = useMemo(() => resultShots(snapshot.shots), [snapshot.shots]);
  // Without the other sessions, the image has no personal best.
  const settled = progress.data !== null || progress.error !== null;
  const found = useMemo(() => {
    if (!settled) return null;
    const history = (progress.data ?? []).filter(
      (entry) => entry.shooter_id === (snapshot.shooter_id ?? null),
    );
    return sessionHighlights(sessionId, shots, rows, history, scores === 'integer' ? 'integer' : 'decimal');
  }, [settled, progress.data, snapshot.shooter_id, sessionId, shots, rows, scores]);
  const shown = useMemo(() => {
    if (!found) return null;
    const { headline: first, facts: others } = shareFacts(found.highlights, { headline, facts });
    return { kind: first.kind, texts: [first, ...others].map((fact) => highlightText(fact, scores)) };
  }, [found, headline, facts, scores]);

  const comparisons = useMemo(
    () => sessionComparisons(snapshot.discipline_id ?? null, sessionTarget.id, shots, imported),
    [snapshot.discipline_id, sessionTarget.id, shots, imported],
  );
  const comparison = chosenComparison(comparisons, options.comparison);

  const best = shots.find((shot) => shot.number === found?.best_shot);
  const target = useMemo(
    () => shotFace(sessionTarget, snapshot.faces, best),
    [sessionTarget, snapshot.faces, best],
  );
  const [detail, setDetail] = useState<ShotDetail | null>(null);
  const [traceRead, setTraceRead] = useState(false);
  const bestNumber = best?.number;
  useEffect(() => {
    if (bestNumber === undefined) return;
    const reading = new AbortController();
    requestJson<ShotDetail>(
      `/api/v1/history/sessions/${encodeURIComponent(sessionId)}/shots/${bestNumber}?control_ms=${controlMs}`,
      { signal: reading.signal },
    )
      .then(setDetail)
      .catch((reason: unknown) => {
        // The image then shows the shot without its trace.
        if (!reading.signal.aborted) setError(errorMessage(reason));
      })
      .finally(() => {
        if (!reading.signal.aborted) setTraceRead(true);
      });
    return () => reading.abort();
  }, [sessionId, bestNumber, controlMs]);

  const trace = useMemo(
    () => (picture === 'trace' && detail ? shotTrace(detail, target, controlMs) : null),
    [picture, detail, target, controlMs],
  );
  const ready = Boolean(found && best) && traceRead && (about.data !== null || about.error !== null);
  const texts = shown?.texts ?? [];
  const address = about.data?.repository?.replace(/^https?:\/\//, '') ?? null;
  useEffect(() => {
    if (!ready || !shown || !best || !canvas.current) return;
    const date = new Date(started).toLocaleDateString(undefined, { dateStyle: 'medium' });
    const faceShots = shotsOnFace(shots, snapshot.faces, target.id);
    const [first, ...others] = shown.texts;
    const bestScore =
      scores === 'both'
        ? t('share.bothValues', {
            decimal: formatShotScore(best, 'decimal'),
            integer: formatShotScore(best, 'integer'),
          })
        : formatShotScore(best, scores);
    const content: ShareContent = {
      headline: first,
      facts: others,
      comparison: comparison && {
        ...comparisonText(comparison),
        marks: comparison.marks,
        labels: scaleLabels(comparison),
        mark: comparison.mark,
        bar: comparison.kind === 'record',
      },
      title: showTitle ? snapshot.title : null,
      details: [disciplineName ?? target.name, fireText(snapshot), showDate ? date : null].filter(
        (text): text is string => text !== null,
      ),
      name: showName ? (shooterName ?? null) : null,
      tagline: t('share.tagline'),
      address,
      target,
      shots: picture === 'trace' ? [best] : faceShots,
      best: best.number,
      caption:
        picture === 'trace'
          ? t('share.bestShot', { score: bestScore })
          : t('share.allShots', { count: faceShots.length }),
      trace,
    };
    if (!drawShareImage(canvas.current, format, content)) setError(t('share.failed'));
  }, [
    ready,
    shown,
    comparison,
    scores,
    best,
    started,
    shots,
    snapshot,
    target,
    disciplineName,
    shooterName,
    showName,
    showDate,
    showTitle,
    address,
    picture,
    trace,
    format,
  ]);

  async function image(): Promise<Blob> {
    const blob = await new Promise<Blob | null>((resolve) =>
      canvas.current ? canvas.current.toBlob(resolve, 'image/png') : resolve(null),
    );
    if (!blob) throw new Error(t('share.failed'));
    return blob;
  }
  const name = exportFileName(snapshot.title, 'share_png');
  const act = (action: (blob: Blob) => Promise<void> | void) => {
    setError('');
    image()
      .then(action)
      .catch((reason: unknown) => {
        // The user closed the list of apps.
        if (reason instanceof DOMException && reason.name === 'AbortError') return;
        setError(errorMessage(reason));
      });
  };
  // Only a page of this computer or with HTTPS can give a file to an app.
  const canSend =
    typeof navigator.canShare === 'function' &&
    navigator.canShare({ files: [new File([], name, { type: 'image/png' })] });

  return (
    <div
      className="dialog-backdrop"
      role="presentation"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <div
        ref={dialog}
        className="session-dialog share-dialog"
        role="dialog"
        aria-modal="true"
        aria-label={t('share.dialog')}
      >
        <div className="dialog-heading">
          <h2>{t('share.dialog')}</h2>
        </div>
        <p className="dialog-hint">{t('share.hint')}</p>
        <div className="share-layout">
          <div className="share-preview">
            {settled && !best ? (
              <p role="status">{t('share.noShots')}</p>
            ) : (
              !ready && <p role="status">{t('share.busy')}</p>
            )}
            <canvas
              ref={canvas}
              hidden={!ready}
              width={SHARE_WIDTH}
              height={SHARE_HEIGHT[format]}
              role="img"
              aria-label={t('share.preview')}
              aria-describedby="share-texts"
              data-headline={shown?.kind}
              data-trace={trace !== null}
            />
            {/* The words of the image, for a screen reader. */}
            <ul id="share-texts" className="share-texts">
              {texts.map((text) => (
                <li key={text.label}>{t('share.previewText', text)}</li>
              ))}
              {comparison && <li>{comparisonSentence(comparison)}</li>}
            </ul>
          </div>
          <ShareChoices
            options={options}
            scores={scores}
            found={found?.highlights ?? []}
            comparisons={comparisons}
            showName={shooterName ? showName : null}
            onChange={setOptions}
            onShowName={setShowName}
          >
            <ComparisonFile
              imported={imported}
              loadError={ownResults.error}
              canImport={canImport}
              repository={about.data?.repository ?? null}
              onChanged={ownResults.reload}
            />
          </ShareChoices>
        </div>
        {error && (
          <div className="dialog-error" role="alert">
            {error}
          </div>
        )}
        <div className="dialog-actions">
          <button type="button" className="button button-secondary" onClick={onClose}>
            {t('share.close')}
          </button>
          {canSend && (
            <button
              type="button"
              className="button button-secondary"
              disabled={!ready}
              onClick={() =>
                act((blob) => navigator.share({ files: [new File([blob], name, { type: 'image/png' })] }))
              }
            >
              <Share2 size={15} /> {t('share.send')}
            </button>
          )}
          <button
            type="button"
            className="button button-primary"
            disabled={!ready}
            onClick={() => act((blob) => download(name, blob))}
          >
            <Download size={15} /> {t('share.save')}
          </button>
        </div>
      </div>
    </div>
  );
}
