import { hasMessage, t } from './i18n';

/** The text of a stored word; the word itself when the catalogue has no text for it. */
const text = (key: string, word: string) => (hasMessage(key) ? t(key) : word);

/** The text of a session status (FR-REP-013). */
export const statusText = (status: string) => text(`session.status.${status}`, status);

/** The text of the input source of a session (FR-REP-013). */
export const inputText = (input: string) => text(`session.input.${input}`, input);

/** The time of a session as `mm:ss`. */
export function sessionClock(elapsedUs: number): string {
  const totalSeconds = Math.floor(elapsedUs / 1_000_000);
  return `${String(Math.floor(totalSeconds / 60)).padStart(2, '0')}:${String(totalSeconds % 60).padStart(2, '0')}`;
}
