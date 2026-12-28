import { describe, expect, it } from 'vitest';
import { isSessionMemory, rememberedPreset, type SessionMemory } from './sessionMemory';

const memory: SessionMemory = {
  title: 'Evening practice',
  targetId: 'issf_10m_air_rifle',
  presetId: 'issf_10m_ar_qualification',
  defaultPreset: 'free_training',
  shooterId: 'shooter-1',
  disciplineId: '',
};

describe('session memory', () => {
  it('fr_ses_012_the_preset_of_the_last_session_comes_first', () => {
    expect(rememberedPreset(memory, 'free_training')).toBe('issf_10m_ar_qualification');
    expect(rememberedPreset(null, 'free_training')).toBeNull();
  });

  it('fr_ses_012_a_new_default_preset_takes_the_place_of_the_last_one', () => {
    expect(rememberedPreset(memory, 'custom_1')).toBeNull();
  });

  it('fr_ses_012_incomplete_stored_data_is_not_used', () => {
    expect(isSessionMemory(memory)).toBe(true);
    expect(isSessionMemory({ ...memory, targetId: undefined })).toBe(false);
    expect(isSessionMemory({ ...memory, shooterId: 5 })).toBe(false);
    expect(isSessionMemory(null)).toBe(false);
    expect(isSessionMemory('text')).toBe(false);
  });
});
