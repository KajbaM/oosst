import { afterEach, describe, expect, it, vi } from 'vitest';
import { errorProblems, requestJson } from './api';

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
