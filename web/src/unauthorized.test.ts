import { act, createElement } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { requestJson } from './api';
import PairPage from './PairPage';
import { CLIENT_TOKEN_KEY, browser, storedClientToken } from './pairing';
import { StationStream } from './stream';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

const refused = (status: number, code: string, details: unknown = null) =>
  vi.fn(() =>
    Promise.resolve(new Response(JSON.stringify({ error: { code, message: code, details } }), { status })),
  );

class FakeSocket {
  binaryType: BinaryType = 'blob';
  readyState = 0;
  onopen: ((event: Event) => void) | null = null;
  onclose: ((event: CloseEvent) => void) | null = null;
  onerror: ((event: Event) => void) | null = null;
  onmessage: ((event: MessageEvent) => void) | null = null;
  send() {}
  close() {
    this.readyState = 3;
    this.onclose?.({} as CloseEvent);
  }
}

describe('FR-NET-003 a remote client without a valid token goes to the pairing page', () => {
  const assign = vi.fn<(url: string) => void>();
  let hostname = '192.0.2.5';
  const original = { ...browser };

  beforeEach(() => {
    localStorage.clear();
    assign.mockClear();
    hostname = '192.0.2.5';
    browser.hostname = () => hostname;
    browser.assign = assign;
  });
  afterEach(() => {
    Object.assign(browser, original);
    vi.unstubAllGlobals();
  });

  it('fr_net_003_unpaired_remote_client_goes_to_the_pair_page', async () => {
    vi.stubGlobal('fetch', refused(401, 'unauthorized'));
    await expect(requestJson('/api/v1/session')).rejects.toThrow();
    expect(assign).toHaveBeenCalledWith('/pair?reason=unauthorized');
  });

  it('fr_net_003_a_refused_token_is_forgotten_before_the_pair_page', async () => {
    localStorage.setItem(CLIENT_TOKEN_KEY, 'old');
    vi.stubGlobal('fetch', refused(401, 'unauthorized'));
    await expect(requestJson('/api/v1/session')).rejects.toThrow();
    expect(storedClientToken()).toBeNull();
    expect(assign).toHaveBeenCalledWith('/pair?reason=unauthorized');
  });

  it('fr_net_006_a_request_with_a_revoked_token_gives_the_reason', async () => {
    localStorage.setItem(CLIENT_TOKEN_KEY, 'old');
    vi.stubGlobal('fetch', refused(401, 'unauthorized', { reason: 'revoked' }));
    await expect(requestJson('/api/v1/session')).rejects.toThrow();
    expect(storedClientToken()).toBeNull();
    expect(assign).toHaveBeenCalledWith('/pair?reason=revoked');
  });

  it('fr_net_003_owner_and_role_refusals_never_go_to_the_pair_page', async () => {
    // A loopback client is the owner: never redirect it.
    hostname = '127.0.0.1';
    localStorage.setItem(CLIENT_TOKEN_KEY, 'kept');
    vi.stubGlobal('fetch', refused(401, 'unauthorized'));
    await expect(requestJson('/api/v1/session')).rejects.toThrow();
    for (const host of ['localhost', '[::1]', '127.0.0.2']) {
      hostname = host;
      await expect(requestJson('/api/v1/session')).rejects.toThrow();
    }
    expect(storedClientToken()).toBe('kept');
    // A 403 is a role refusal of a paired client, not a missing pairing.
    hostname = '192.0.2.5';
    vi.stubGlobal('fetch', refused(403, 'not_allowed'));
    await expect(requestJson('/api/v1/session/action')).rejects.toThrow();
    expect(assign).not.toHaveBeenCalled();
  });

  it('fr_net_003_revoked_or_refused_socket_goes_to_the_pair_page', async () => {
    const socket = new FakeSocket();
    const stream = new StationStream({
      url: 'ws://x/api/v1/ws',
      onEvent: () => {},
      createSocket: () => socket,
    });
    stream.start();
    socket.readyState = 1;
    socket.onopen?.({} as Event);
    socket.onmessage?.({
      data: JSON.stringify({ type: 'error', data: { code: 'revoked' } }),
    } as MessageEvent);
    expect(assign).toHaveBeenCalledWith('/pair?reason=revoked');
    stream.stop();

    // The browser hides the 401 of a refused upgrade: the client asks a read route.
    assign.mockClear();
    vi.stubGlobal('fetch', refused(401, 'unauthorized'));
    const refusedSocket = new FakeSocket();
    const second = new StationStream({
      url: 'ws://x/api/v1/ws',
      onEvent: () => {},
      createSocket: () => refusedSocket,
    });
    second.start();
    refusedSocket.close();
    await vi.waitFor(() => expect(assign).toHaveBeenCalledWith('/pair?reason=unauthorized'));
    second.stop();
  });

  it('fr_net_015_a_page_without_the_cookie_asks_for_it_with_its_token', async () => {
    localStorage.setItem(CLIENT_TOKEN_KEY, 'kept');
    const fetched = vi.fn((_path: string, _init?: RequestInit) =>
      Promise.resolve(new Response(JSON.stringify({ role: 'viewer' }), { status: 200 })),
    );
    vi.stubGlobal('fetch', fetched);
    const refusedSocket = new FakeSocket();
    const stream = new StationStream({
      url: 'ws://x/api/v1/ws',
      onEvent: () => {},
      createSocket: () => refusedSocket,
    });
    stream.start();
    refusedSocket.close();
    await vi.waitFor(() => expect(fetched).toHaveBeenCalled());
    expect(fetched.mock.calls[0][0]).toBe('/api/v1/pairing/me');
    expect(new Headers(fetched.mock.calls[0][1]?.headers).get('authorization')).toBe('Bearer kept');
    expect(assign).not.toHaveBeenCalled();
    expect(storedClientToken()).toBe('kept');
    stream.stop();
  });

  it('fr_net_003_pair_page_says_why_it_opened', async () => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    window.history.replaceState(null, '', '/pair?reason=revoked');
    const container = document.createElement('div');
    const root = createRoot(container);
    await act(async () => root.render(createElement(PairPage)));
    expect(container.textContent).toContain('The owner revoked the access of this device.');
    window.history.replaceState(null, '', '/pair?reason=unauthorized');
    await act(async () => root.render(createElement(PairPage, { key: 'again' })));
    expect(container.textContent).toContain('This device is not paired with the station.');
    act(() => root.unmount());
    window.history.replaceState(null, '', '/');
  });
});
