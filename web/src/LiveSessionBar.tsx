import type { ComponentProps, ReactNode } from 'react';
import { CircleDot, Ellipsis, Monitor, MousePointerClick, Move, Plus } from 'lucide-react';
import { t } from './i18n';
import { sessionRuns } from './readiness';
import { formatTotal, type ScoreMode } from './scoreMode';
import ScoreModeSwitch from './ScoreModeSwitch';
import { headlineTotals } from './SessionRuntime';
import { sessionClock, statusText } from './sessionWords';
import SignalOutput from './SignalOutput';
import TimerBar from './TimerBar';
import type { Snapshot } from './types';

type SignalProps = ComponentProps<typeof SignalOutput>;

/** The bar at the top of the Live view: the session, its totals and its controls. */
export default function LiveSessionBar({
  snapshot,
  targetName,
  scoreMode,
  signalChoice,
  onSignalChoice,
  moreActions,
  onMoreActions,
  onNewSession,
  onAdjustLastShot,
  nudgeAvailable,
  nudgeOpen,
  onNudgeOpen,
  distanceMode,
  onDistanceMode,
  children,
}: {
  snapshot: Snapshot;
  targetName: string;
  scoreMode: ScoreMode;
  signalChoice: SignalProps['choice'];
  onSignalChoice: SignalProps['onChoice'];
  /** The controls that a phone hides at first (FR-UI-007). */
  moreActions: boolean;
  onMoreActions: (open: boolean) => void;
  /** Absent when the role or the session state does not allow a new session. */
  onNewSession?: () => void;
  /**
   * Absent when the role or the session does not allow a correction. Null
   * when there is no shot to correct yet, or the correction shows already:
   * the button is then disabled and keeps its place (FR-LIVE-006).
   */
  onAdjustLastShot?: (() => void) | null;
  nudgeAvailable: boolean;
  nudgeOpen: boolean;
  onNudgeOpen: (open: boolean) => void;
  distanceMode: boolean;
  onDistanceMode: (on: boolean) => void;
  /** The session controls (`SessionControls`). */
  children: ReactNode;
}) {
  // Totals come from the core (FR-SCO-005); the UI only formats them.
  const totals = headlineTotals(snapshot.summary, snapshot.shot_kind);
  const totalTenths = totals?.total_tenths ?? 0;
  const total = { total_tenths: totalTenths, total_int: totals?.total_int ?? 0 };
  const points = scoreMode === 'integer' ? total.total_int : totalTenths / 10;
  const average = totals?.shots ? (points / totals.shots).toFixed(1) : '—';
  return (
    <section className="session-bar">
      <div className="session-identity">
        <h1>{snapshot.session_id ? snapshot.title : t('app.readyWhenYou')}</h1>
        <div className="session-meta">
          <span>
            <CircleDot size={13} /> {targetName}
          </span>
          <span className={`status-dot status-${snapshot.status}`}>
            {statusText(snapshot.status).toUpperCase()}
          </span>
          {snapshot.preset_name && <span data-testid="preset-name">{snapshot.preset_name}</span>}
          <TimerBar />
          <SignalOutput
            choice={signalChoice}
            onChoice={onSignalChoice}
            active={
              Boolean(snapshot.session_id) && ['created', 'running', 'paused'].includes(snapshot.status)
            }
          />
          {snapshot.preview && sessionRuns(snapshot) && <span className="mode-flag">{t('app.preview')}</span>}
          {snapshot.shot_kind === 'sighter' && <span className="mode-flag">{t('app.sighters')}</span>}
        </div>
      </div>
      <dl className="session-summary" aria-label={t('app.sessionSummary')}>
        <div>
          <dt>{t('app.time')}</dt>
          <dd className="summary-clock">{sessionClock(snapshot.elapsed_us)}</dd>
        </div>
        <div>
          <dt>{t('app.shots')}</dt>
          <dd data-testid="summary-shots">{totals?.shots ?? 0}</dd>
        </div>
        <div>
          <dt>{t('app.total')}</dt>
          <dd data-testid="summary-total" data-total-tenths={totalTenths}>
            {formatTotal(total, scoreMode)}
            <small> / {formatTotal(total, scoreMode === 'integer' ? 'decimal' : 'integer')}</small>
          </dd>
        </div>
        <div>
          <dt>{t('app.average')}</dt>
          <dd className="summary-average">{average}</dd>
        </div>
      </dl>
      <div className="session-actions" data-more={moreActions}>
        {/* A phone shows only the main controls until the user opens the others. */}
        <button
          className="button button-secondary icon-button more-actions"
          aria-label={t('app.moreControls')}
          aria-expanded={moreActions}
          title={t('app.moreControls')}
          onClick={() => onMoreActions(!moreActions)}
        >
          <Ellipsis size={17} />
        </button>
        {onNewSession && (
          <button className="button button-primary" onClick={onNewSession}>
            <Plus size={16} /> {t('app.newSession')}
          </button>
        )}
        {onAdjustLastShot !== undefined && (
          <button
            className="button button-secondary secondary-action"
            title={t('app.moveLastShotWhere')}
            disabled={onAdjustLastShot === null}
            onClick={onAdjustLastShot ?? undefined}
          >
            <MousePointerClick size={16} /> {t('app.adjustLastShot')}
          </button>
        )}
        {nudgeAvailable && (
          <button
            className={
              nudgeOpen
                ? 'button button-secondary icon-button secondary-action active'
                : 'button button-secondary icon-button secondary-action'
            }
            aria-label={t('app.calibrationNudgePad')}
            aria-pressed={nudgeOpen}
            title={t('app.nudgeZeroK')}
            onClick={() => onNudgeOpen(!nudgeOpen)}
          >
            <Move size={16} />
          </button>
        )}
        <button
          className={
            distanceMode
              ? 'button button-secondary icon-button secondary-action active'
              : 'button button-secondary icon-button secondary-action'
          }
          aria-label={t('app.distanceMode')}
          data-setting-key="display.distance_mode"
          aria-pressed={distanceMode}
          title={t('app.distanceModeLargePrint')}
          onClick={() => onDistanceMode(!distanceMode)}
        >
          <Monitor size={16} />
        </button>
        <ScoreModeSwitch />
        {children}
      </div>
    </section>
  );
}
