import { t } from './i18n';

/**
 * Client side of the pairing (FR-NET-003, docs/17 §2, §4.8).
 *
 * A paired browser keeps its client token in localStorage under
 * `oosst.v1.client_token`. The REST client sends it in the `Authorization`
 * header with the `Bearer` scheme, and the stream client sends it in
 * `hello.data.token`. The station also sets the `HttpOnly` cookie
 * `oosst_token` at pairing. Media `GET` requests use the cookie, because an
 * `<img>` or `<audio>` element cannot send a header. A state-changing request
 * needs the header, so the client keeps the token itself.
 */
export const CLIENT_TOKEN_KEY = 'oosst.v1.client_token';
export const CLIENT_ID_KEY = 'oosst.v1.client_id';
export const CLIENT_NAME_KEY = 'oosst.v1.client_name';
export const DEFAULT_CLIENT_NAME = t('pair.webClient');
export const PIN_PATTERN = /^\d{6}$/;

export type PairedRole = 'coach' | 'viewer';

export interface PairResult {
  client_token: string;
  role: PairedRole;
  client_id: string;
}

function read(key: string): string | null {
  try {
    return window.localStorage.getItem(key);
  } catch {
    return null;
  }
}

function write(key: string, value: string | null): void {
  try {
    if (value === null) window.localStorage.removeItem(key);
    else window.localStorage.setItem(key, value);
  } catch {
    // Storage blocked: the value applies to this page only.
  }
}

export function storedClientToken(): string | null {
  return read(CLIENT_TOKEN_KEY) || null;
}

export function storeClientToken(token: string | null): void {
  write(CLIENT_TOKEN_KEY, token);
}

export function storedClientName(): string {
  return read(CLIENT_NAME_KEY) || DEFAULT_CLIENT_NAME;
}

/** The persistent client id (docs/17 §2); made once by this browser. */
export function clientId(): string {
  const stored = read(CLIENT_ID_KEY);
  if (stored) return stored;
  const id =
    typeof crypto !== 'undefined' && 'randomUUID' in crypto
      ? crypto.randomUUID()
      : `web-${Math.random().toString(16).slice(2)}`;
  write(CLIENT_ID_KEY, id);
  return id;
}

/** The browser location; tests replace these functions. */
export const browser = {
  hostname: () => window.location.hostname,
  assign: (url: string) => window.location.assign(url),
};

/** A host name of this computer. The station makes a loopback client the owner (docs/17 §2). */
export function isLoopbackHost(hostname: string): boolean {
  const host = hostname.replace(/^\[|\]$/g, '').toLowerCase();
  return host === 'localhost' || host === '::1' || /^127\./.test(host) || host === '::ffff:127.0.0.1';
}

export type PairReason = 'unauthorized' | 'revoked';

/**
 * Sends a remote browser without a valid client token to `/pair`
 * (FR-NET-003). The station refused the token, so the client forgets it.
 * A loopback client is the owner and never goes to `/pair`.
 */
export function routeToPairing(reason: PairReason): void {
  if (isLoopbackHost(browser.hostname())) return;
  storeClientToken(null);
  browser.assign(`/pair?reason=${reason}`);
}

/** The one-time token of a QR URL fragment `#t=<token>`, else null. */
export function oneTimeToken(hash: string): string | null {
  const token = new URLSearchParams(hash.replace(/^#/, '')).get('t');
  return token ? token : null;
}

/** The `complete` body. The client never names a role (docs/17 §2). */
export function pairBody(input: { pin?: string; token?: string | null; name: string; id: string }) {
  const credential = input.token ? { one_time_token: input.token } : { pin: input.pin ?? '' };
  return { ...credential, client_id: input.id, client_name: input.name };
}

/** The user message of a refused `complete` request (docs/17 §4.8). */
export function pairingError(status: number, body: unknown): string {
  const error =
    typeof body === 'object' && body !== null && 'error' in body
      ? (body as { error: { code?: unknown; details?: { remaining?: unknown } } }).error
      : null;
  const remaining = error?.details?.remaining;
  if (status === 429) return t('pair.error.rateLimited');
  if (status === 401 && typeof remaining === 'number')
    return remaining > 0 ? t('pair.error.wrong', { remaining }) : t('pair.error.ended');
  if (status === 404) return t('pair.error.notOpen');
  if (status === 503) return t('pair.error.unavailable');
  return t('pair.error.other', { status });
}

/** Sends `POST /api/v1/pairing/complete` and keeps the client token. */
export async function completePairing(input: {
  pin?: string;
  token?: string | null;
  name: string;
}): Promise<PairResult> {
  const name = input.name.trim() || DEFAULT_CLIENT_NAME;
  const response = await fetch('/api/v1/pairing/complete', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify(pairBody({ ...input, name, id: clientId() })),
  });
  const body: unknown = await response.json().catch(() => null);
  if (!response.ok) throw new Error(pairingError(response.status, body));
  const result = body as PairResult;
  storeClientToken(result.client_token);
  write(CLIENT_NAME_KEY, name);
  return result;
}

/** A pairing event of the `log` channel (docs/17 §4.8). */
export interface PairingEvent {
  type: 'pairing.paired' | 'pairing.ended' | 'pairing.revoked';
  data: Record<string, unknown>;
}

const PAIRING_EVENT = 'oosst-pairing';

/** The owner toast of a pairing event (FR-UI-004). */
export function pairingToast(event: PairingEvent, seq?: number) {
  const name = String(event.data.client_name ?? '');
  const role = String(event.data.role ?? '');
  const text =
    event.type === 'pairing.paired'
      ? t('pair.toast.paired', { name, role })
      : event.type === 'pairing.revoked'
        ? t('pair.toast.revoked', { name, role })
        : t('pair.toast.ended', {
            failures: Number(event.data.failures ?? 0),
            ip: String(event.data.ip ?? ''),
          });
  return {
    tone: event.data.level === 'warning' ? ('warn' as const) : ('info' as const),
    label: t('pair.toast.label'),
    key: `pairing-${seq ?? Date.now()}`,
    text,
  };
}

export function isPairingEvent(type: string): type is PairingEvent['type'] {
  return type === 'pairing.paired' || type === 'pairing.ended' || type === 'pairing.revoked';
}

/** The App gives the stream events to the Network page with this. */
export function announcePairingEvent(event: PairingEvent): void {
  window.dispatchEvent(new CustomEvent<PairingEvent>(PAIRING_EVENT, { detail: event }));
}

export function onPairingEvent(handler: (event: PairingEvent) => void): () => void {
  const listener = (event: Event) => handler((event as CustomEvent<PairingEvent>).detail);
  window.addEventListener(PAIRING_EVENT, listener);
  return () => window.removeEventListener(PAIRING_EVENT, listener);
}
