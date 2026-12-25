import { RequestError, stationFetch } from './api';

/**
 * How long a file stays available after the click (ms). A browser can read
 * the file some time after the click, for example after its question to the
 * user on iPadOS. A file that is released before that does not download.
 */
export const KEEP_FILE_MS = 60_000;

/** Starts the download of a file. */
export function download(name: string, content: Blob) {
  const url = URL.createObjectURL(content);
  const link = document.createElement('a');
  link.href = url;
  link.download = name;
  link.click();
  window.setTimeout(() => URL.revokeObjectURL(url), KEEP_FILE_MS);
}

/**
 * Starts the download of a file of the station (FR-DATA-004). A refusal of
 * the station is an error for the caller, not a file with the error text.
 * Without `name`, the file has the name that the station gives it, else
 * `fallback`.
 */
export async function downloadFromStation(
  path: string,
  { name, fallback = '' }: { name?: string; fallback?: string },
) {
  const response = await stationFetch(path);
  if (!response.ok) throw new RequestError(await response.text());
  const given = /filename="([^"]+)"/.exec(response.headers.get('content-disposition') ?? '')?.[1];
  download(name ?? given ?? fallback, await response.blob());
}
