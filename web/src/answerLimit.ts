import { t } from './i18n';

/**
 * The longest wait for an answer. A station that lost its power gives none,
 * and without a limit the next read of a poll would never start.
 */
export const ANSWER_LIMIT_MS = 30_000;

/** Ends the requests of `read`, which use the signal, after `ANSWER_LIMIT_MS` (NFR-USA-009). */
export async function inTime<T>(read: (signal: AbortSignal) => Promise<T>): Promise<T> {
  const requests = new AbortController();
  const limit = window.setTimeout(() => requests.abort(new Error(t('station.noAnswer'))), ANSWER_LIMIT_MS);
  try {
    return await read(requests.signal);
  } finally {
    window.clearTimeout(limit);
  }
}
