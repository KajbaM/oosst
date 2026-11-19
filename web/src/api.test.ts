import { describe, expect, it } from 'vitest';
import { errorProblems } from './api';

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
