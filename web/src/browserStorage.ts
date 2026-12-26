/**
 * The storage of this browser (FR-UI-014). A browser can refuse
 * `localStorage`, for example when the user blocks site data or when the
 * storage is full. The value then stays in the memory of the page, so a
 * change has an effect until the page loads again.
 */
const memory = new Map<string, string | null>();

export function readStored(key: string): string | null {
  const held = memory.get(key);
  if (held !== undefined) return held;
  try {
    return window.localStorage.getItem(key);
  } catch {
    return null;
  }
}

/** Stores `value`; `null` removes the key. */
export function writeStored(key: string, value: string | null): void {
  try {
    if (value === null) window.localStorage.removeItem(key);
    else window.localStorage.setItem(key, value);
    memory.delete(key);
  } catch {
    memory.set(key, value);
  }
}

/** All keys that have a value. */
export function storedKeys(): string[] {
  const keys = new Set<string>();
  try {
    for (const key of Object.keys(window.localStorage)) keys.add(key);
  } catch {
    // Storage blocked: only the values of this page exist.
  }
  for (const [key, value] of memory) {
    if (value === null) keys.delete(key);
    else keys.add(key);
  }
  return [...keys];
}

/** Whether this browser keeps a value after the page loads again. */
export function storageAvailable(): boolean {
  const probe = 'oosst.v1.storage_probe';
  try {
    window.localStorage.setItem(probe, '1');
    window.localStorage.removeItem(probe);
    return true;
  } catch {
    return false;
  }
}
