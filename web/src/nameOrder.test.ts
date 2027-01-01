import { expect, it } from 'vitest';
import { byName, distinctName } from './nameOrder';
import { EMPTY_SCOPE, scopeOptions } from './historyScope';

const ORDER = ['ana', 'Črt', 'Lane 9', 'Lane 10', 'Špela', 'Tina', 'Zoja'];

it('fr_pro_001: a name with a letter outside ASCII is at its place in the alphabet', () => {
  const station = ['ana', 'Lane 10', 'Lane 9', 'Tina', 'Zoja', 'Črt', 'Špela'].map((name) => ({ name }));
  expect(byName(station).map((row) => row.name)).toEqual(ORDER);
  expect(station[1].name, 'the answer of the station does not change').toBe('Lane 10');
});

it('fr_hist_001: the filter lists of History have the same order', () => {
  const sessions = ORDER.map((name) => ({ shooter_id: name })).reverse();
  const { shooters } = scopeOptions(sessions as never, new Map(), new Map(), EMPTY_SCOPE);
  expect(shooters.map((option) => option.label)).toEqual(ORDER);
});

it('fr_pro_001 fr_pro_002: the time of the creation tells equal names apart', () => {
  const row = (id: string, name: string, created_utc: string) => ({ id, name, created_utc });
  const own = row('a', 'Default', '2026-12-01T10:00:00Z');
  const imported = row('b', 'Default', '2026-12-31T10:30:00Z');
  const rifle = row('c', 'Rifle', '2026-12-31T10:30:00Z');
  const all = [own, imported, rifle];
  expect(distinctName(rifle, all)).toBe('Rifle');
  expect(distinctName(own, all)).toBe(`Default (created ${new Date(own.created_utc).toLocaleString()})`);
  expect(distinctName(imported, all)).not.toBe(distinctName(own, all));
  expect(distinctName(own, [own, rifle])).toBe('Default');
});
