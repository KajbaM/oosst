import { act, createElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import PairEntry from './ClaimPage';
import { browser, claimStatus, storedClientToken } from './pairing';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

function type(input: HTMLInputElement, value: string) {
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set;
  setter?.call(input, value);
  input.dispatchEvent(new Event('input', { bubbles: true }));
}

function json(body: unknown, status = 200) {
  return Promise.resolve(new Response(JSON.stringify(body), { status }));
}

describe('FR-NET-003 owner claim of a headless station', () => {
  let container: HTMLDivElement;
  let root: Root;
  let fetchMock: ReturnType<typeof vi.fn>;
  let assign: ReturnType<typeof vi.spyOn>;

  beforeEach(() => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    localStorage.clear();
    localStorage.setItem('oosst.v1.client_id', 'client-1');
    fetchMock = vi.fn();
    vi.stubGlobal('fetch', fetchMock);
    assign = vi.spyOn(browser, 'assign').mockImplementation(() => undefined);
    container = document.createElement('div');
    document.body.append(container);
    root = createRoot(container);
  });

  afterEach(() => {
    act(() => root.unmount());
    container.remove();
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
    window.history.replaceState(null, '', '/');
  });

  async function render(url: string) {
    window.history.replaceState(null, '', url);
    await act(async () => {
      root.render(createElement(PairEntry));
    });
  }
  const input = (label: string) => container.querySelector<HTMLInputElement>(`input[aria-label="${label}"]`);
  async function submit() {
    await act(async () => {
      container
        .querySelector('form')
        ?.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
    });
  }

  it('fr_net_003_claim_screen_makes_this_device_the_owner', async () => {
    fetchMock
      .mockImplementationOnce(() => json({ open: true, closes_in_s: 1700 }))
      .mockImplementationOnce(() =>
        json({ client_token: 'own-1', role: 'owner', client_id: 'client-1' }, 201),
      );
    await render('/pair?reason=unauthorized');
    expect(fetchMock.mock.calls[0][0]).toBe('/api/v1/pairing/claim');
    expect(container.querySelector('h1')?.textContent).toBe('Set up this station');
    expect(container.textContent).toContain('The first device that continues becomes the owner');
    expect(input('PIN')).toBeNull();
    // The default name is the name that the pairing page uses.
    expect(input('Device name')?.value).toBe('Web client');
    await act(async () => type(input('Device name')!, 'Range phone'));
    await submit();
    const [url, init] = fetchMock.mock.calls[1] as [string, RequestInit];
    expect(url).toBe('/api/v1/pairing/claim');
    expect(init.method).toBe('POST');
    expect(JSON.parse(String(init.body))).toEqual({ client_id: 'client-1', client_name: 'Range phone' });
    expect(storedClientToken()).toBe('own-1');
    expect(localStorage.getItem('oosst.v1.client_name')).toBe('Range phone');
    expect(assign).toHaveBeenCalledWith('/');
  });

  it('fr_net_003_closed_claim_shows_the_pairing_page', async () => {
    fetchMock.mockImplementationOnce(() => json({ open: false, closes_in_s: null }));
    await render('/pair');
    expect(container.querySelector('h1')?.textContent).toBe('Pair this device');
    expect(input('PIN')).not.toBeNull();
  });

  it('fr_net_003_second_device_gets_the_pairing_page', async () => {
    fetchMock
      .mockImplementationOnce(() => json({ open: true, closes_in_s: 60 }))
      .mockImplementationOnce(() => json({ error: { code: 'claim_closed', message: 'closed' } }, 409));
    await render('/pair');
    await submit();
    expect(storedClientToken()).toBeNull();
    expect(assign).not.toHaveBeenCalled();
    expect(container.querySelector('h1')?.textContent).toBe('Pair this device');
  });

  it('fr_net_003_claim_shows_a_rate_limit_and_stays_open', async () => {
    fetchMock
      .mockImplementationOnce(() => json({ open: true, closes_in_s: 60 }))
      .mockImplementationOnce(() => json({ error: { code: 'rate_limited', message: 'wait' } }, 429));
    await render('/pair');
    await submit();
    expect(container.querySelector('[role="alert"]')?.textContent).toBe(
      'Too many attempts. Wait 1 second and try again.',
    );
    expect(container.querySelector('h1')?.textContent).toBe('Set up this station');
  });

  it('fr_net_003_qr_url_skips_the_claim', async () => {
    await render('/pair#t=one-time-abc');
    expect(fetchMock).not.toHaveBeenCalled();
    expect(container.querySelector('h1')?.textContent).toBe('Pair this device');
  });

  it('fr_net_003_claim_status_is_closed_on_an_error', async () => {
    fetchMock.mockImplementationOnce(() => Promise.reject(new Error('offline')));
    expect(await claimStatus()).toEqual({ open: false, closes_in_s: null });
    fetchMock.mockImplementationOnce(() => json({ error: { code: 'unauthorized' } }, 401));
    expect(await claimStatus()).toEqual({ open: false, closes_in_s: null });
    fetchMock.mockImplementationOnce(() => json({ open: true, closes_in_s: 5 }));
    expect(await claimStatus()).toEqual({ open: true, closes_in_s: 5 });
  });
});
