import { useCallback, useEffect, useState } from 'react';

/**
 * Per-client view settings (FR-UI-002, docs/13 §1): every view preference
 * of this browser lives in localStorage under `oosst.v1.view.<view>.<key>`
 * and never reaches the station or other clients. All reads and writes go
 * through this module; the key catalogue is documented in docs/13 §1.1.
 *
 * Storage can be unavailable (private windows, blocked site data): reads
 * then return the default and writes only update the running page.
 */
export const VIEW_PREFIX = 'oosst.v1.view.';
const CHANGE_EVENT = 'oosst-view-setting';

/** The storage key; an empty `key` gives `oosst.v1.view.<view>` (for example `ui_mode`). */
export function viewKey(view: string, key: string): string {
  return key === '' ? `${VIEW_PREFIX}${view}` : `${VIEW_PREFIX}${view}.${key}`;
}

export function readRaw(view: string, key: string): string | null {
  try {
    return localStorage.getItem(viewKey(view, key));
  } catch {
    return null;
  }
}

export function writeRaw(view: string, key: string, value: string | null): void {
  const storageKey = viewKey(view, key);
  try {
    if (value === null) localStorage.removeItem(storageKey);
    else localStorage.setItem(storageKey, value);
  } catch {
    // Storage blocked: the change still applies to this page.
  }
  window.dispatchEvent(new CustomEvent(CHANGE_EVENT, { detail: storageKey }));
}

/** How a setting is stored: parsing returns `undefined` for invalid data. */
export interface ViewCodec<T> {
  parse: (raw: string) => T | undefined;
  serialize: (value: T) => string;
}

export const boolCodec: ViewCodec<boolean> = {
  parse: (raw) => (raw === 'true' ? true : raw === 'false' ? false : undefined),
  serialize: String,
};

/** Any text, for example an id. */
export const textCodec: ViewCodec<string> = { parse: (raw) => raw, serialize: (value) => value };

export function numberCodec(min: number, max: number, allowed?: number[]): ViewCodec<number> {
  return {
    parse: (raw) => {
      const value = Number(raw);
      if (raw === '' || !Number.isFinite(value) || value < min || value > max) return undefined;
      return allowed && !allowed.includes(value) ? undefined : value;
    },
    serialize: String,
  };
}

export function enumCodec<T extends string>(values: readonly T[]): ViewCodec<T> {
  return {
    parse: (raw) => ((values as readonly string[]).includes(raw) ? (raw as T) : undefined),
    serialize: (value) => value,
  };
}

/** JSON values checked by `valid` (arrays, objects). */
export function jsonCodec<T>(valid: (value: unknown) => value is T): ViewCodec<T> {
  return {
    parse: (raw) => {
      try {
        const value: unknown = JSON.parse(raw);
        return valid(value) ? value : undefined;
      } catch {
        return undefined;
      }
    },
    serialize: (value) => JSON.stringify(value),
  };
}

export function readView<T>(view: string, key: string, codec: ViewCodec<T>, fallback: T): T {
  const raw = readRaw(view, key);
  return raw === null ? fallback : (codec.parse(raw) ?? fallback);
}

export function writeView<T>(view: string, key: string, codec: ViewCodec<T>, value: T): void {
  writeRaw(view, key, codec.serialize(value));
}

/**
 * A view setting as React state, kept in sync between components and tabs
 * of this browser (custom event + `storage` event).
 */
export function useViewSetting<T>(
  view: string,
  key: string,
  codec: ViewCodec<T>,
  fallback: T,
): [T, (value: T) => void] {
  const [value, setValue] = useState(() => readView(view, key, codec, fallback));
  useEffect(() => {
    const storageKey = viewKey(view, key);
    const update = (event: Event) => {
      const changed = event instanceof StorageEvent ? event.key : (event as CustomEvent<string>).detail;
      if (changed === storageKey || changed === null) setValue(readView(view, key, codec, fallback));
    };
    window.addEventListener(CHANGE_EVENT, update);
    window.addEventListener('storage', update);
    return () => {
      window.removeEventListener(CHANGE_EVENT, update);
      window.removeEventListener('storage', update);
    };
    // The codec and fallback are fixed per call site.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [view, key]);
  const update = useCallback(
    (next: T) => {
      setValue(next);
      writeView(view, key, codec, next);
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [view, key],
  );
  return [value, update];
}

/** Every stored view setting of this browser (for the help overlay reset). */
export function storedViewKeys(): string[] {
  try {
    return Object.keys(localStorage).filter((key) => key.startsWith(VIEW_PREFIX));
  } catch {
    return [];
  }
}
