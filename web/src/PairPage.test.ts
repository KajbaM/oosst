import { act, createElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import PairPage from './PairPage';
import { CLIENT_TOKEN_KEY, storedClientToken } from './pairing';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

/** Sets the value of a controlled input the way a user does. */
function type(input: HTMLInputElement, value: string) {
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set;
  setter?.call(input, value);
  input.dispatchEvent(new Event('input', { bubbles: true }));
}

function json(body: unknown, status = 200) {
  return Promise.resolve(new Response(JSON.stringify(body), { status }));
}

describe('FR-NET-003 pairing page form', () => {
  let container: HTMLDivElement;
  let root: Root;
  let fetchMock: ReturnType<typeof vi.fn>;

  beforeEach(() => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    localStorage.clear();
    localStorage.setItem('oosst.v1.client_id', 'client-1');
    fetchMock = vi.fn(() => json({ client_token: 'tok-1', role: 'coach', client_id: 'client-1' }));
    vi.stubGlobal('fetch', fetchMock);
    container = document.createElement('div');
    document.body.append(container);
    root = createRoot(container);
  });

  afterEach(() => {
    act(() => root.unmount());
    container.remove();
    vi.unstubAllGlobals();
    window.history.replaceState(null, '', '/');
  });

  async function render(url: string) {
    window.history.replaceState(null, '', url);
    await act(async () => {
      root.render(createElement(PairPage));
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
  const body = (call = 0) =>
    JSON.parse(String((fetchMock.mock.calls[call][1] as RequestInit).body)) as unknown;

  it('fr_net_003_pair_page_sends_the_pin_and_stores_the_token', async () => {
    await render('/pair');
    await act(async () => {
      type(input('PIN')!, '123456');
      type(input('Device name')!, 'Coach iPad');
    });
    await submit();
    expect(fetchMock).toHaveBeenCalledOnce();
    expect(fetchMock.mock.calls[0][0]).toBe('/api/v1/pairing/complete');
    // The client never names a role (docs/17 §2).
    expect(body()).toEqual({ pin: '123456', client_id: 'client-1', client_name: 'Coach iPad' });
    expect(storedClientToken()).toBe('tok-1');
    expect(localStorage.getItem(CLIENT_TOKEN_KEY)).toBe('tok-1');
    expect(container.textContent).toContain('This device is paired as coach.');
    expect(container.querySelector('a[href="/"]')).not.toBeNull();
  });

  it('fr_net_003_pair_page_uses_the_one_time_token_of_the_qr_url', async () => {
    await render('/pair#t=one-time-abc');
    // The token leaves the address bar at once.
    expect(window.location.hash).toBe('');
    expect(input('PIN')).toBeNull();
    await submit();
    expect(body()).toEqual({
      one_time_token: 'one-time-abc',
      client_id: 'client-1',
      client_name: 'Web client',
    });
    expect(storedClientToken()).toBe('tok-1');
  });

  it('fr_net_003_pair_page_refuses_a_pin_that_is_not_6_digits', async () => {
    await render('/pair');
    await act(async () => type(input('PIN')!, '12a4'));
    await submit();
    expect(fetchMock).not.toHaveBeenCalled();
    expect(container.querySelector('[role="alert"]')?.textContent).toBe('Enter the 6-digit PIN.');
    expect(storedClientToken()).toBeNull();
  });

  it('fr_net_003_pair_page_accepts_a_pin_with_spaces', async () => {
    await render('/pair');
    await act(async () => type(input('PIN')!, ' 123 456 '));
    await submit();
    expect(body()).toMatchObject({ pin: '123456' });
  });

  it('fr_net_003_pair_page_shows_the_station_refusal', async () => {
    fetchMock.mockImplementationOnce(() =>
      json({ error: { code: 'unauthorized', message: 'wrong PIN', details: { remaining: 3 } } }, 401),
    );
    fetchMock.mockImplementationOnce(() =>
      json({ error: { code: 'rate_limited', message: 'one attempt per second' } }, 429),
    );
    await render('/pair');
    await act(async () => type(input('PIN')!, '000000'));
    await submit();
    expect(container.querySelector('[role="alert"]')?.textContent).toBe('Wrong PIN. 3 attempts remain.');
    await submit();
    expect(container.querySelector('[role="alert"]')?.textContent).toBe(
      'Too many attempts. Wait 1 second and try again.',
    );
    expect(storedClientToken()).toBeNull();
  });

  it('fr_net_012_pair_page_keeps_the_owner', async () => {
    localStorage.setItem(CLIENT_TOKEN_KEY, 'owner-token');
    fetchMock.mockImplementationOnce(() =>
      json({ error: { code: 'is_owner', message: 'this device is the owner' } }, 409),
    );
    await render('/pair#t=one-time-abc');
    await submit();
    expect(container.querySelector('[role="alert"]')?.textContent).toBe(
      'This device is the owner of the station. Pair another device. If this device lost its access, run oosst-station reset-owner on the station.',
    );
    expect(storedClientToken()).toBe('owner-token');
  });
});
