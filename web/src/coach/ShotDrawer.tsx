import { useMemo, useRef } from 'react';
import { RotateCcw, Trash2, X } from 'lucide-react';
import AnalysisGraphs from '../AnalysisGraphs';
import { formatMetric, metricDefinitions, useAnalysisPreferences } from '../analysisPreferences';
import { t } from '../i18n';
import { notesByShot } from '../notes';
import { useRecordedRenderers, useRecordedShot } from '../recordedShot';
import { formatShotScore, useScoreMode } from '../scoreMode';
import { shotFace } from '../sessionFace';
import ShotKindSelect, { kindName } from '../ShotKindSelect';
import { shotLabel, shotTime } from '../shotNumbers';
import TargetView from '../TargetView';
import type { SeekRef } from '../useTraceReplay';
import type { Shot } from '../types';
import type { CoachPanelProps, ShotCommand } from './panels';
import { useStateOf } from '../useStateOf';
import { fixed } from '../decimalText';

/** The name of the shot in the drawer: the display label, or the record number while deleted. */
const drawerLabel = (shot: Shot) =>
  shot.status === 'deleted' ? String(shot.number) : shotLabel(shot, false);

/**
 * The shot detail drawer of the Coach view (FR-COACH-007, docs/13 §5.2).
 * It opens for the selected row of the shot table. It shows the recorded
 * trace on a target, the timeline lanes, all metrics and the notes of the
 * shot, with the History replay components. The station stores a live
 * session continuously, so the drawer reads the stored shot. The shot of
 * the session state gives the shown values, and each change of the shot
 * reads the stored shot again. Delete, Restore and the kind selector send
 * the session commands (A11). A role without a command sees no control.
 */
export default function ShotDrawer({ context, selection }: CoachPanelProps) {
  const { snapshot, target: sessionTarget, shotAccess: access } = context;
  const shot = snapshot.shots.find((item) => item.number === selection.shot);
  // After a target swap, a shot keeps the face that it was shot on.
  const target = useMemo(
    () => sessionTarget && shotFace(sessionTarget, snapshot.faces, shot),
    [sessionTarget, snapshot.faces, shot],
  );
  const [preferences] = useAnalysisPreferences();
  const [scoreMode] = useScoreMode();
  const subject = `${snapshot.session_id} ${selection.shot}`;
  const seekRef: SeekRef = useRef(null);
  const [error, setError] = useStateOf<string | null>(subject, null);
  // A rescore, a delete, a restore or a kind change reads the shot again.
  const revision = shot
    ? [shot.status, shot.kind, shot.x_mm, shot.y_mm, shot.score_tenths, shot.followthrough_complete].join('|')
    : '';
  const recorded = useRecordedShot({
    sessionId: shot ? snapshot.session_id : null,
    shotNumber: shot?.number ?? null,
    target,
    controlMs: preferences.control_ms,
    revision,
  });
  const renderers = useRecordedRenderers(recorded.model, target);
  const shownShots = useMemo(() => (shot && shot.status !== 'deleted' ? [shot] : []), [shot]);
  const notes = useMemo(
    () => (shot ? (notesByShot(context.notes).get(shot.number) ?? []) : []),
    [context.notes, shot],
  );
  if (!shot || !target) return null;

  const run = (name: ShotCommand, args: Record<string, unknown>) => {
    setError(null);
    context
      .onShotCommand(name, { shot_id: shot.id, ...args })
      .catch((reason: unknown) =>
        setError(
          t('coach.drawer.error', { message: reason instanceof Error ? reason.message : String(reason) }),
        ),
      );
  };
  const label = drawerLabel(shot);
  const name = t('shot.name', { label });
  const deleted = shot.status === 'deleted';
  const metrics = recorded.shot?.metrics;
  return (
    <aside className="shot-drawer" aria-label={t('coach.drawer.title', { shot: label })}>
      <header className="shot-drawer-heading">
        <h2>{t('coach.drawer.title', { shot: label })}</h2>
        <button
          type="button"
          className="button button-secondary icon-button"
          aria-label={t('coach.drawer.close')}
          title={t('coach.drawer.close')}
          onClick={() => selection.onSelect(null)}
        >
          <X size={15} />
        </button>
      </header>
      {error && (
        <div className="settings-warning" role="alert">
          {error}
        </div>
      )}
      <dl className="shot-drawer-facts">
        <div>
          <dt>{t('coach.drawer.score')}</dt>
          <dd data-field="score">{formatShotScore(shot, scoreMode)}</dd>
        </div>
        <div>
          <dt>{t('coach.drawer.time')}</dt>
          <dd data-field="time">{shotTime(shot.t_us)}</dd>
        </div>
        <div>
          <dt>{t('coach.drawer.position')}</dt>
          <dd data-field="position">
            {t('coach.drawer.positionValue', { x: fixed(shot.x_mm, 2), y: fixed(shot.y_mm, 2) })}
          </dd>
        </div>
        <div>
          <dt>{t('coach.drawer.status')}</dt>
          <dd data-field="status">{t(`shot.status.${shot.status ?? 'valid'}`)}</dd>
        </div>
        {!access.setKind && (
          <div>
            <dt>{t('shot.kind')}</dt>
            <dd data-field="kind">{kindName(shot.kind ?? 'practice')}</dd>
          </div>
        )}
      </dl>
      <div className="shot-drawer-actions">
        {access.setKind && (
          <ShotKindSelect
            value={shot.kind ?? 'practice'}
            onChange={(kind) => run('shot.set_kind', { kind })}
          />
        )}
        {deleted
          ? access.restore && (
              <button
                type="button"
                className="button button-secondary"
                onClick={() => run('shot.restore', {})}
              >
                <RotateCcw size={15} /> {t('shot.restore', { shot: name })}
              </button>
            )
          : access.delete && (
              <button
                type="button"
                className="button button-secondary"
                onClick={() => run('shot.delete', {})}
              >
                <Trash2 size={15} /> {t('shot.delete', { shot: name })}
              </button>
            )}
      </div>
      {recorded.error && (
        <p className="coach-empty" role="status">
          {t('coach.drawer.loadError', { message: recorded.error })}
        </p>
      )}
      {!recorded.shot && !recorded.error && <p className="coach-empty">{t('coach.drawer.loading')}</p>}
      {recorded.shot && recorded.shot.points.length === 0 && (
        <p className="coach-empty">{t('coach.drawer.noTrace')}</p>
      )}
      <div className="shot-drawer-target">
        <TargetView
          key={`${snapshot.session_id ?? ''}:${shot.number}`}
          target={target}
          trace={recorded.trace}
          recorded
          live={recorded.shot ? recorded.live : null}
          sighter={shot.kind === 'sighter'}
          selectedShotNumber={shot.number}
          shots={shownShots}
          phases={context.stats.phases}
          seekRef={seekRef}
          {...renderers}
        />
      </div>
      <AnalysisGraphs
        shots={context.countedShots}
        timeline={recorded.shot?.timeline}
        shift={recorded.shot?.shift}
        onSeek={(at_us) => seekRef.current?.(at_us)}
        onShot={selection.onSelect}
      />
      {metrics && (
        <dl className="analysis-stats" aria-label={t('coach.drawer.metrics')}>
          {metricDefinitions().map((metric) => (
            <div key={metric.key}>
              <dt>{metric.label}</dt>
              <dd>{formatMetric(metrics[metric.key], metric.unit)}</dd>
            </div>
          ))}
        </dl>
      )}
      <section className="shot-drawer-notes">
        <h3>{t('coach.drawer.notes')}</h3>
        {notes.length ? (
          <ul aria-label={t('coach.drawer.notes')}>
            {notes.map((text, index) => (
              <li key={index}>{text}</li>
            ))}
          </ul>
        ) : (
          <p className="coach-empty">{t('coach.drawer.noNotes')}</p>
        )}
      </section>
    </aside>
  );
}
