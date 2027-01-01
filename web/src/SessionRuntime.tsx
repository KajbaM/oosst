import { sessionClock } from './sessionWords';
import { useEffect, useRef, useState } from 'react';
import { RotateCcw, Trash2, X } from 'lucide-react';
import type { MetricCollection } from './analysisPreferences';
import { reasonLabel } from './audioDetection';
import { ConformityFlag } from './Conformity';
import EpisodeList from './EpisodeList';
import { SummaryStatistics } from './GroupStatistics';
import { hasMessage, t } from './i18n';
import { useDialogFocus } from './keyboard';
import { formatScore } from './score';
import { soundEventAction } from './soundLog';
import { useStateOf } from './useStateOf';
import type { SessionSummary, SessionWarning, Shot, ShotKind, Snapshot, SoundEvent, Totals } from './types';

/** Kinds in the order a headline total prefers them. Calibration shots do not count (FR-CAL-010). */
const HEADLINE_KINDS: ShotKind[] = ['match', 'practice', 'sighter'];

/** Kinds in the order of the rows of the end summary. */
const SUMMARY_KINDS: ShotKind[] = [...HEADLINE_KINDS, 'calibration'];

const KIND_LABELS: Record<ShotKind, string> = {
  match: t('session.match'),
  practice: t('session.practice'),
  sighter: t('session.kindSighter'),
  calibration: t('session.calibration'),
};

export { shotLabel } from './shotNumbers';

/**
 * The text of a session warning (A10). The target has the name of the
 * target list (`/api/v1/targets`), as in the New session dialog. An
 * unknown target keeps its id. An unknown code shows the station text.
 */
export function warningText(warning: SessionWarning, targets: { id: string; name: string }[]): string {
  const key = `warnings.${warning.code}`;
  if (!hasMessage(key)) return warning.message;
  const target = targets.find((item) => item.id === warning.target_id)?.name ?? warning.target_id;
  return t(key, { target, delay: ((warning.delay_us ?? 0) / 1000).toFixed(1) });
}

/**
 * The first shot kind of the headline order that has totals. `next` is the
 * kind of the next shot: after the sighters, a match or a practice without
 * a shot has no headline, and not the total of the sighters.
 */
export function headlineKind(
  summary: SessionSummary | null | undefined,
  next?: ShotKind | null,
): ShotKind | null {
  const kind = summary && HEADLINE_KINDS.find((item) => summary.by_kind[item]);
  if (!kind || (kind === 'sighter' && (next === 'match' || next === 'practice'))) return null;
  return kind;
}

/** The core totals of the headline kind, or null without one. */
export function headlineTotals(
  summary: SessionSummary | null | undefined,
  next?: ShotKind | null,
): Totals | null {
  const kind = headlineKind(summary, next);
  return kind && summary ? (summary.by_kind[kind] ?? null) : null;
}

/** True when the session has sighters and no shot that is a result (FR-HIST-003). */
function onlySighters(summary: SessionSummary): boolean {
  return headlineKind(summary) === 'sighter' && Boolean(summary.by_kind.sighter?.shots);
}

function TotalsRows({ summary }: { summary: SessionSummary }) {
  return (
    <table className="summary-table">
      <thead>
        <tr>
          <th>{t('session.kind')}</th>
          <th>{t('session.shots')}</th>
          <th>{t('session.total')}</th>
          <th>{t('session.decimal')}</th>
          <th>{t('session.x')}</th>
        </tr>
      </thead>
      <tbody>
        {SUMMARY_KINDS.filter((kind) => summary.by_kind[kind]).map((kind) => {
          const totals = summary.by_kind[kind] as Totals;
          return (
            <tr key={kind} data-kind={kind}>
              <td>{KIND_LABELS[kind]}</td>
              <td>{totals.shots}</td>
              <td>{totals.total_int}</td>
              <td>{formatScore(totals.total_tenths)}</td>
              <td>{totals.inner_tens}</td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}

interface SummaryDialogProps {
  snapshot: Snapshot;
  /** The target list (`/api/v1/targets`) for the target names of the warnings. */
  targets?: { id: string; name: string }[];
  /** The shots in the statistics (FR-SES-005): valid shots only. */
  shots?: Shot[];
  /** The recorded metric rows of the session, or null while they load. */
  metrics?: MetricCollection | null;
  onClose: () => void;
  /** Absent when the role cannot discard (FR-NET-003). */
  onDiscard?: () => void;
}

/** End-of-session summary (FR-SES-004, docs/12 §7). */
export function SessionSummaryDialog({
  snapshot,
  targets = [],
  shots = [],
  metrics = null,
  onClose,
  onDiscard,
}: SummaryDialogProps) {
  const summary = snapshot.summary;
  const rejected = Object.entries(snapshot.rejections ?? {});
  const dialog = useRef<HTMLElement | null>(null);
  // NFR-USA-003: the summary takes and keeps the focus; Escape closes it.
  useDialogFocus(dialog, { onEscape: onClose });
  return (
    <div className="dialog-backdrop" role="presentation">
      <section
        ref={dialog}
        className="session-dialog session-summary-dialog"
        role="dialog"
        aria-label={t('session.endSessionSummary')}
      >
        <div className="dialog-heading">
          <div>
            <span className="eyebrow">{t('session.endSessionCaps')}</span>
            <h2>{snapshot.title}</h2>
          </div>
          <button
            type="button"
            className="close-button"
            onClick={onClose}
            aria-label={t('session.closeSummary')}
          >
            <X size={16} />
          </button>
        </div>
        {summary ? (
          <>
            {SUMMARY_KINDS.some((kind) => summary.by_kind[kind]) && <TotalsRows summary={summary} />}
            {onlySighters(summary) && <p className="dialog-hint">{t('session.onlySighters')}</p>}
            <dl className="summary-counts">
              <div>
                <dt>{t('session.activeTime')}</dt>
                <dd>{sessionClock(summary.active_us)}</dd>
              </div>
              <div>
                <dt>{t('session.paused')}</dt>
                <dd>{sessionClock(summary.paused_us)}</dd>
              </div>
              <div>
                <dt>{t('session.deletedShots')}</dt>
                <dd data-count="deleted">{summary.deleted_shots}</dd>
              </div>
              <div>
                <dt>{t('session.excludedShots')}</dt>
                <dd data-count="excluded">{summary.excluded_shots ?? 0}</dd>
              </div>
              <div>
                <dt>{t('session.outWindow')}</dt>
                <dd>{summary.out_of_window_shots}</dd>
              </div>
              <div>
                <dt>{t('session.discardedEpisodes')}</dt>
                <dd>{snapshot.episodes_discarded ?? 0}</dd>
              </div>
            </dl>
            {shots.length > 0 && (
              <SummaryStatistics
                shots={shots}
                metrics={metrics}
                phases={summary.phases}
                faces={snapshot.faces}
              />
            )}
            {shots.length === 0 && Boolean(snapshot.session_id) && (
              <EpisodeList sessionId={snapshot.session_id ?? ''} revision={snapshot.status} />
            )}
            <ConformityFlag summary={summary} />
            {Boolean(snapshot.warnings?.length) && (
              <ul className="dialog-hint" aria-label={t('warnings.label')}>
                {snapshot.warnings?.map((warning) => (
                  <li key={`${warning.code}|${warning.t_us}`} title={warning.message}>
                    {warningText(warning, targets)}
                  </li>
                ))}
              </ul>
            )}
            {rejected.length > 0 && (
              <p className="dialog-hint">
                {t('session.rejectedSounds', {
                  rejected: rejected.map(([reason, count]) => `${reasonLabel(reason)} ${count}`).join(', '),
                })}
              </p>
            )}
          </>
        ) : (
          <p className="dialog-hint">{t('session.noTotalsAvailable')}</p>
        )}
        <div className="dialog-actions">
          {snapshot.actions?.discard && onDiscard && (
            <button type="button" className="button button-danger" onClick={onDiscard}>
              <Trash2 size={15} /> {t('session.discardSession')}
            </button>
          )}
          <button type="button" className="button button-primary" onClick={onClose}>
            {t('session.keepSession')}
          </button>
        </div>
      </section>
    </div>
  );
}

interface DiscardToastProps {
  snapshot: Snapshot;
  /** Absent when the role cannot undo a discard (FR-NET-003). */
  onUndo?: () => void;
}

/** The 10 s undo toast of a confirmed discard (FR-SES-002/004). */
export function DiscardToast({ snapshot, onUndo }: DiscardToastProps) {
  const { discard_at_us: until, now_us: now = 0 } = snapshot;
  // The station does not send a `state` each second for a simulator session.
  const received = `${until}|${now}`;
  const [elapsedMs, setElapsedMs] = useStateOf(received, 0);
  useEffect(() => {
    const start = performance.now();
    const timer = window.setInterval(() => setElapsedMs(performance.now() - start), 250);
    return () => window.clearInterval(timer);
  }, [received, setElapsedMs]);
  const remaining = Math.max(0, Math.ceil(((until ?? now) - now) / 1_000_000 - elapsedMs / 1000));
  return (
    <div className="notice discard-toast" role="status" aria-label={t('session.sessionDiscarded')}>
      {t('session.sessionDiscardedDeleted')} {remaining} {t('session.s')}
      {onUndo && (
        <button type="button" className="button button-secondary" onClick={onUndo}>
          <RotateCcw size={14} /> {t('session.undoDiscard')}
        </button>
      )}
    </div>
  );
}

interface RejectedShotsProps {
  /** The sound log of the session, newest first (FR-NET-011: not the bounded `state` list). */
  events: Pick<SoundEvent, 'id' | 'accepted' | 'reason' | 'message' | 'promoted' | 'shot_id' | 'x_mm'>[];
  /** Absent when the role cannot promote (FR-NET-003). */
  onPromote?: (id: number) => void;
  /** Restores the shot of a `manual_reject` event. Absent when the role cannot restore. */
  onRestore?: (shotId: number) => void;
}

/**
 * The rejected shot decisions with their reasons (A10), Promote and Restore.
 * The newest one shows. The others are behind their number, so that a phase
 * without shots does not push the shot table off the screen (FR-LIVE-011).
 */
export function RejectedShots({ events, onPromote, onRestore }: RejectedShotsProps) {
  const [olderShown, setOlderShown] = useState(false);
  const [newest, ...older] = events.filter((event) => !event.accepted);
  if (!newest) return null;
  const row = (event: (typeof events)[number]) => {
    // docs/09 §5.3: one rule gives the action of a logged event.
    const action = soundEventAction(event);
    return (
      <li key={event.id} data-reason={event.reason ?? ''}>
        <span className="reason">{reasonLabel(event.reason)}</span> <span>{event.message}</span>{' '}
        {event.promoted ? (
          <span className="promoted">{t('session.promoted')}</span>
        ) : action === 'restore' && onRestore && event.shot_id !== null ? (
          <button
            type="button"
            className="text-action"
            aria-label={t('rejected.restoreLabel', { id: event.id })}
            onClick={() => event.shot_id !== null && onRestore(event.shot_id)}
          >
            {t('coach.sound.restore')}
          </button>
        ) : (
          action === 'promote' &&
          onPromote && (
            <button
              type="button"
              className="text-action"
              aria-label={t('session.promoteRejectedShot', { id: event.id })}
              onClick={() => onPromote(event.id)}
            >
              {t('session.promote')}
            </button>
          )
        )}
      </li>
    );
  };
  return (
    <section className="rejected-shots" aria-label={t('session.rejectedShots')}>
      <h3>{t('session.rejectedShots')}</h3>
      <ul>{row(newest)}</ul>
      {older.length > 0 && (
        <details onToggle={(event) => setOlderShown(event.currentTarget.open)}>
          <summary>{t('session.olderRejectedShots', { n: older.length })}</summary>
          {olderShown && <ul>{older.map(row)}</ul>}
        </details>
      )}
    </section>
  );
}
