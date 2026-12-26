import { afterEach, describe, expect, it, vi } from 'vitest';
import { readStored, storageAvailable, storedKeys, writeStored } from './browserStorage';
import { textCodec, readView, writeView, storedViewKeys, viewKey } from './viewSettings';

const denied = () => {
  throw new DOMException('denied', 'SecurityError');
};

afterEach(() => {
  vi.restoreAllMocks();
  for (const key of storedKeys()) writeStored(key, null);
});

describe('FR-UI-014 browser storage', () => {
  it('stores a value in localStorage', () => {
    writeStored('oosst.a', '1');
    expect(localStorage.getItem('oosst.a')).toBe('1');
    expect(readStored('oosst.a')).toBe('1');
    expect(storageAvailable()).toBe(true);
    expect(storedKeys()).toEqual(['oosst.a']);
  });

  it('keeps a value in the page when the browser blocks the storage', () => {
    vi.spyOn(window, 'localStorage', 'get').mockImplementation(denied);
    expect(storageAvailable()).toBe(false);
    expect(readStored('oosst.a')).toBeNull();
    writeStored('oosst.a', '2');
    expect(readStored('oosst.a')).toBe('2');
    writeView('ui', 'theme', textCodec, 'light');
    expect(readView('ui', 'theme', textCodec, 'dark')).toBe('light');
    expect(storedViewKeys()).toEqual([viewKey('ui', 'theme')]);
    writeStored('oosst.a', null);
    expect(readStored('oosst.a')).toBeNull();
    expect(storedKeys()).toEqual([viewKey('ui', 'theme')]);
  });

  it('shows the new value, not the stored one, when the storage is full', () => {
    writeStored('oosst.a', 'old');
    const full = vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
      throw new DOMException('full', 'QuotaExceededError');
    });
    writeStored('oosst.a', 'new');
    expect(readStored('oosst.a')).toBe('new');
    full.mockRestore();
    writeStored('oosst.a', 'later');
    expect(localStorage.getItem('oosst.a')).toBe('later');
    expect(readStored('oosst.a')).toBe('later');
  });
});
