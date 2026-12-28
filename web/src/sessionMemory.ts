import { jsonCodec, useViewSetting } from './viewSettings';

/**
 * The choices of the last session that this browser created
 * (FR-SES-012, docs/13 §4). The New session dialog starts with them, also
 * after a reload or a restart of the station. The input source is not here:
 * each dialog starts with the camera. The notes, tags and conditions belong
 * to one session (FR-SES-008), and the station keeps the equipment profile.
 */
export interface SessionMemory {
  title: string;
  targetId: string;
  presetId: string;
  /** The value of `session.default_preset` at that time. */
  defaultPreset: string;
  shooterId: string;
  disciplineId: string;
}

const FIELDS: readonly (keyof SessionMemory)[] = [
  'title',
  'targetId',
  'presetId',
  'defaultPreset',
  'shooterId',
  'disciplineId',
];

export function isSessionMemory(value: unknown): value is SessionMemory {
  if (typeof value !== 'object' || value === null) return false;
  const memory = value as Record<string, unknown>;
  return FIELDS.every((field) => typeof memory[field] === 'string');
}

const codec = jsonCodec((value: unknown): value is SessionMemory | null => isSessionMemory(value));

export function useSessionMemory(): [SessionMemory | null, (memory: SessionMemory) => void] {
  return useViewSetting<SessionMemory | null>('live', 'last_session', codec, null);
}

/**
 * The preset of the last session. A later change of the station setting
 * `session.default_preset` takes its place.
 */
export function rememberedPreset(memory: SessionMemory | null, setting: string): string | null {
  return memory && memory.defaultPreset === setting ? memory.presetId : null;
}
