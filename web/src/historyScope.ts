import { jsonCodec } from './viewSettings';
import { compareNames } from './nameOrder';

/**
 * Scope filters of the History session list (FR-REP-001, FR-HIST-001,
 * docs/13 §6). The values are a view setting of this browser
 * (`oosst.v1.view.history.scope`, docs/13 §1.1). An empty value does not
 * filter. The dates are local calendar days, `YYYY-MM-DD`; both ends of
 * the range are included.
 */
export interface HistoryScope {
  discipline: string;
  mode: string;
  from: string;
  to: string;
  /** Shooter id (FR-HIST-001); absent in values stored before it existed. */
  shooter?: string;
}

export const EMPTY_SCOPE: HistoryScope = { discipline: '', mode: '', from: '', to: '', shooter: '' };

/** The session fields that the scope filters use. */
export interface ScopedSession {
  discipline_id?: string | null;
  preset_id?: string | null;
  preset_name?: string | null;
  shooter_id?: string | null;
  started_utc: string;
}

const DAY = /^\d{4}-\d{2}-\d{2}$/;

export function isHistoryScope(value: unknown): value is HistoryScope {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) return false;
  const scope = value as Record<string, unknown>;
  return (
    typeof scope.discipline === 'string' &&
    typeof scope.mode === 'string' &&
    typeof scope.from === 'string' &&
    typeof scope.to === 'string' &&
    (scope.shooter === undefined || typeof scope.shooter === 'string') &&
    (scope.from === '' || DAY.test(scope.from)) &&
    (scope.to === '' || DAY.test(scope.to))
  );
}

export const scopeCodec = jsonCodec(isHistoryScope);

const pad = (value: number) => String(value).padStart(2, '0');

/** The local calendar day of a UTC time, `YYYY-MM-DD`. */
export function localDay(utc: string): string {
  const date = new Date(utc);
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
}

export function matchesScope(session: ScopedSession, scope: HistoryScope): boolean {
  if (scope.shooter && session.shooter_id !== scope.shooter) return false;
  if (scope.discipline && session.discipline_id !== scope.discipline) return false;
  if (scope.mode && session.preset_id !== scope.mode) return false;
  if (scope.from || scope.to) {
    const day = localDay(session.started_utc);
    if (scope.from && day < scope.from) return false;
    if (scope.to && day > scope.to) return false;
  }
  return true;
}

/**
 * True when each word of `search` is in one of the `texts` of a session,
 * in capital or small letters, and with or without the marks of a letter:
 * `ziga` finds `Žiga`. An id also matches with spaces in place of `_`, as
 * the list shows it.
 */
export function matchesSearch(search: string, texts: readonly (string | null | undefined)[]): boolean {
  const all = plain(texts.filter((text) => text).join(' '));
  const text = `${all} ${all.replace(/_/g, ' ')}`;
  return plain(search)
    .split(/\s+/)
    .every((word) => text.includes(word));
}

/** The small letters of a text without their marks. */
const plain = (text: string) => text.toLowerCase().normalize('NFD').replace(/\p{M}/gu, '');

export interface ScopeOption {
  id: string;
  label: string;
}

/**
 * The discipline and mode choices: the values of the listed sessions,
 * sorted by label. A discipline label comes from `names`, a mode label
 * from the stored preset name; else the label is the id. A selected value
 * that no session has any more, for example after a delete, stays a choice:
 * the filter still applies, so the list must show it.
 */
export function scopeOptions(
  sessions: readonly ScopedSession[],
  names: ReadonlyMap<string, string>,
  shooterNames: ReadonlyMap<string, string> = new Map(),
  selected: HistoryScope = EMPTY_SCOPE,
): { disciplines: ScopeOption[]; modes: ScopeOption[]; shooters: ScopeOption[] } {
  const disciplines = new Map<string, string>();
  const modes = new Map<string, string>();
  const shooters = new Map<string, string>();
  for (const session of sessions) {
    if (session.shooter_id)
      shooters.set(session.shooter_id, shooterNames.get(session.shooter_id) ?? session.shooter_id);
    if (session.discipline_id)
      disciplines.set(session.discipline_id, names.get(session.discipline_id) ?? session.discipline_id);
    if (session.preset_id && !modes.has(session.preset_id))
      modes.set(session.preset_id, session.preset_name || session.preset_id);
  }
  if (selected.shooter && !shooters.has(selected.shooter))
    shooters.set(selected.shooter, shooterNames.get(selected.shooter) ?? selected.shooter);
  if (selected.discipline && !disciplines.has(selected.discipline))
    disciplines.set(selected.discipline, names.get(selected.discipline) ?? selected.discipline);
  if (selected.mode && !modes.has(selected.mode)) modes.set(selected.mode, selected.mode);
  const sorted = (values: Map<string, string>) =>
    [...values].map(([id, label]) => ({ id, label })).sort((a, b) => compareNames(a.label, b.label));
  return { disciplines: sorted(disciplines), modes: sorted(modes), shooters: sorted(shooters) };
}
