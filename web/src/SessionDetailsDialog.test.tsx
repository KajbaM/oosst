import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import SessionDetailsDialog, { changedFields } from './SessionDetailsDialog';
import type { Snapshot } from './types';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

const snapshot = {
  session_id: 's1',
  title: 'Morning',
  shooter_id: 'ana',
  shooter_name: 'Ana',
  notes: 'Calm air',
  tags: ['club'],
  conditions: { location: 'Range 2' },
} as unknown as Snapshot;

const SHOOTERS = [
  { id: 'ana', name: 'Ana', archived: true },
  { id: 'bor', name: 'Bor', archived: false },
  { id: 'old', name: 'Old', archived: true },
];

/** The bodies of the PATCH requests. The station answers with `status`. */
function station(status = 200): unknown[] {
  const sent: unknown[] = [];
  vi.stubGlobal(
    'fetch',
    vi.fn(async (_path: string, init?: RequestInit) => {
      if (init?.method !== 'PATCH') return Response.json({ shooters: SHOOTERS });
      sent.push(JSON.parse(String(init.body)));
      return status === 200
        ? Response.json({})
        : Response.json({ error: { code: 'invalid_args', message: 'The title is too long' } }, { status });
    }),
  );
  return sent;
}

describe('FR-SES-013 details of a stored session', () => {
  let container: HTMLDivElement;
  let root: Root;
  const onSaved = vi.fn();
  const onCancel = vi.fn();

  beforeEach(() => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    container = document.createElement('div');
    document.body.append(container);
    root = createRoot(container);
  });

  afterEach(() => {
    act(() => root.unmount());
    container.remove();
    vi.unstubAllGlobals();
    vi.clearAllMocks();
  });

  const open = () =>
    act(async () => {
      root.render(<SessionDetailsDialog snapshot={snapshot} onSaved={onSaved} onCancel={onCancel} />);
    });
  const shooter = () => container.querySelector('select')!;
  const title = () => container.querySelector('input')!;
  function change(field: HTMLSelectElement | HTMLInputElement, value: string) {
    const prototype = field instanceof HTMLSelectElement ? HTMLSelectElement : HTMLInputElement;
    Object.getOwnPropertyDescriptor(prototype.prototype, 'value')!.set!.call(field, value);
    act(() => void field.dispatchEvent(new Event('input', { bubbles: true })));
    act(() => void field.dispatchEvent(new Event('change', { bubbles: true })));
  }
  const save = () => act(async () => container.querySelector('form')!.requestSubmit());

  it('gives only the changed fields', () => {
    const before = { title: 'A', tags: ['x'], shooter_id: null };
    expect(changedFields(before, { ...before, tags: ['x'] })).toEqual({});
    expect(changedFields(before, { ...before, tags: ['x', 'y'] })).toEqual({ tags: ['x', 'y'] });
    expect(changedFields({ ...before, shooter_id: 'ana' }, before)).toEqual({ shooter_id: null });
  });

  it('sends the new shooter and the new title', async () => {
    const sent = station();
    await open();
    // Of the archived shooters, only the shooter of the session shows.
    expect([...shooter().options].map((option) => option.textContent)).toEqual(['No shooter', 'Ana', 'Bor']);
    change(shooter(), 'bor');
    change(title(), ' Match ');
    await save();
    expect(onSaved).toHaveBeenCalledOnce();
    expect(sent).toEqual([{ title: 'Match', shooter_id: 'bor' }]);
  });

  it('removes the shooter with "No shooter"', async () => {
    const sent = station();
    await open();
    change(shooter(), '');
    await save();
    expect(onSaved).toHaveBeenCalledOnce();
    expect(sent).toEqual([{ shooter_id: null }]);
  });

  it('sends nothing without a change', async () => {
    const sent = station();
    await open();
    await save();
    expect(onCancel).toHaveBeenCalledOnce();
    expect(onSaved).not.toHaveBeenCalled();
    expect(sent).toEqual([]);
  });

  it('stays open and shows the error of the station', async () => {
    station(400);
    await open();
    change(title(), 'x'.repeat(200));
    await save();
    expect(container.querySelector('[role="alert"]')?.textContent).toContain('The title is too long');
    expect(onSaved).not.toHaveBeenCalled();
    expect(container.querySelector<HTMLButtonElement>('button[type="submit"]')!.disabled).toBe(false);
  });
});
