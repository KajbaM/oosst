import type { PresetSummary } from './types';

/** The built-in preset that each station has. */
const FREE_TRAINING = 'free_training';

/**
 * The preset that the New session dialog selects (FR-SES-001): the choice
 * of the user, else the station setting `session.default_preset`. A preset
 * that is not in `presets`, for example a deleted custom preset, is not
 * used. Before the list is read, the dialog shows free training.
 */
export function dialogPreset(
  chosen: string | null,
  setting: string,
  presets: readonly Pick<PresetSummary, 'id'>[],
): string {
  const known = (id: string | null): id is string => presets.some((preset) => preset.id === id);
  if (known(chosen)) return chosen;
  return known(setting) ? setting : FREE_TRAINING;
}
