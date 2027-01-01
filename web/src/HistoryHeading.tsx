import { useState, type ReactNode } from 'react';
import { Crosshair, Pencil, Share2, Trash2 } from 'lucide-react';
import type { Control } from './access';
import type { FireKind } from './audioDetection';
import { ConformityFlag } from './Conformity';
import type { GroupAnalysis, SessionLane } from './HistoryLibrary';
import { draftValue } from './DraftNumber';
import { t } from './i18n';
import { conditionLines } from './sessionMeta';
import { inputText, statusText } from './sessionWords';
import { sessionFireKinds, storedShotDelay } from './shotDelays';
import { resultShots } from './shotNumbers';
import { laneLabel } from './stream';
import type { Snapshot, Target } from './types';

/** One stored session (`GET /api/v1/history/sessions/{id}`, docs/17 §4.3). */
export interface SessionDetail {
  snapshot: Snapshot;
  target: Target;
  analysis: GroupAnalysis;
  started_utc: string;
  updated_utc: string;
  lane?: SessionLane | null;
  /** The calibration profile of the session (docs/17 §4.3). */
  calibration_profile_id?: string | null;
  /** The session has raw detections for a recalibration (FR-CAL-014). */
  raw_detections?: boolean;
  /** The shot delay of each fire kind, µs: the station gives the one that the session used. */
  shot_delays_us?: { dry: number; live: number };
  timing: {
    duration_s: number;
    average_interval_s: number | null;
    interval_sd_s: number | null;
    interval_stability_pct: number | null;
    intervals_s: number[];
  };
}
/** The shot delay of one fire kind of a stored session (FR-PAR-014). */
function ShotDelayControl({
  kind,
  value,
  onApply,
}: {
  kind: FireKind;
  value: number;
  onApply: (value: number) => void;
}) {
  const [text, setText] = useState(String(value));
  // An empty field is not the delay 0.
  const parsed = draftValue(text, -20_000, 20_000);
  const valid = parsed !== null && Number.isInteger(parsed) && parsed !== value;
  return (
    <span className="shot-delay-control control-bar">
      <label className="inline-field">
        {t(`history.shotDelay.${kind}`)}
        <input
          type="number"
          min={-20000}
          max={20000}
          step={100}
          value={text}
          onChange={(event) => setText(event.target.value)}
        />
      </label>
      <button className="button button-secondary" disabled={!valid} onClick={() => valid && onApply(parsed)}>
        {t('history.applyShotDelay')}
      </button>
    </span>
  );
}

/** The shooter, notes, tags and conditions of a stored session (FR-SES-008, FR-SES-013). */
function SessionMetaList({ snapshot, shooter }: { snapshot: Snapshot; shooter: string | null | undefined }) {
  const conditions = conditionLines(snapshot.conditions);
  if (!shooter && !snapshot.notes && !snapshot.tags?.length && !conditions.length) return null;
  return (
    <ul className="history-meta" aria-label={t('history.details')}>
      {shooter && (
        <li>
          <strong>{t('history.shooter')}</strong> {shooter}
        </li>
      )}
      {snapshot.notes && (
        <li>
          <strong>{t('history.notes')}</strong> {snapshot.notes}
        </li>
      )}
      {snapshot.tags?.length ? (
        <li>
          <strong>{t('history.tags')}</strong> {snapshot.tags.join(', ')}
        </li>
      ) : null}
      {conditions.length ? (
        <li>
          <strong>{t('history.conditions')}</strong> {conditions.join(' · ')}
        </li>
      ) : null}
    </ul>
  );
}

/**
 * The heading of the open session of History: its title and details, and the
 * actions for the complete session. `children` are more actions.
 */
export default function HistoryHeading({
  detail,
  shooterNames,
  controls,
  stored,
  groupShown,
  onShare,
  onEdit,
  onDelete,
  onGroup,
  onShotDelay,
  children,
}: {
  detail: SessionDetail;
  shooterNames: ReadonlyMap<string, string>;
  /** The controls that the role can use (FR-NET-003). */
  controls: Pick<Record<Control, boolean>, 'historyDelete' | 'historyDetails' | 'historyShotDelay'>;
  /** The session is ended or recovered. */
  stored: boolean;
  /** The target shows the group of all shots. */
  groupShown: boolean;
  onShare: () => void;
  onEdit: () => void;
  onDelete: () => void;
  onGroup: () => void;
  onShotDelay: (value: number, kind: FireKind) => void;
  children: ReactNode;
}) {
  const { snapshot } = detail;
  return (
    <header className="history-session-heading">
      <div>
        <span className="eyebrow">
          {inputText(snapshot.input_mode).toUpperCase()} · {statusText(snapshot.status).toUpperCase()}
        </span>
        <div className="history-session-title">
          <h2>{snapshot.title}</h2>
          {resultShots(snapshot.shots).length > 0 && (
            <button className="button button-secondary" onClick={onShare}>
              <Share2 size={15} /> {t('share.open')}
            </button>
          )}
          {controls.historyDetails && stored && (
            <button className="button button-secondary" onClick={onEdit}>
              <Pencil size={15} /> {t('history.editDetails')}
            </button>
          )}
        </div>
        <p>
          {new Date(detail.started_utc).toLocaleString()} · {(snapshot.elapsed_us / 60_000_000).toFixed(1)}{' '}
          {t('history.min')} {detail.target.name}
          {detail.lane && <> · {laneLabel(detail.lane)}</>}
        </p>
        {snapshot.summary && <ConformityFlag summary={snapshot.summary} />}
        <SessionMetaList
          snapshot={snapshot}
          shooter={shooterNames.get(snapshot.shooter_id ?? '') ?? snapshot.shooter_name}
        />
      </div>
      <div className="history-session-actions control-bar">
        <button className="button button-secondary" aria-pressed={groupShown} onClick={onGroup}>
          <Crosshair size={15} /> {t('history.shotGroup')}
        </button>
        {controls.historyShotDelay &&
          stored &&
          sessionFireKinds(snapshot.shots).map((kind) => (
            <ShotDelayControl
              key={`${snapshot.session_id}:${kind}:${storedShotDelay(detail, kind)}`}
              kind={kind}
              value={storedShotDelay(detail, kind)}
              onApply={(value) => onShotDelay(value, kind)}
            />
          ))}
        {children}
        {controls.historyDelete && (
          <button
            className="button button-secondary"
            title={t('history.deleteSessionHelp')}
            onClick={onDelete}
          >
            <Trash2 size={15} /> {t('history.deleteSession')}
          </button>
        )}
      </div>
    </header>
  );
}
