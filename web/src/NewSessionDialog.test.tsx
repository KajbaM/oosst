import { act, useState } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import NewSessionDialog from './NewSessionDialog';
import { useNewSession } from './useNewSession';
import type { Snapshot } from './types';
import { RETRY_MS } from './useLoad';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

const created = vi.fn<(snapshot: Snapshot) => void>();

function Host() {
  const [error, setError] = useState('');
  const { form, creating, setCreating, showForm } = useNewSession({ setError, onCreated: created });
  return (
    <>
      <button onClick={showForm}>open</button>
      {creating && (
        <NewSessionDialog
          form={form}
          error={error}
          onClose={() => setCreating(false)}
          onOpenSettings={undefined}
        />
      )}
    </>
  );
}

describe('FR-SES-014 one session for each use of the New session dialog', () => {
  let container: HTMLDivElement;
  let root: Root;
  /** The answers of `POST /api/v1/session` that the test gives. */
  let answers: ((response: Response) => void)[];

  const submit = () =>
    container.querySelector('form')!.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
  const createButton = () => container.querySelector<HTMLButtonElement>('button[type="submit"]')!;
  const nameField = () => container.querySelector<HTMLInputElement>('input[maxlength="80"]')!;

  beforeEach(async () => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    localStorage.clear();
    created.mockClear();
    answers = [];
    vi.stubGlobal(
      'fetch',
      vi.fn((path: string, init?: RequestInit) => {
        if (path === '/api/v1/session' && init?.method === 'POST')
          return new Promise<Response>((resolve) => answers.push(resolve));
        if (path === '/api/v1/targets')
          return Promise.resolve(Response.json([{ id: 'issf_10m_air_pistol', name: 'Air pistol' }]));
        if (path === '/api/v1/presets') return Promise.resolve(Response.json([]));
        if (path === '/api/v1/shooters')
          return Promise.resolve(Response.json({ shooters: [{ id: 'ana', name: 'Ana' }] }));
        if (path === '/api/v1/disciplines') return Promise.resolve(Response.json({ disciplines: [] }));
        if (path === '/api/v1/equipment')
          return Promise.resolve(Response.json({ equipment: [], current_id: null }));
        return Promise.resolve(Response.json({ message: 'not in this test' }, { status: 503 }));
      }),
    );
    container = document.createElement('div');
    document.body.append(container);
    root = createRoot(container);
    await act(async () => root.render(<Host />));
    await act(async () => container.querySelector('button')!.click());
  });

  afterEach(async () => {
    await act(async () => root.unmount());
    container.remove();
    vi.unstubAllGlobals();
  });

  it('a double click asks for one session', async () => {
    await act(async () => {
      submit();
      submit();
    });
    expect(answers).toHaveLength(1);
    expect(createButton().disabled).toBe(true);
    await act(async () => answers[0](Response.json({ session_id: 's', status: 'running', shots: [] })));
    expect(created).toHaveBeenCalledTimes(1);
    expect(container.querySelector('form')).toBeNull();
    // The next session is possible.
    await act(async () => container.querySelector('button')!.click());
    expect(createButton().disabled).toBe(false);
  });

  it('nfr_usa_010_failed_lists_show_the_error_and_come_with_a_later_read', async () => {
    const targetList = () => container.querySelectorAll<HTMLSelectElement>('select');
    const listError = () => container.querySelector('[data-testid="list-error"]');
    expect(listError()).toBeNull();
    await act(async () => root.unmount());
    vi.useFakeTimers();
    const good = vi.mocked(fetch).getMockImplementation()!;
    vi.mocked(fetch).mockImplementation(() =>
      Promise.resolve(Response.json({ message: 'no answer from the station' }, { status: 503 })),
    );
    root = createRoot(container);
    await act(async () => root.render(<Host />));
    await act(async () => container.querySelector('button')!.click());
    expect(listError()?.textContent).toContain('no answer from the station');
    expect(container.querySelectorAll('.dialog-error')).toHaveLength(2);
    vi.mocked(fetch).mockImplementation(good);
    await act(async () => vi.advanceTimersByTimeAsync(RETRY_MS));
    expect(container.querySelectorAll('.dialog-error')).toHaveLength(0);
    expect([...targetList()].some((list) => list.textContent?.includes('Ana'))).toBe(true);
    expect([...targetList()].some((list) => list.textContent === 'Air pistol')).toBe(true);
    vi.useRealTimers();
  });

  it('after a refused session, the user can try again with the same values', async () => {
    const name = nameField().value;
    await act(async () => submit());
    await act(async () => answers[0](Response.json({ message: 'no calibration' }, { status: 409 })));
    expect(container.textContent).toContain('no calibration');
    expect(nameField().value).toBe(name);
    expect(createButton().disabled).toBe(false);
    await act(async () => submit());
    expect(answers).toHaveLength(2);
    expect(created).not.toHaveBeenCalled();
  });
});
