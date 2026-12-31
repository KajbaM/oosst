import { expect, it } from 'vitest';
import { byName } from './nameOrder';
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
