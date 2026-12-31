import type { ComponentProps } from 'react';
import AnalysisGraphs from './AnalysisGraphs';
import AnalysisOptions from './AnalysisOptions';
import HoleDetection from './HoleDetection';
import { t } from './i18n';
import { tabListKeyDown } from './keyboard';
import { RejectedShots } from './SessionRuntime';
import SessionStats from './SessionStats';
import ShotTable from './ShotTable';
import type { SoundLogEvent } from './soundLog';
import type { Snapshot } from './types';
import ViewBoundary from './ViewBoundary';

export type ShotsTab = 'shots' | 'stats' | 'graphs';

/** The shots, the statistics and the graphs of the session at the side of the Live view. */
export default function LiveShotsSection({
  tab,
  onTab,
  snapshot,
  shotCount,
  metricsError,
  showDeleted,
  onShowDeleted,
  soundEvents,
  shotEdits,
  can,
  onCommand,
  shotTable,
  stats,
}: {
  tab: ShotsTab;
  onTab: (tab: ShotsTab) => void;
  snapshot: Snapshot;
  /** The number of shots without the deleted shots. */
  shotCount: number;
  /** The error of the last load of the metrics, else null. */
  metricsError: string | null;
  showDeleted: boolean;
  onShowDeleted: (on: boolean) => void;
  soundEvents: SoundLogEvent[];
  /** True when the session takes changes of its shots. */
  shotEdits: boolean;
  can: (name: string) => boolean;
  onCommand: (name: string, args?: Record<string, unknown>) => void;
  shotTable: ComponentProps<typeof ShotTable>;
  stats: ComponentProps<typeof SessionStats>;
}) {
  return (
    <section className="shots-section">
      <div
        className="side-tabs"
        role="tablist"
        aria-label={t('app.sessionPanels')}
        onKeyDown={tabListKeyDown}
      >
        <button
          role="tab"
          aria-selected={tab === 'shots'}
          className={tab === 'shots' ? 'side-tab active' : 'side-tab'}
          onClick={() => onTab('shots')}
        >
          {t('app.shots')} <span>{shotCount}</span>
        </button>
        <button
          role="tab"
          aria-selected={tab === 'stats'}
          className={tab === 'stats' ? 'side-tab active' : 'side-tab'}
          onClick={() => onTab('stats')}
        >
          {t('app.statistics')}
        </button>
        <button
          role="tab"
          aria-selected={tab === 'graphs'}
          className={tab === 'graphs' ? 'side-tab active' : 'side-tab'}
          onClick={() => onTab('graphs')}
        >
          {t('app.sessionGraphs')}
        </button>
      </div>
      {metricsError && (
        <div className="calibration-warning" role="status">
          {t('app.metricsUnavailable', { liveMetricsError: metricsError })}
        </div>
      )}
      <ViewBoundary key={tab}>
        <div className="side-tab-body">
          {tab === 'shots' ? (
            <>
              <label className="show-deleted">
                <input
                  type="checkbox"
                  checked={showDeleted}
                  onChange={(event) => onShowDeleted(event.target.checked)}
                />{' '}
                {t('app.showDeleted')}
              </label>
              <HoleDetection view={snapshot.hole_detection} shots={snapshot.shots} />
              <RejectedShots
                events={soundEvents}
                onPromote={
                  can('shot.promote') ? (id) => onCommand('shot.promote', { sound_event_id: id }) : undefined
                }
                onRestore={
                  shotEdits && can('shot.restore')
                    ? (shotId) => onCommand('shot.restore', { shot_id: shotId })
                    : undefined
                }
              />
              <ShotTable {...shotTable} />
            </>
          ) : tab === 'stats' ? (
            <SessionStats {...stats} />
          ) : (
            <>
              <AnalysisOptions />
              <AnalysisGraphs shots={stats.shots} />
            </>
          )}
        </div>
      </ViewBoundary>
    </section>
  );
}
