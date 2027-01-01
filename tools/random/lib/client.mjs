// A REST client that checks each answer of the station.
import { request } from 'node:http';

// A station that does not answer in this time has no answer at all.
const TIMEOUT_MS = 30_000;
/** `API_BODY_LIMIT` of the station. A session file can be larger. */
const BODY_LIMIT = 2 * 1024 * 1024;
/**
 * The station closes the connection after a refusal when the body did not
 * arrive yet, for example for a viewer without the right to the route. The
 * next request on this connection would get no answer. A browser then sends
 * it again. Here a body of this size gets a connection of its own.
 */
const OWN_CONNECTION_BYTES = 4096;
const MAX_KEPT_BYTES = 64_000_000;

/**
 * The station can close a connection while the rest of a refused body goes
 * out. Node then gives the error to the socket after the end of the request,
 * and an error without a listener stops the test. An error before the end
 * of the request still comes to the request.
 */
const guarded = new WeakSet();
function guard(socket) {
  if (guarded.has(socket)) return;
  guarded.add(socket);
  socket.on('error', () => {});
}

/** `/api/v1/sessions/{id}` and not the path with its id, so equal defects have one name. */
const shortened = (path) => path.split('?')[0].replace(/[0-9a-f]{8}-[0-9a-f-]{27}|\d{3,}/gi, '{}');

export class Client {
  /**
   * @param {{limitMs: number, token?: string, busyThreads?: () => string}} options
   * `busyThreads` tells what the station does, for the report of a late answer.
   */
  constructor(report, base, { limitMs, token, busyThreads = () => '' }) {
    this.report = report;
    this.base = base;
    this.limitMs = limitMs;
    this.busyThreads = busyThreads;
    this.headers = token ? { authorization: `Bearer ${token}` } : {};
  }

  /** The same client with the role of a paired client. */
  withToken(base, token) {
    const { limitMs, busyThreads } = this;
    return new Client(this.report, base, { limitMs, busyThreads, token });
  }

  /**
   * Sends one request. `body` is an object for JSON, or a text or a
   * `Buffer` that goes out as it is. Returns `{status, bytes, ms, error}`.
   * The path goes out without a change, also `..` and `%00`.
   */
  send(method, path, body, { type = 'application/json', headers = {} } = {}) {
    const raw = typeof body === 'string' || Buffer.isBuffer(body);
    const data = body === undefined ? undefined : raw ? body : JSON.stringify(body);
    const url = new URL(this.base);
    const size = data === undefined ? 0 : Buffer.byteLength(data);
    const start = performance.now();
    return new Promise((done) => {
      const finish = (answer) =>
        done({ status: 0, bytes: Buffer.alloc(0), ms: performance.now() - start, ...answer });
      const outgoing = request(
        {
          host: url.hostname,
          port: url.port,
          method,
          path,
          headers: {
            ...this.headers,
            ...(data === undefined ? {} : { 'content-type': type, 'content-length': size }),
            ...(size > OWN_CONNECTION_BYTES ? { connection: 'close' } : {}),
            ...headers,
          },
          timeout: TIMEOUT_MS,
        },
        (answer) => {
          const parts = [];
          let size = 0;
          answer.on('data', (part) => {
            size += part.length;
            if (size <= MAX_KEPT_BYTES) parts.push(part);
          });
          answer.on('end', () =>
            finish({
              status: answer.statusCode,
              type: answer.headers['content-type'] ?? '',
              bytes: Buffer.concat(parts),
            }),
          );
          answer.on('error', (error) => finish({ error: String(error) }));
        },
      );
      outgoing.on('socket', guard);
      outgoing.on('timeout', () => outgoing.destroy(new Error(`no answer after ${TIMEOUT_MS} ms`)));
      outgoing.on('error', (error) => finish({ error: String(error) }));
      outgoing.end(data);
    });
  }

  /**
   * Sends one request and reports a defect of the answer. `name` is the
   * route for the report. A correct refusal (4xx with a code) is no defect.
   */
  async check(method, path, body, options = {}) {
    let busy = '';
    const look = setTimeout(() => (busy = this.busyThreads()), this.limitMs / 2);
    const answer = await this.send(method, path, body, options);
    clearTimeout(look);
    const name = options.name ?? `${method} ${shortened(path)}`;
    const text = typeof body === 'string' || Buffer.isBuffer(body) ? body : JSON.stringify(body);
    const details = () =>
      `${method} ${path.slice(0, 300)} ${String(text ?? '').slice(0, 300)} -> ` +
      `${answer.error ?? answer.bytes.toString('utf8').slice(0, 300)}`;
    // The station refuses a body above its limit before it reads the body
    // (docs/17 §4). It then closes the connection, and the request can end
    // before the client sees the answer 413.
    const size = text === undefined ? 0 : Buffer.byteLength(text);
    if (answer.status === 0 && size > BODY_LIMIT && /EPIPE|ECONNRESET/.test(answer.error))
      answer.status = 413;
    const problem = answer.status === 413 && answer.error ? null : problemOf(answer);
    if (problem) this.report.defect(`${name}: ${problem}`, details());
    if (!problem && answer.ms > this.limitMs)
      this.report.defect(`${name}: late answer`, `${Math.round(answer.ms)} ms, ${busy} ${details()}`);
    this.report.count(answer.status ? `${Math.floor(answer.status / 100)}xx` : 'no answer');
    return answer;
  }

  /** As `check`, and returns the JSON of a correct answer, else `null`. */
  async json(method, path, body) {
    const answer = await this.check(method, path, body);
    return answer.status >= 200 && answer.status < 300 ? parse(answer.bytes) : null;
  }

  get(path) {
    return this.json('GET', `/api/v1/${path}`);
  }

  /** Runs one session command. Returns the answer of the station. */
  command(name, args = {}) {
    return this.check('POST', '/api/v1/session/action', { name, args }, { name: `command ${name}` });
  }

  /** True when the station answers. No answer is no defect here. */
  async answers(path) {
    return (await this.send('GET', path)).status === 200;
  }
}

/** The JSON value of an answer, or `null`. */
export function parse(bytes) {
  try {
    return JSON.parse(bytes.toString('utf8'));
  } catch {
    return null;
  }
}

/** The defect of an answer, or `null` (docs/17 §4: statuses and error bodies). */
function problemOf(answer) {
  const { status } = answer;
  if (status === 0) return 'no answer';
  if (status < 400) return null;
  const body = parse(answer.bytes);
  const message = JSON.stringify(body?.error?.message ?? '');
  // 502 and 504: a hub has no connection to a lane. 503: the device gives
  // no data now, for example the simulated camera after a disconnect.
  // Each other server error is a defect, and also a dead session actor.
  if (status >= 500 && ![502, 503, 504].includes(status)) return `status ${status} ${message}`;
  if (/actor (stopped|does not answer)/.test(message)) return `status ${status} ${message}`;
  const code = body?.error?.code ?? (Array.isArray(body?.errors) && 'errors');
  return code ? null : `status ${status} without an error code`;
}
