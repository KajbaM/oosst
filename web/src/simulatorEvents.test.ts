import { describe, expect, it } from 'vitest';
import { SIMULATOR_EVENTS, simulatorEvent } from './simulatorEvents';

describe('FR-SIM-003 simulator events', () => {
  it('fr_sim_003_controls_cover_each_fault_and_noise_event', () => {
    expect(SIMULATOR_EVENTS.map((event) => event.type)).toEqual([
      'camera_disconnect',
      'microphone_disconnect',
      'audio_dropout',
      'clock_jump',
      'neighbour_shot',
      'handling_noise',
    ]);
    // The noise levels are above the default trigger level, so the station decides on them.
    expect(SIMULATOR_EVENTS.find((event) => event.type === 'neighbour_shot')?.initial).toBe(-26);
    expect(SIMULATOR_EVENTS.find((event) => event.type === 'handling_noise')?.initial).toBe(-20);
  });

  it('fr_sim_003_event_body_has_the_delay_and_the_parameter', () => {
    expect(simulatorEvent('camera_disconnect', 3)).toEqual({
      type: 'camera_disconnect',
      t_s: 0.2,
      duration_s: 3,
    });
    expect(simulatorEvent('clock_jump', -40)).toEqual({ type: 'clock_jump', t_s: 0.2, jump_ms: -40 });
    expect(simulatorEvent('neighbour_shot', -26)).toEqual({ type: 'neighbour_shot', t_s: 0.2, db: -26 });
  });
});
