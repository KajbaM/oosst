import { routeToPairing, storedClientToken } from './pairing';
import { t } from './i18n';

/** The `Authorization` header of a paired client (docs/17 §2); none on loopback. */
function authHeaders(): Record<string, string> {
  const token = storedClientToken();
  return token ? { authorization: `Bearer ${token}` } : {};
}

/**
 * `fetch` for a station route, with the client token of a paired browser.
 * Each request uses it: without the token, a station answers a tablet on
 * the network with 401 (FR-NET-003). ESLint refuses a bare `fetch`.
 */
export function stationFetch(path: string, init?: RequestInit): Promise<Response> {
  return fetch(path, { ...init, headers: { ...authHeaders(), ...init?.headers } });
}

/**
 * A refused request. `message` is the message of a docs/17 §4 error body,
 * so a view can show it as it is. `body` is the full answer.
 */
export class RequestError extends Error {
  constructor(readonly body: string) {
    super(errorMessage(body));
  }
}

export async function requestJson<T>(path: string, init?: RequestInit): Promise<T> {
  const response = await stationFetch(path, {
    ...init,
    headers: { 'content-type': 'application/json', ...init?.headers },
  });
  if (!response.ok) {
    const body = await response.text();
    // No valid client token: a remote browser pairs first (docs/17 §2).
    if (response.status === 401) pairAgain(body);
    throw new RequestError(body || t('station.requestFailed', { status: response.status }));
  }
  return response.json() as Promise<T>;
}

let lastChange: Promise<void> | null = null;

/**
 * Sends a change of the app settings after the answer to the change before
 * it (FR-SET-001). The station checks each change against its settings of
 * that moment. Two requests at the same time can arrive in the other
 * order, and the station then refuses the second change, for example a new
 * maximum below the former minimum.
 */
export function changeSettings<T>(path: string, init: RequestInit): Promise<T> {
  const change = lastChange ? lastChange.then(() => requestJson<T>(path, init)) : requestJson<T>(path, init);
  const ignore = () => undefined;
  const ended: Promise<void> = change.then(ignore, ignore).then(() => {
    if (lastChange === ended) lastChange = null;
  });
  lastChange = ended;
  return change;
}

/** Sends a DELETE request. The station answers 204 without a body. */
export async function requestDelete(path: string): Promise<void> {
  const response = await stationFetch(path, { method: 'DELETE' });
  if (response.ok) return;
  const body = await response.text();
  if (response.status === 401) pairAgain(body);
  throw new RequestError(body || t('station.requestFailed', { status: response.status }));
}

/**
 * A remote browser without a valid client token pairs first (docs/17 §2).
 * The station gives the reason `revoked` for a token that its owner revoked:
 * a request can get its answer before the live connection closes.
 */
function pairAgain(text: string): void {
  try {
    const { error } = JSON.parse(text) as {
      error?: { code?: unknown; details?: { reason?: unknown } | null };
    };
    if (error?.code !== 'unauthorized') return;
    routeToPairing(error.details?.reason === 'revoked' ? 'revoked' : 'unauthorized');
  } catch {
    // Not an answer of the station.
  }
}

/** The full answer of a refused request, else the text of the error. */
export function errorBody(reason: unknown): string {
  if (reason instanceof RequestError) return reason.body;
  return reason instanceof Error ? reason.message : String(reason);
}

/** The problems of a refused settings patch (`{"errors": [...]}`, docs/17 §4.2), else `errorMessage`. */
export function settingsErrorText(reason: unknown): string {
  try {
    const { errors } = JSON.parse(errorBody(reason)) as { errors?: unknown };
    if (Array.isArray(errors)) return errors.join('; ');
  } catch {
    // The body is not JSON: errorMessage gives the text.
  }
  return errorMessage(reason);
}

/** The message of a docs/17 §4 error body, or the plain error text. */
export function errorMessage(reason: unknown): string {
  const text = reason instanceof Error ? reason.message : String(reason);
  try {
    const body: unknown = JSON.parse(text);
    if (typeof body === 'object' && body !== null && 'error' in body) {
      const error = (body as { error: { message?: unknown } }).error;
      if (typeof error.message === 'string') return error.message;
    }
  } catch {
    // The body is not JSON: show it as it is.
  }
  return text;
}

/**
 * The message of a docs/17 §4 error body with each text of
 * `details.problems` (a refused preset, FR-MOD-005), else `errorMessage`.
 */
export function errorProblems(reason: unknown): string {
  const message = errorMessage(reason);
  const text = errorBody(reason);
  try {
    const body: unknown = JSON.parse(text);
    const error = typeof body === 'object' && body !== null && 'error' in body ? body.error : null;
    const details = typeof error === 'object' && error !== null && 'details' in error ? error.details : null;
    const problems =
      typeof details === 'object' && details !== null && 'problems' in details ? details.problems : null;
    if (Array.isArray(problems)) {
      const texts = problems.filter((item): item is string => typeof item === 'string' && item !== message);
      if (texts.length) return `${message}: ${texts.join('; ')}`;
    }
  } catch {
    // The body is not JSON: errorMessage gave the plain text.
  }
  return message;
}
