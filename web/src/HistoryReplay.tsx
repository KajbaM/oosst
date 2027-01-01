import type { ComponentProps } from 'react';
import { MousePointerClick, RotateCw, SkipBack, SkipForward } from 'lucide-react';
import type { SessionDetail } from './HistoryHeading';
import { t, tCount } from './i18n';
import OverlayControls from './OverlayControls';
import Recalibrate from './Recalibrate';
import type { ShotDetail } from './recordedShot';
import { formatTotal, type ScoreMode } from './scoreMode';
import ShotCorrection, { type CorrectionScope } from './ShotCorrection';
import ShotKindSelect from './ShotKindSelect';
import { recordLabel, shotLabel } from './shotNumbers';
import TargetView from './TargetView';
import type { AimPoint, Shot, ShotKind, Target } from './types';
import { useStateOf } from './useStateOf';
import type { TraceOverlays } from './useTraceOverlays';

/**
 * The target of History with the replay of a shot, the correction of the
 * shot and the recalibration of the session (FR-REP-002, FR-CAL-011, FR-CAL-014).
 */
export default function HistoryReplay({
  sessionId,
  detail,
  target,
  shotNumber,
  episodeShown,
  selectedShot,
  shot,
  counted,
  stored,
  correctable,
  canSetKind,
  canRecalibrate,
  scoreMode,
  delayed,
  overlay,
  view,
  viewKey,
  previousShot,
  nextShot,
  goToShot,
  onKind,
  onCorrect,
  onRecalibrated,
}: {
  sessionId: string;
  detail: SessionDetail;
  /** The face of the selected shot. */
  target: Target;
  shotNumber: number | null;
  /** The target shows a non-shot episode (FR-REP-005). */
  episodeShown: boolean;
  /** The selected shot, if it is not deleted. */
  selectedShot: Shot | undefined;
  /** The recorded data of the selected shot. */
  shot: ShotDetail | null;
  /** The shots that are not deleted. */
  counted: Shot[];
  /** The session ended, so the station can change its shots. */
  stored: boolean;
  correctable: boolean;
  canSetKind: boolean;
  canRecalibrate: boolean;
  scoreMode: ScoreMode;
  /** The shots of the last delay change (FR-PAR-014, A10). */
  delayed: { moved: number; skipped: number } | null;
  overlay: TraceOverlays;
  view: Omit<ComponentProps<typeof TargetView>, 'correction' | 'replayNavigation'>;
  /** A new key shows the complete trace again (FR-REP-002). */
  viewKey: string;
  previousShot: number | null;
  nextShot: number | null;
  goToShot: (number: number | null) => void;
  onKind: (shot: Shot, kind: ShotKind) => void;
  onCorrect: (point: AimPoint, scope: CorrectionScope) => Promise<void>;
  /** The station recalibrated the session, so the view must read it again. */
  onRecalibrated: () => void;
}) {
  // Shot correction of an ended session (FR-CAL-011): the true position.
  const [correctionPoint, setCorrectionPoint] = useStateOf<AimPoint | null>(
    `${sessionId}:${shotNumber}`,
    null,
  );
  // Recalibration of an ended session (FR-CAL-014): the open panel and the
  // number of shots that the last recalibration moved.
  const [recalibrating, setRecalibrating] = useStateOf(sessionId, false);
  const [recalibrated, setRecalibrated] = useStateOf<number | null>(sessionId, null);
  return (
    <div className="history-target-band">
      <div className="history-replay-heading">
        <h3>
          {shotNumber
            ? t('history.shotReplay', {
                recordLabel: recordLabel(detail.snapshot.shots, shotNumber, false),
              })
            : t(episodeShown ? 'history.episodeReplay' : 'history.sessionShotGroup')}
        </h3>
        {correctable && selectedShot && !correctionPoint && (
          <button
            className="button button-secondary"
            title={t('history.adjustShotHelp')}
            onClick={() => setCorrectionPoint({ x_mm: selectedShot.x_mm, y_mm: selectedShot.y_mm })}
          >
            <MousePointerClick size={15} /> {t('history.adjustShot')}
          </button>
        )}
        {selectedShot && stored && canSetKind && (
          <ShotKindSelect
            value={selectedShot.kind ?? 'practice'}
            onChange={(kind) => onKind(selectedShot, kind)}
          />
        )}
        {stored && !recalibrating && canRecalibrate && (
          <button
            className="button button-secondary"
            title={t('history.recalibrateHelp')}
            onClick={() => {
              setRecalibrated(null);
              setRecalibrating(true);
            }}
          >
            <RotateCw size={15} /> {t('history.recalibrate')}
          </button>
        )}
        <span>
          {shot?.shot.timing_approx
            ? t('history.approximateVTiming')
            : shot && !shot.complete
              ? t('history.recordingFollowThrough')
              : t('history.recordedData')}
        </span>
      </div>
      {delayed && (
        <div className="calibration-warning" role="status">
          {t('history.shotDelay.applied', delayed)}
        </div>
      )}
      {recalibrated !== null && (
        <div className="calibration-warning" role="status">
          {tCount('recalibrate.applied', recalibrated, {
            moved: recalibrated,
            total: formatTotal(detail.analysis, scoreMode),
          })}
        </div>
      )}
      {recalibrating && (
        <Recalibrate
          sessionId={sessionId}
          shotNumber={correctable && selectedShot ? selectedShot.number : null}
          shotLabel={correctable && selectedShot ? shotLabel(selectedShot, false) : null}
          profileId={detail.calibration_profile_id ?? null}
          rawDetections={detail.raw_detections ?? false}
          onCancel={() => setRecalibrating(false)}
          onApplied={(result) => {
            setRecalibrating(false);
            setRecalibrated(result.moved_shots.length);
            onRecalibrated();
          }}
        />
      )}
      {shot && shot.points.length === 0 && (
        <div className="history-empty">{t('history.noRecordedTraceAvailable')}</div>
      )}
      {correctionPoint && selectedShot && (
        <ShotCorrection
          target={target}
          shots={counted.slice(0, counted.indexOf(selectedShot) + 1)}
          inputMode={detail.snapshot.input_mode}
          point={correctionPoint}
          onPoint={setCorrectionPoint}
          onCancel={() => setCorrectionPoint(null)}
          stored={{
            laterShots: counted.length - counted.indexOf(selectedShot) - 1,
            submit: async (point, scope) => {
              await onCorrect(point, scope);
              setCorrectionPoint(null);
            },
          }}
        />
      )}
      <OverlayControls overlay={overlay} shots={detail.snapshot.shots} />
      <TargetView
        key={viewKey}
        correction={
          correctionPoint && selectedShot
            ? {
                shotNumber: selectedShot.number,
                point: correctionPoint,
                onPoint: setCorrectionPoint,
              }
            : null
        }
        {...view}
        replayNavigation={
          <span className="shot-navigation" role="group" aria-label={t('history.shotNavigation')}>
            <button
              className="button button-secondary icon-button"
              aria-label={t('history.previousShot')}
              title={t('history.previousShotHelp')}
              disabled={previousShot === null}
              onClick={() => goToShot(previousShot)}
            >
              <SkipBack size={15} />
            </button>
            <button
              className="button button-secondary icon-button"
              aria-label={t('history.nextShot')}
              title={t('history.nextShotHelp')}
              disabled={nextShot === null}
              onClick={() => goToShot(nextShot)}
            >
              <SkipForward size={15} />
            </button>
          </span>
        }
      />
    </div>
  );
}
