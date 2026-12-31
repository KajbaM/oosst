import { t } from './i18n';
import { resultShots, statisticsShots } from './shotNumbers';
import type { SessionSummary, Shot } from './types';

/**
 * The scope of the History session info panel (FR-PAR-007, docs/11 §4):
 * the result (match shots, else practice shots, FR-SCO-005) when the
 * session also has other shots, the session, one series, one phase (engine
 * run), or the shots ticked for the compare. Values: `result`, `session`, `series:<run>|<kind>|<index>`,
 * `phase:<run>`, `ticked`.
 */
export interface ScopeOption {
  value: string;
  label: string;
}

const seriesKey = (shot: Shot) => `${shot.run ?? 0}|${shot.kind ?? 'practice'}|${shot.series_index ?? 1}`;

type Phases = SessionSummary['phases'];

/**
 * The number and the name of the phase of the engine run `run`, for example
 * "2 (Match)". Two phases of a session can have the same name. A session
 * without a summary has only the number.
 */
export function phaseText(run: number, phases: Phases): string {
  const label = phases.find((phase) => phase.run === run)?.label;
  return label ? t('stats.phaseName', { phase: run + 1, label }) : String(run + 1);
}

/** The scopes of the valid shots, in shot order. */
export function scopeOptions(shots: Shot[], hasTicked: boolean, phases: Phases = []): ScopeOption[] {
  const valid = statisticsShots(shots);
  const series: ScopeOption[] = [];
  const inPhase: ScopeOption[] = [];
  for (const shot of valid) {
    const key = seriesKey(shot);
    if (!series.some((option) => option.value === `series:${key}`))
      series.push({
        value: `series:${key}`,
        label: t('stats.scope.series', {
          phase: phaseText(shot.run ?? 0, phases),
          kind: t(`shot.kind.${shot.kind ?? 'practice'}`),
          index: shot.series_index ?? 1,
        }),
      });
    const run = shot.run ?? 0;
    if (!inPhase.some((option) => option.value === `phase:${run}`))
      inPhase.push({
        value: `phase:${run}`,
        label: t('stats.scope.phase', { phase: phaseText(run, phases) }),
      });
  }
  // The result comes first: its totals are the totals of the session list.
  const result = resultShots(shots);
  const resultOption = {
    value: 'result',
    label: t('stats.scope.result', { kind: t(`shot.kind.${result[0]?.kind ?? 'practice'}`) }),
  };
  return [
    ...(result.length < valid.length ? [resultOption] : []),
    { value: 'session', label: t('stats.scope.session') },
    ...series,
    ...inPhase,
    ...(hasTicked ? [{ value: 'ticked', label: t('stats.scope.ticked') }] : []),
  ];
}

/** The valid shots of the scope `value`; an unknown value is the session. */
export function scopedShots(shots: Shot[], value: string, ticked: readonly number[]): Shot[] {
  const valid = statisticsShots(shots);
  if (value === 'ticked') return valid.filter((shot) => ticked.includes(shot.number));
  if (value.startsWith('series:')) return valid.filter((shot) => `series:${seriesKey(shot)}` === value);
  if (value.startsWith('phase:')) return valid.filter((shot) => `phase:${shot.run ?? 0}` === value);
  return value === 'result' ? resultShots(shots) : valid;
}
