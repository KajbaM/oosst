import { act, createElement, useEffect } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { forgetDraft, useDraft } from './useDraft';

type Form = { name: string } | null;
let root: Root | null = null;
let shown: Form = null;
let change: (next: Form | ((current: Form) => Form)) => void = () => undefined;

function Probe() {
  const [value, setValue] = useDraft<Form>('form.edit', null);
  useEffect(() => {
    shown = value;
    change = setValue;
  }, [value, setValue]);
  return null;
}
const open = () => {
  root = createRoot(document.createElement('div'));
  act(() => root!.render(createElement(Probe)));
};
const close = () => act(() => root?.unmount());

beforeEach(() => {
  (globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;
  document.documentElement.dataset.coreVersion = '1.0.0';
});
afterEach(() => {
  close();
  vi.restoreAllMocks();
  forgetDraft('form');
  delete document.documentElement.dataset.coreVersion;
});

describe('FR-UI-015 drafts', () => {
  it('keeps the value when the form opens again', () => {
    open();
    expect(shown).toBeNull();
    act(() => change({ name: 'A' }));
    act(() => change((current) => ({ name: `${current?.name}n` })));
    close();
    open();
    expect(shown).toEqual({ name: 'An' });
  });

  it('deletes the draft at the start value, also after the view closed', () => {
    open();
    act(() => change({ name: 'A' }));
    close();
    // The answer of a save arrives after the user left the view.
    change(null);
    open();
    expect(shown).toBeNull();
    expect(sessionStorage.length).toBe(0);
  });

  it('ignores a draft of a different version and a damaged draft', () => {
    open();
    act(() => change({ name: 'A' }));
    close();
    document.documentElement.dataset.coreVersion = '1.0.1';
    open();
    expect(shown).toBeNull();
    close();
    sessionStorage.setItem('oosst.v1.draft.form.edit', '{');
    open();
    expect(shown).toBeNull();
  });

  it('keeps the draft in the page when the browser blocks the storage', () => {
    vi.spyOn(window, 'sessionStorage', 'get').mockImplementation(() => {
      throw new DOMException('denied', 'SecurityError');
    });
    open();
    act(() => change({ name: 'A' }));
    close();
    open();
    expect(shown).toEqual({ name: 'A' });
    forgetDraft('form');
    close();
    open();
    expect(shown).toBeNull();
  });
});
