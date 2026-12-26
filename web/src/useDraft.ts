import { useCallback, useRef, useState } from 'react';

/**
 * Drafts of forms (FR-UI-015). A form that is open and not saved keeps its
 * text when the user opens a different view, presses Back or loads the page
 * again. The drafts are in the `sessionStorage` of this tab, so the browser
 * deletes them when the tab closes. When the browser blocks the storage,
 * the draft stays until the page loads again.
 */
const PREFIX = 'oosst.v1.draft.';
const memory = new Map<string, string>();

/** A draft of a different OOSST version can have a different form, so it does not count. */
const version = () => document.documentElement.dataset.coreVersion ?? '';

function read(name: string): string | undefined {
  const held = memory.get(name);
  if (held !== undefined) return held;
  try {
    const stored: unknown = JSON.parse(window.sessionStorage.getItem(PREFIX + name) ?? 'null');
    if (!Array.isArray(stored) || stored[0] !== version() || typeof stored[1] !== 'string') return undefined;
    return stored[1];
  } catch {
    return undefined;
  }
}

function write(name: string, json: string): void {
  try {
    window.sessionStorage.setItem(PREFIX + name, JSON.stringify([version(), json]));
    memory.delete(name);
  } catch {
    memory.set(name, json);
  }
}

/** Deletes the draft `name` and each draft whose name starts with `name.`. */
export function forgetDraft(name: string): void {
  const matches = (item: string) => item === name || item.startsWith(`${name}.`);
  for (const item of [...memory.keys()]) if (matches(item)) memory.delete(item);
  try {
    for (const key of Object.keys(window.sessionStorage))
      if (key.startsWith(PREFIX) && matches(key.slice(PREFIX.length))) window.sessionStorage.removeItem(key);
  } catch {
    // Storage blocked: the memory has all drafts.
  }
}

/**
 * `useState` for a JSON value that is a draft. `initial` is the value
 * without a change by the user. A value that is equal to it is no draft.
 */
export function useDraft<T>(name: string, initial: T): [T, (next: T | ((current: T) => T)) => void] {
  const [value, setValue] = useState<T>(() => {
    const kept = read(name);
    return kept === undefined ? initial : (JSON.parse(kept) as T);
  });
  const latest = useRef(value);
  const start = useRef(initial);
  // The draft changes here and not in an effect: a save can end after the
  // user left the view, and then no effect runs.
  const update = useCallback(
    (next: T | ((current: T) => T)) => {
      latest.current = next instanceof Function ? next(latest.current) : next;
      const json = JSON.stringify(latest.current);
      if (json === JSON.stringify(start.current)) forgetDraft(name);
      else write(name, json);
      setValue(latest.current);
    },
    [name],
  );
  return [value, update];
}
