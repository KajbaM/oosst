import type { ComponentProps } from 'react';
import { SessionList, SessionScope, type SessionListItem } from './HistoryLibrary';
import { t } from './i18n';

type ScopeProps = ComponentProps<typeof SessionScope>;
type ListProps = ComponentProps<typeof SessionList>;

/** The saved sessions with their filters, at the side of History (FR-HIST-001, FR-REP-001). */
export default function HistorySidebar({
  lockable,
  locked,
  browse,
  onBrowse,
  sessions,
  shown,
  selectedId,
  scope,
  onScope,
  filter,
  onFilter,
  shooterNames,
  disciplineNames,
  scoreMode,
  onOpen,
}: {
  /** A session runs, and the view can lock to it. */
  lockable: boolean;
  locked: boolean;
  browse: boolean;
  onBrowse: (on: boolean) => void;
  /** All sessions of the library. */
  sessions: SessionListItem[];
  /** The sessions that match the filters. */
  shown: SessionListItem[];
  selectedId: string | null;
  scope: ScopeProps['scope'];
  onScope: ScopeProps['onScope'];
  filter: string;
  onFilter: (text: string) => void;
  shooterNames: ReadonlyMap<string, string>;
  disciplineNames: ReadonlyMap<string, string>;
  scoreMode: ListProps['scoreMode'];
  onOpen: (id: string) => void;
}) {
  return (
    <aside className="history-library" aria-label={t('history.savedSessions')}>
      {lockable && (
        <div className="history-lock">
          {locked && (
            <p className="history-locked" role="status">
              {t('history.locked')}
            </p>
          )}
          <label className="history-browse">
            <input
              type="checkbox"
              role="switch"
              checked={browse}
              onChange={(event) => onBrowse(event.target.checked)}
            />
            {t('history.browse')}
          </label>
        </div>
      )}
      <SessionScope
        sessions={sessions}
        shown={shown.length}
        scope={scope}
        onScope={onScope}
        shooterNames={shooterNames}
        disciplineNames={disciplineNames}
      />
      <label className="history-filter">
        {t('history.filterSessions')}
        <input type="search" value={filter} onChange={(event) => onFilter(event.target.value)} />
      </label>
      {shown.length === 0 && (
        <p className="history-empty">
          {sessions.length ? t('history.noMatchingSessions') : t('history.noSavedSessionsYet')}
        </p>
      )}
      <SessionList
        sessions={shown}
        selectedId={selectedId}
        shooterNames={shooterNames}
        scoreMode={scoreMode}
        onOpen={onOpen}
      />
    </aside>
  );
}
