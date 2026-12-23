import { describe, expect, it } from 'vitest';
import { dialogPreset } from './newSessionPreset';

const presets = [{ id: 'free_training' }, { id: 'issf_10m_ap_qualification' }, { id: 'custom_1' }];

describe('dialogPreset', () => {
  it('fr_ses_001_the_dialog_starts_with_the_default_session_preset', () => {
    expect(dialogPreset(null, 'custom_1', presets)).toBe('custom_1');
    expect(dialogPreset('issf_10m_ap_qualification', 'custom_1', presets)).toBe('issf_10m_ap_qualification');
  });

  it('fr_ses_001_a_deleted_preset_is_not_used', () => {
    expect(dialogPreset('custom_2', 'custom_1', presets)).toBe('custom_1');
    expect(dialogPreset(null, 'custom_2', presets)).toBe('free_training');
    expect(dialogPreset(null, 'custom_1', [])).toBe('free_training');
  });
});
