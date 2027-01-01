import type { ComponentProps, ReactNode } from 'react';
import { Plus } from 'lucide-react';
import CompositeView from '../CompositeView';
import { t } from '../i18n';
import { statusText } from '../sessionWords';
import { shotsOnFace } from '../sessionFace';
import SensorValues from '../sensors/SensorValues';
import SessionStats from '../SessionStats';
import ShotTable from '../ShotTable';
import TimerBar from '../TimerBar';
import LiveTargetView, { type LiveTargetProps } from '../LiveTargetView';
import type { Annotation } from '../notes';
import type { SoundLogEvent } from '../soundLog';
import type { Shot, Snapshot, Target } from '../types';
import CalibrationPanel from './CalibrationPanel';
import type { PanelId } from './layout';
import { CameraPanel, GraphsPanel } from './mediaPanels';
import NotesPanel from './NotesPanel';
import SoundLogPanel from './SoundLogPanel';
import WhatIfPanel from './WhatIfPanel';

export type NoteCommand = 'annotation.add' | 'annotation.edit' | 'annotation.delete';
export type SoundCommand = 'shot.promote' | 'shot.delete' | 'shot.restore';
export type ShotCommand = 'shot.delete' | 'shot.restore' | 'shot.set_kind';
export type CalibrationCommand = 'calib.mpi_zero';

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
  targetView: LiveTargetProps;
  shotTable: ComponentProps<typeof ShotTable>;
  stats: ComponentProps<typeof SessionStats>;
  /** The live graphs of the Live view, without the reference lines. */
  liveGraphs: { controlMs: number };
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
  /** The notes of the session in the order of creation (FR-COACH-005). */
  notes: Annotation[];
  /** The error of the last notes load, else null. */
  notesError: string | null;
  /** The annotation commands that the role of this client can run. */
  noteAccess: { add: boolean; edit: boolean; delete: boolean };
  /** Sends an annotation command to the session actor. Gives the ack result. */
  onNoteCommand: (name: NoteCommand, args: Record<string, unknown>) => Promise<unknown>;
  /** The sound events of the session, newest first (FR-COACH-006). */
  soundEvents: SoundLogEvent[];
  /** Audio snippets of the session that the station did not store (A10). */
  soundSnippets: { capped: number; dropped: number };
  /** The sound event actions that the role of this client can run. */
  soundAccess: { promote: boolean; reject: boolean; restore: boolean };
  /** Sends a shot command to the session actor. Gives the ack result. */
  onSoundCommand: (name: SoundCommand, args: Record<string, unknown>) => Promise<unknown>;
  /** True when the role of this client can run the what-if and change the settings (FR-SHOT-012). */
  whatIfAccess: boolean;
  /** The shot commands of the shot drawer that the role of this client can run (FR-COACH-007). */
  shotAccess: { delete: boolean; restore: boolean; setKind: boolean };
  /** Sends a shot command of the shot drawer to the session actor. Gives the ack result. */
  onShotCommand: (name: ShotCommand, args: Record<string, unknown>) => Promise<unknown>;
  /** The calibration controls that the role of this client can use (FR-COACH-008). */
  calibrationAccess: { nudge: boolean; lastShot: boolean; mpiZero: boolean };
  /** Sends a calibration command to the session actor. Gives the ack result. */
  onCalibrationCommand: (name: CalibrationCommand, args: Record<string, unknown>) => Promise<unknown>;
  /** Gives the session of a REST reply to the App, as the Live view does. */
  onSnapshot: (snapshot: Snapshot) => void;
}

/**
 * The selected shot of the Coach view, by record number. The shot table
 * sets it, the notes panel writes a note on it (FR-COACH-005), and the
 * shot drawer shows it (FR-COACH-007).
 */
export interface ShotSelection {
  shot: number | null;
  onSelect: (number: number | null) => void;
}

export interface CoachPanelProps {
  context: CoachPanelContext;
  selection: ShotSelection;
}

function SessionPanel({ context }: CoachPanelProps) {
  const { snapshot } = context;
  return (
    <div className="coach-session">
      <div className="coach-session-line">
        <strong>{snapshot.session_id ? snapshot.title : t('coach.noSession')}</strong>
        <span className={`status-dot status-${snapshot.status}`}>
          {statusText(snapshot.status).toUpperCase()}
        </span>
        <span className="summary-clock">{context.clock}</span>
        <TimerBar />
      </div>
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

function ShotsPanel({ context, selection }: CoachPanelProps) {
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
      <ShotTable {...context.shotTable} selected={selection.shot} onSelect={selection.onSelect} />
    </>
  );
}

/** The component of each registry panel (`layout.ts`). */
export const PANEL_VIEWS: Record<PanelId, (props: CoachPanelProps) => ReactNode> = {
  session: SessionPanel,
  target: ({ context }) => <LiveTargetView key={context.snapshot.session_id ?? ''} {...context.targetView} />,
  composite: ({ context }) => (
    <CompositeView
      key={context.snapshot.session_id ?? ''}
      shots={shotsOnFace(context.countedShots, context.snapshot.faces, context.snapshot.target_id)}
      phases={context.stats.phases}
      target={context.target}
    />
  ),
  shots: ShotsPanel,
  stats: ({ context }) => <SessionStats {...context.stats} />,
  camera: CameraPanel,
  graphs: GraphsPanel,
  notes: NotesPanel,
  sound: SoundLogPanel,
  whatif: WhatIfPanel,
  calibration: CalibrationPanel,
  sensors: () => <SensorValues />,
};
