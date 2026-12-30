import { memo, useMemo } from 'react';
import { matchesScope, matchesSearch, scopeOptions, type HistoryScope } from './historyScope';
import { t } from './i18n';
import { formatTotal, type ScoreMode } from './scoreMode';
import { inputText, statusText } from './sessionWords';
import { laneLabel } from './stream';

/**
 * The saved sessions in the sidebar of History (FR-REP-001, FR-HIST-001,
 * docs/13 §6): the scope filters and the list.
 */

/** The group analysis of the result shots (docs/11 §4). */
export interface GroupAnalysis {
  r50_mm: number | null;
  sd_x_mm: number | null;
  sd_y_mm: number | null;
  sd_radial_mm: number | null;
  score_sd_tenths: number | null;
  shots: number;
  total_int: number;
  total_tenths: number;
  average_tenths: number | null;
  inner_tens: number;
  mpi_x_mm: number | null;
  mpi_y_mm: number | null;
  extreme_spread_mm: number | null;
  mean_radius_mm: number | null;
  series_tenths: number[];
}

/** One session of `GET /api/v1/history/sessions` (docs/17 §4.5). */
export interface SessionListItem {
  id: string;
  title: string;
  target_id: string;
  /** The name of the stored target (FR-REP-013); null when its data cannot be read. */
  target_name?: string | null;
  input_mode: string;
  status: string;
  elapsed_us: number;
  started_utc: string;
  updated_utc: string;
  analysis: GroupAnalysis;
  /** The lane of the session start (FR-PAR-019); null without a settings snapshot. */
  lane?: SessionLane | null;
  /** Session metadata (FR-SES-008). */
  notes?: string;
  tags?: string[];
  conditions?: Record<string, string>;
  /** Shooter, discipline and session mode of the scope filters (FR-REP-001, FR-HIST-001). */
  shooter_id?: string | null;
  discipline_id?: string | null;
  preset_id?: string | null;
  preset_name?: string | null;
}
/** The lane name and number of a stored session (docs/16 §4.3). */
export interface SessionLane {
  name: string | null;
  number: number | null;
}

type Names = ReadonlyMap<string, string>;

/** The sessions that pass the scope filters and the search. */
export function shownSessions(
  sessions: readonly SessionListItem[],
  scope: HistoryScope,
  filter: string,
  shooterNames: Names,
  disciplineNames: Names,
): SessionListItem[] {
  return sessions.filter(
    (session) =>
      matchesScope(session, scope) &&
      matchesSearch(filter, [
        session.title,
        session.target_id,
        session.target_name,
        inputText(session.input_mode),
        statusText(session.status),
        session.notes,
        ...(session.tags ?? []),
        session.lane && laneLabel(session.lane),
        session.shooter_id && shooterNames.get(session.shooter_id),
        session.discipline_id && disciplineNames.get(session.discipline_id),
        session.preset_name,
      ]),
  );
}

/** The scope filters with the number of the shown sessions. */
export function SessionScope({
  sessions,
  shown,
  scope,
  onScope,
  shooterNames,
  disciplineNames,
}: {
  sessions: readonly SessionListItem[];
  /** The number of the sessions that the list shows. */
  shown: number;
  scope: HistoryScope;
  onScope: (scope: HistoryScope) => void;
  shooterNames: Names;
  disciplineNames: Names;
}) {
  const options = useMemo(
    () => scopeOptions(sessions, disciplineNames, shooterNames, scope),
    [sessions, disciplineNames, shooterNames, scope],
  );
  return (
    <fieldset className="history-scope">
      <legend>{t('history.scope.title')}</legend>
      <label>
        {t('history.scope.shooter')}
        <select
          aria-label={t('history.scope.shooter')}
          value={scope.shooter ?? ''}
          onChange={(event) => onScope({ ...scope, shooter: event.target.value })}
        >
          <option value="">{t('history.scope.allShooters')}</option>
          {options.shooters.map((option) => (
            <option key={option.id} value={option.id}>
              {option.label}
            </option>
          ))}
        </select>
      </label>
      <label>
        {t('history.scope.discipline')}
        <select
          aria-label={t('history.scope.discipline')}
          value={scope.discipline}
          onChange={(event) => onScope({ ...scope, discipline: event.target.value })}
        >
          <option value="">{t('history.scope.allDisciplines')}</option>
          {options.disciplines.map((option) => (
            <option key={option.id} value={option.id}>
              {option.label}
            </option>
          ))}
        </select>
      </label>
      <label>
        {t('history.scope.mode')}
        <select
          aria-label={t('history.scope.mode')}
          value={scope.mode}
          onChange={(event) => onScope({ ...scope, mode: event.target.value })}
        >
          <option value="">{t('history.scope.allModes')}</option>
          {options.modes.map((option) => (
            <option key={option.id} value={option.id}>
              {option.label}
            </option>
          ))}
        </select>
      </label>
      <label>
        {t('history.scope.from')}
        <input
          type="date"
          value={scope.from}
          max={scope.to || undefined}
          onChange={(event) => onScope({ ...scope, from: event.target.value })}
        />
      </label>
      <label>
        {t('history.scope.to')}
        <input
          type="date"
          value={scope.to}
          min={scope.from || undefined}
          onChange={(event) => onScope({ ...scope, to: event.target.value })}
        />
      </label>
      <small className="history-scope-count">
        {t('history.scope.count', { shown, total: sessions.length })}
      </small>
    </fieldset>
  );
}

/** One session of the list. It draws again only after a change of its own values. */
const SessionRow = memo(function SessionRow({
  session,
  selected,
  shooter,
  scoreMode,
  onOpen,
}: {
  session: SessionListItem;
  selected: boolean;
  shooter: string | undefined;
  scoreMode: ScoreMode;
  onOpen: (id: string) => void;
}) {
  return (
    <li>
      <button
        className={selected ? 'history-session selected' : 'history-session'}
        aria-pressed={selected}
        onClick={() => onOpen(session.id)}
      >
        <strong>{session.title}</strong>
        {shooter && <span>{shooter}</span>}
        <time>{new Date(session.started_utc).toLocaleString()}</time>
        <span>
          {t(session.analysis.shots === 1 ? 'history.sessionLineOne' : 'history.sessionLine', {
            shots: session.analysis.shots,
            score: formatTotal(session.analysis, scoreMode),
            status: statusText(session.status),
          })}
        </span>
        <small>
          {session.target_name ?? session.target_id.split('_').join(' ')} · {inputText(session.input_mode)}
          {session.lane && <> · {laneLabel(session.lane)}</>}
        </small>
        {session.tags?.length ? <small className="history-tags">{session.tags.join(', ')}</small> : null}
      </button>
    </li>
  );
});

/** The list of the saved sessions, the newest first. */
export const SessionList = memo(function SessionList({
  sessions,
  selectedId,
  shooterNames,
  scoreMode,
  onOpen,
}: {
  sessions: readonly SessionListItem[];
  selectedId: string | null;
  shooterNames: Names;
  scoreMode: ScoreMode;
  /** The same function for each render; a new one draws all rows again. */
  onOpen: (id: string) => void;
}) {
  return (
    <ul>
      {sessions.map((session) => (
        <SessionRow
          key={session.id}
          session={session}
          selected={session.id === selectedId}
          shooter={session.shooter_id ? shooterNames.get(session.shooter_id) : undefined}
          scoreMode={scoreMode}
          onOpen={onOpen}
        />
      ))}
    </ul>
  );
});
