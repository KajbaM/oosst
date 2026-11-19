import type { MessageKey } from './i18n';
import { t } from './i18n';

/**
 * Simulator fault and noise events of the dev-mode controls (FR-SIM-003,
 * docs/19 §4.4). Each control posts one event to
 * `POST /api/v1/simulator/events`. The station validates the event with
 * the core scenario rules, so the UI does not repeat the ranges (A2).
 */
export type SimulatorEventType =
  | 'camera_disconnect'
  | 'microphone_disconnect'
  | 'audio_dropout'
  | 'clock_jump'
  | 'neighbour_shot'
  | 'handling_noise';

export interface SimulatorEventDefinition {
  type: SimulatorEventType;
  /** The event field that the control sets. */
  field: 'duration_s' | 'jump_ms' | 'db';
  label: MessageKey;
  parameter: MessageKey;
  /** The first value of the parameter field. */
  initial: number;
  step: number;
}

/** The delay from the click to the event, s. The simulated devices then see the event in time. */
export const SIMULATOR_EVENT_DELAY_S = 0.2;

export const SIMULATOR_EVENTS: readonly SimulatorEventDefinition[] = [
  {
    type: 'camera_disconnect',
    field: 'duration_s',
    label: 'sim.event.camera_disconnect',
    parameter: 'sim.parameter.duration',
    initial: 3,
    step: 0.1,
  },
  {
    type: 'microphone_disconnect',
    field: 'duration_s',
    label: 'sim.event.microphone_disconnect',
    parameter: 'sim.parameter.duration',
    initial: 3,
    step: 0.1,
  },
  {
    type: 'audio_dropout',
    field: 'duration_s',
    label: 'sim.event.audio_dropout',
    parameter: 'sim.parameter.duration',
    initial: 0.5,
    step: 0.1,
  },
  {
    type: 'clock_jump',
    field: 'jump_ms',
    label: 'sim.event.clock_jump',
    parameter: 'sim.parameter.jump',
    initial: 50,
    step: 1,
  },
  {
    // −26 dBFS is above the default trigger level and below the own shot.
    type: 'neighbour_shot',
    field: 'db',
    label: 'sim.event.neighbour_shot',
    parameter: 'sim.parameter.peak',
    initial: -26,
    step: 1,
  },
  {
    type: 'handling_noise',
    field: 'db',
    label: 'sim.event.handling_noise',
    parameter: 'sim.parameter.peak',
    initial: -20,
    step: 1,
  },
];

/** The request body of one event with the parameter `value`. */
export function simulatorEvent(type: SimulatorEventType, value: number): Record<string, number | string> {
  const definition = SIMULATOR_EVENTS.find((event) => event.type === type);
  if (!definition) throw new Error(t('sim.unknownSimulatorEvent', { type }));
  return { type, t_s: SIMULATOR_EVENT_DELAY_S, [definition.field]: value };
}
