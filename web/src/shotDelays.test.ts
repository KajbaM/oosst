import { describe, expect, it } from 'vitest';
import { sessionFireKinds, shotFireKind, storedShotDelay } from './shotDelays';

describe('FR-PAR-014 shot delay of each fire kind', () => {
  it('fr_par_014_gives_each_shot_its_fire_kind', () => {
    expect(shotFireKind({ fire_mode: 'dry' })).toBe('dry');
    expect(shotFireKind({ fire_mode: 'air' })).toBe('live');
    expect(shotFireKind({ fire_mode: 'cartridge' })).toBe('live');
    // A shot without a fire mode is live, as on the station.
    expect(shotFireKind({})).toBe('live');
  });

  it('fr_par_014_history_has_one_delay_input_for_each_fire_kind_of_the_session', () => {
    expect(sessionFireKinds([{ fire_mode: 'dry' }, { fire_mode: 'air' }, { fire_mode: 'dry' }])).toEqual([
      'live',
      'dry',
    ]);
    expect(sessionFireKinds([{ fire_mode: 'dry' }])).toEqual(['dry']);
    expect(sessionFireKinds([])).toEqual([]);
  });

  it('fr_par_014_older_session_with_one_delay', () => {
    expect(storedShotDelay({ shot_delays_us: { dry: 0, live: 20000 } }, 'live')).toBe(20000);
    expect(storedShotDelay({ shot_delays_us: { dry: 0, live: 20000 } }, 'dry')).toBe(0);
    expect(storedShotDelay({ shot_delay_us: 1000 }, 'dry')).toBe(1000);
    expect(storedShotDelay({}, 'live')).toBe(0);
  });
});
