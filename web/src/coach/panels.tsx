import type { ComponentProps, ReactNode } from 'react';
import { Plus } from 'lucide-react';
import CompositeView from '../CompositeView';
import { t } from '../i18n';
import type LiveGraphs from '../LiveGraphs';
import SessionStats from '../SessionStats';
import ShotTable from '../ShotTable';
import TargetView from '../TargetView';
import type { Shot, Snapshot, Target } from '../types';
import type { PanelId } from './layout';
import { CameraPanel, GraphsPanel } from './mediaPanels';

/**
 * The data of the Coach panels. The App makes each component prop once
 * and gives the same props to the Live view, so a panel shows the same
 * values as the Live view (FR-COACH-001, A2).
 */
export interface CoachPanelContext {
  snapshot: Snapshot;
  /** The elapsed session time as `mm:ss`. */
  clock: string;
  target: Target | null;
  /** The shots of the statistics (no deleted or excluded shots). */
  countedShots: Shot[];
  targetView: ComponentProps<typeof TargetView>;
  shotTable: ComponentProps<typeof ShotTable>;
  stats: ComponentProps<typeof SessionStats>;
  /** The live graphs of the Live view, without the reference lines. */
  liveGraphs: ComponentProps<typeof LiveGraphs>;
  /** The selected camera and its capture rate (station `perf` channel). */
  camera: {
    deviceId: string | null;
    fps: number | null;
    /** Raw frame size of the camera, for the oriented preview. */
    frameSize: { width: number; height: number } | null;
  };
  showDeleted: boolean;
  onShowDeleted: (on: boolean) => void;
  /** The session controls of the Live view (`SessionControls`). */
  sessionControls: ReactNode;
  /** Absent when the role or the session state does not allow a new session. */
  onNewSession?: () => void;
}

function SessionPanel({ context }: { context: CoachPanelContext }) {
  const { snapshot } = context;
  return (
    <div className="coach-session">
      <p className="coach-session-line">
        <strong>{snapshot.session_id ? snapshot.title : t('coach.noSession')}</strong>
        <span className={`status-dot status-${snapshot.status}`}>{snapshot.status.toUpperCase()}</span>
        <span className="summary-clock">{context.clock}</span>
      </p>
      <div className="session-actions">
        {context.onNewSession && (
          <button className="button button-primary" onClick={context.onNewSession}>
            <Plus size={16} /> {t('coach.newSession')}
          </button>
        )}
        {context.sessionControls}
      </div>
    </div>
  );
}

function ShotsPanel({ context }: { context: CoachPanelContext }) {
  return (
    <>
      <label className="show-deleted">
        <input
          type="checkbox"
          checked={context.showDeleted}
          onChange={(event) => context.onShowDeleted(event.target.checked)}
        />{' '}
        {t('coach.showDeleted')}
      </label>
      <ShotTable {...context.shotTable} />
    </>
  );
}

/** The component of each registry panel (`layout.ts`). */
export const PANEL_VIEWS: Record<PanelId, (props: { context: CoachPanelContext }) => ReactNode> = {
  session: SessionPanel,
  target: ({ context }) => <TargetView {...context.targetView} />,
  composite: ({ context }) => <CompositeView shots={context.countedShots} target={context.target} />,
  shots: ShotsPanel,
  stats: ({ context }) => <SessionStats {...context.stats} />,
  camera: CameraPanel,
  graphs: GraphsPanel,
};
