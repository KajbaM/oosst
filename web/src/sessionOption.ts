import { t } from './i18n';

/** A saved session of a list of sessions, for example "Compare with". */
export interface SessionChoice {
  id: string;
  title: string;
  /** ISO-8601 UTC start time of the session. */
  started_utc: string;
}

// One formatter for all sessions: a new one for each session is slow.
const startTime = new Intl.DateTimeFormat([], { dateStyle: 'short', timeStyle: 'short' });

/**
 * The text of a session in a list: the title and the local start time. Many
 * sessions have the same title, because the New session dialog keeps the
 * last one (FR-HIST-007).
 */
export function sessionOption({ title, started_utc }: SessionChoice): string {
  const start = new Date(started_utc);
  if (Number.isNaN(start.getTime())) return title;
  return t('history.sessionOption', { title, started: startTime.format(start) });
}
