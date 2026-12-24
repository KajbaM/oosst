import { afterEach, describe, expect, it, vi } from 'vitest';
import { changeSettings, errorProblems, requestDelete, requestJson, stationFetch } from './api';
import { storeClientToken } from './pairing';
import { fetchCurrentCalibration } from './previewOrientation';

describe('errorProblems', () => {
  it('fr_mod_005_refusal_shows_each_core_problem', () => {
    const body = JSON.stringify({
      error: {
        code: 'invalid_args',
        message: 'invalid preset',
        details: { problems: ['phase 1: window shorter than 1 s', 'phase 2: no shot limit'] },
      },
    });
    expect(errorProblems(new Error(body))).toBe(
      'invalid preset: phase 1: window shorter than 1 s; phase 2: no shot limit',
    );
  });

  it('gives the message when the problems repeat it or are missing', () => {
    const repeated = JSON.stringify({
      error: { code: 'invalid_args', message: 'unknown field', details: { problems: ['unknown field'] } },
    });
    expect(errorProblems(new Error(repeated))).toBe('unknown field');
    const conflict = JSON.stringify({
      error: { code: 'conflict', message: 'Built-in presets are read-only' },
    });
    expect(errorProblems(new Error(conflict))).toBe('Built-in presets are read-only');
    expect(errorProblems(new Error('offline'))).toBe('offline');
  });
});

describe('changeSettings', () => {
  afterEach(() => vi.unstubAllGlobals());

  it('fr_set_001_a_change_waits_for_the_change_before_it', async () => {
    const sent: string[] = [];
    const answers: ((status: number) => void)[] = [];
    vi.stubGlobal('fetch', (path: string) => {
      sent.push(path);
      return new Promise<Response>((done) => answers.push((status) => done(Response.json({}, { status }))));
    });
    const change = (path: string) => changeSettings(path, { method: 'PATCH' });
    const first = change('/first');
    const second = change('/second');
    const third = change('/third');
    expect(sent).toEqual(['/first']);
    // A refused change does not stop the changes after it.
    answers[0](400);
    await expect(first).rejects.toThrow();
    await vi.waitFor(() => expect(sent).toEqual(['/first', '/second']));
    answers[1](200);
    await second;
    await vi.waitFor(() => expect(sent).toHaveLength(3));
    answers[2](200);
    await third;
    // Without a change that waits, the request goes at once.
    await Promise.resolve();
    void change('/fourth');
    expect(sent).toHaveLength(4);
    answers[3](200);
  });
});

describe('requestJson', () => {
  afterEach(() => vi.unstubAllGlobals());

  it('nfr_sec_003_refusal_has_the_readable_message_and_keeps_the_problems', async () => {
    const error = { code: 'invalid_args', message: 'invalid preset', details: { problems: ['no phase'] } };
    vi.stubGlobal('fetch', () => Promise.resolve(new Response(JSON.stringify({ error }), { status: 400 })));
    const reason: unknown = await requestJson('/api/v1/presets').catch((refusal: unknown) => refusal);
    expect(reason).toBeInstanceOf(Error);
    expect((reason as Error).message).toBe('invalid preset');
    expect(errorProblems(reason)).toBe('invalid preset: no phase');
  });

  it('keeps the settings errors and a plain text answer as they are', async () => {
    for (const body of ['{"errors":["kf.q: minimum"]}', 'Session not found']) {
      vi.stubGlobal('fetch', () => Promise.resolve(new Response(body, { status: 400 })));
      await expect(requestJson('/api/v1/settings/app')).rejects.toThrow(body);
    }
  });
});

describe('FR-NET-003 the client token of a paired browser', () => {
  afterEach(() => {
    storeClientToken(null);
    vi.unstubAllGlobals();
  });

  it('fr_net_003_each_request_sends_the_token', async () => {
    const sent: [string, string | null][] = [];
    vi.stubGlobal('fetch', (path: string, init?: RequestInit) => {
      sent.push([path, new Headers(init?.headers).get('authorization')]);
      return Promise.resolve(Response.json({}));
    });
    storeClientToken('t-1');
    await stationFetch('/a', { method: 'DELETE' });
    await stationFetch('/b', { headers: { 'content-type': 'text/plain' } });
    await requestJson('/c');
    await requestDelete('/d');
    await fetchCurrentCalibration('issf_10m_air_pistol');
    expect(sent).toHaveLength(5);
    expect(sent.every(([, token]) => token === 'Bearer t-1')).toBe(true);
    // On loopback there is no token and no header.
    storeClientToken(null);
    await stationFetch('/e');
    expect(sent.at(-1)).toEqual(['/e', null]);
  });
});
