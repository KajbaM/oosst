import { hasMessage, t } from './i18n';

/** The text of a stored word; the word itself when the catalogue has no text for it. */
const text = (key: string, word: string) => (hasMessage(key) ? t(key) : word);

/** The text of a session status (FR-REP-013). */
export const statusText = (status: string) => text(`session.status.${status}`, status);

/** The text of the input source of a session (FR-REP-013). */
export const inputText = (input: string) => text(`session.input.${input}`, input);
