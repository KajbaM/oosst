import { t } from './i18n';

/**
 * The station refuses a larger document (NFR-SEC-003). Firefox and Safari
 * then show only a connection error, so the page checks the size first. A
 * test compares the value with `API_BODY_LIMIT` of the station.
 */
export const MAX_DOCUMENT_BYTES = 2 * 1024 * 1024;

/** The first bytes of a `.oosst` file: it is a SQLite database (docs/16 §7). */
const SESSION_FILE_START = 'SQLite format 3\0';

/** Reads `file`. A browser cannot read a file that is gone or only in a cloud. */
async function readable(file: Blob): Promise<string> {
  try {
    return await file.text();
  } catch {
    throw new Error(t('importFile.notReadable'));
  }
}

/**
 * The text of a JSON document that the user selected. A wrong large file,
 * for example a video, gives an error before the page reads it.
 */
export async function documentText(file: Blob): Promise<string> {
  if (file.size > MAX_DOCUMENT_BYTES)
    throw new Error(t('importFile.tooLarge', { limit: MAX_DOCUMENT_BYTES / 1024 / 1024 }));
  return readable(file);
}

/** Refuses a file that is not a session file, before the page sends it. */
export async function checkSessionFile(file: Blob): Promise<void> {
  const start = await readable(file.slice(0, SESSION_FILE_START.length));
  if (start !== SESSION_FILE_START) throw new Error(t('importFile.notSession'));
}
