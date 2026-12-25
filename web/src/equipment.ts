import { useSyncExternalStore } from 'react';
import type { MessageKey } from './i18n';
import type { GunType } from './types';

/** Values of `gun_type` in the order of docs/16 §4.1. */
export const GUN_TYPES: GunType[] = [
  'air_pistol',
  'air_rifle',
  'pistol_22',
  'rifle_22',
  'pistol_cf',
  'other',
];

/** Limits of the projectile override (docs/17 §4.3): more than 0 mm, 20 mm or less. */
export const PROJECTILE_MAX_MM = 20;

/**
 * Reads the projectile override field. An empty field gives `null`: the
 * discipline sets the projectile. A value out of the docs/17 §4.3 range
 * gives the key of the error message.
 */
export function parseProjectile(text: string): { value: number | null } | { error: MessageKey } {
  const trimmed = text.trim();
  if (trimmed === '') return { value: null };
  const value = Number(trimmed);
  if (!Number.isFinite(value) || value <= 0 || value > PROJECTILE_MAX_MM) {
    return { error: 'equipment.projectileInvalid' };
  }
  return { value };
}

/** The current equipment profile. The settings pages show its name. */
export interface CurrentEquipment {
  id: string;
  name: string;
}

/**
 * State of the current equipment profile. `generation` increases when the
 * user selects a different profile or imports a settings file, so the
 * settings sections read their values again.
 */
export interface EquipmentState {
  current: CurrentEquipment | null;
  generation: number;
}

let state: EquipmentState = { current: null, generation: 0 };
const listeners = new Set<() => void>();

/** Stores the current profile. Set `selected` after the user selects a profile. */
export function setCurrentEquipment(current: CurrentEquipment | null, selected = false): void {
  const same = current?.id === state.current?.id && current?.name === state.current?.name;
  if (same && !selected) return;
  state = { current, generation: state.generation + (selected ? 1 : 0) };
  listeners.forEach((listener) => listener());
}

/** An import replaced the settings: the settings sections read them again (FR-SET-011). */
export function settingsReplaced(): void {
  state = { ...state, generation: state.generation + 1 };
  listeners.forEach((listener) => listener());
}

export function equipmentState(): EquipmentState {
  return state;
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** The current equipment profile and its generation. */
export function useEquipment(): EquipmentState {
  return useSyncExternalStore(subscribe, equipmentState);
}
