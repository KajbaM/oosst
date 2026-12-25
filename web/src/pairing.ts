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
  if (status === 409) return t('pair.error.isOwner');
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

/**
 * The owner claim of a headless station (FR-NET-003, docs/17 §2, §4.8).
 * `GET /api/v1/pairing/claim` tells if the claim is open. A station without
 * a screen has no loopback browser, so the first device that claims in the
 * claim time becomes the owner.
 */
export interface ClaimStatus {
  open: boolean;
  closes_in_s: number | null;
}

export interface ClaimResult {
  client_token: string;
  role: 'owner';
  client_id: string;
}

const CLOSED: ClaimStatus = { open: false, closes_in_s: null };

/** Reads the claim state. An error or another answer means closed. */
export async function claimStatus(): Promise<ClaimStatus> {
  try {
    const response = await fetch('/api/v1/pairing/claim');
    if (!response.ok) return CLOSED;
    const body: unknown = await response.json();
    if (typeof body !== 'object' || body === null || !('open' in body)) return CLOSED;
    const { open, closes_in_s } = body as { open: unknown; closes_in_s: unknown };
    return {
      open: open === true,
      closes_in_s: typeof closes_in_s === 'number' ? closes_in_s : null,
    };
  } catch {
    return CLOSED;
  }
}

/** A refused claim. `closed` is true when the station has an owner now. */
export class ClaimError extends Error {
  constructor(
    message: string,
    readonly closed: boolean,
  ) {
    super(message);
  }
}

/** The user message of a refused claim (docs/17 §4.8). */
export function claimError(status: number): ClaimError {
  if (status === 409) return new ClaimError(t('claim.error.closed'), true);
  if (status === 429) return new ClaimError(t('pair.error.rateLimited'), false);
  if (status === 503) return new ClaimError(t('pair.error.unavailable'), false);
  return new ClaimError(t('claim.error.other', { status }), false);
}

/** Sends `POST /api/v1/pairing/claim` and keeps the owner token. */
export async function claimOwner(input: { name: string }): Promise<ClaimResult> {
  const name = input.name.trim() || DEFAULT_CLIENT_NAME;
  const response = await fetch('/api/v1/pairing/claim', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ client_id: clientId(), client_name: name }),
  });
  const body: unknown = await response.json().catch(() => null);
  if (!response.ok) throw claimError(response.status);
  const result = body as ClaimResult;
  storeClientToken(result.client_token);
  write(CLIENT_NAME_KEY, name);
  return result;
}
