import { describe, expect, it } from 'vitest';
import { importProblems, isImportPlan, planLines } from './importPlan';

describe('FR-SET-011 settings file section', () => {
  const plan = {
    changed_keys: ['metrics.followthrough_ms', 'ui.theme'],
    presets: { add: 2, skip: 1 },
    equipment: { add: 0, skip: 0 },
    dry_run: true,
  };

  it('fr_set_011_summary_lists_the_changed_keys_and_counts', () => {
    expect(isImportPlan(plan)).toBe(true);
    expect(isImportPlan({ changed_keys: [] })).toBe(false);
    expect(planLines(plan)).toEqual([
      '2 settings change: metrics.followthrough_ms, ui.theme',
      'Presets: 2 to add, 1 already stored',
      'Equipment profiles: 0 to add, 0 already stored',
    ]);
    // NFR-I18N-001: one thing has the singular form.
    expect(planLines({ ...plan, changed_keys: ['ui.theme'] })[0]).toBe('1 setting changes: ui.theme');
    expect(planLines({ ...plan, changed_keys: [] })[0]).toBe('No setting changes.');
  });

  it('fr_set_011_refused_import_shows_every_problem', () => {
    const body = {
      error: {
        code: 'invalid_args',
        message: 'The settings file has 2 problem(s)',
        details: { problems: ['settings: too small', 'presets[0]: no phase'] },
      },
    };
    expect(importProblems(new Error(JSON.stringify(body)))).toEqual([
      'settings: too small',
      'presets[0]: no phase',
    ]);
    expect(importProblems(new Error('plain text'))).toEqual(['plain text']);
  });
});
