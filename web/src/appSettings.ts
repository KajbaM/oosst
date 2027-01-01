import { useEffect, useSyncExternalStore } from 'react';
import { requestJson } from './api';
import { defaultAt } from './settingsSchema';

/**
 * The effective station settings for the views (FR-SET-006, docs/14 §6).
 * One read of `GET /api/v1/settings/app`; the settings forms publish the
 * answer of each apply, and the status poll brings a change of another
 * browser. Before the read, a key has its schema default (A3).
 */

let settings: unknown = null;
let loading: Promise<void> | null = null;
/** Counts the published settings, so that a slow read does not replace a newer answer. */
let published = 0;
/** Counts the changes that only the poll found. */
let elsewhere = 0;
const listeners = new Set<() => void>();

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** Stores new effective settings and tells each view. */
export function publishAppSettings(value: unknown): void {
  settings = value;
  published += 1;
  for (const listener of listeners) listener();
}

/** Reads the settings once; a failed read keeps the schema defaults. */
export function loadAppSettings(): Promise<void> {
  loading ??= requestJson<{ settings: unknown }>('/api/v1/settings/app')
    .then((answer) => publishAppSettings(answer.settings))
    .catch(() => {
      loading = null;
    });
  return loading;
}

/** Reads the settings again, for example after an import of a settings file. */
export function reloadAppSettings(): Promise<void> {
  loading = null;
  return loadAppSettings();
}

/**
 * Reads the settings for the status poll. The views get the answer only when
 * it is different, and only when no apply gave newer settings after the start
 * of this read.
 */
export async function pollAppSettings<T>(signal?: AbortSignal): Promise<T> {
  const before = published;
  const answer = await requestJson<{ settings: T }>('/api/v1/settings/app', { signal });
  if (published === before && JSON.stringify(answer.settings) !== JSON.stringify(settings)) {
    if (settings !== null) elsewhere += 1;
    publishAppSettings(answer.settings);
  }
  return answer.settings;
}

/**
 * Counts the settings changes of other places, for example of another
 * browser. A form that reads the settings itself reads them again when the
 * number changes, so it does not show or send an old value.
 */
export function useSettingsRevision(): number {
  return useSyncExternalStore(subscribe, () => elsewhere);
}

/** The value at a dotted key of the settings, or `undefined`. */
export function valueAt(value: unknown, path: string): unknown {
  let node = value;
  for (const part of path.split('.')) {
    if (typeof node !== 'object' || node === null) return undefined;
    node = (node as Record<string, unknown>)[part];
  }
  return node;
}

/** The station value of `path`, or its schema default. */
export function appSetting<T>(path: string): T {
  const value = valueAt(settings, path);
  return value === undefined ? defaultAt<T>(path) : (value as T);
}

/** The settings document for a view, `null` before the read; updates after each apply. */
export function useAppSettings(): unknown {
  useEffect(() => {
    void loadAppSettings();
  }, []);
  return useSyncExternalStore(subscribe, () => settings);
}

/** The station value of `path` for a view; updates after each apply. */
export function useAppSetting<T>(path: string): T {
  useEffect(() => {
    void loadAppSettings();
  }, []);
  return useSyncExternalStore(subscribe, () => appSetting<T>(path));
}

/** Test helper: forget the stored settings. */
export function resetAppSettings(): void {
  settings = null;
  loading = null;
}
