import { describe, expect, it } from 'vitest';
import {
  audioPresets,
  candidateDots,
  delayBounds,
  detectionFields,
  fieldPatch,
  fireKinds,
  fireModes,
  forcedGates,
  gateLabel,
  gatePatch,
  gates,
  parseField,
  reasonLabel,
  snippetPolicies,
} from './audioDetection';

describe('FR-SHOT-004 shot detection settings from the schema', () => {
  it('reads fields, fire kinds, gates and presets from the settings schema', () => {
    const fields = detectionFields();
    const hp = fields.find((field) => field.key === 'hp_hz');
    expect(hp).toMatchObject({ min: 0, max: 8000, defaultValue: 1000 });
    const confirm = fields.find((field) => field.key === 'confirm_window_ms');
    expect(confirm).toMatchObject({ group: 'shot', min: 10, max: 300, defaultValue: 60 });
    expect(fireKinds()).toEqual(['dry', 'live']);
    expect(fireModes()).toEqual(['dry', 'air', 'cartridge']);
    expect(gates().map((gate) => gate.name)).toEqual(['G1', 'G2', 'G3', 'G4', 'G5', 'G6', 'G7']);
    expect(gates().map((gate) => gate.key)).toEqual([
      'session',
      'level',
      'refractory',
      'aiming',
      'relative_level',
      'fingerprint',
      'recoil',
    ]);
    expect(delayBounds('live')).toEqual({ min: -20000, max: 20000 });
    expect(audioPresets()).toEqual(['standard', 'ultra_sensitive', 'live_cartridge', 'custom']);
    expect(snippetPolicies()).toEqual(['off', 'accepted', 'accepted+rejected']);
    expect(forcedGates('ultra_sensitive')).toEqual(['G4', 'G6']);
    expect(forcedGates('standard')).toEqual([]);
  });

  it('fr_shot_004_gives_each_gate_a_plain_name', () => {
    expect(gates().map((gate) => gateLabel(gate.key))).toEqual([
      'Only during a running session',
      'Sound is loud and sharp',
      'Wait the refractory time after a shot',
      'Gun aims at the target',
      'Not much quieter than my shots',
      'Sounds like a taught shot',
      'Target moves after the shot (recoil)',
    ]);
    // No plain name is a decision code.
    for (const gate of gates()) expect(gateLabel(gate.key)).not.toMatch(/^G[1-7]$/);
    expect(gateLabel('unknown')).toBe('unknown');
  });

  it('builds patches that switch the preset to custom', () => {
    expect(fieldPatch('audio', 'hp_hz', 500)).toEqual({ audio: { hp_hz: 500, preset: 'custom' } });
    expect(fieldPatch('shot', 'confirm_window_ms', 80)).toEqual({
      shot: { confirm_window_ms: 80 },
      audio: { preset: 'custom' },
    });
    expect(gatePatch('recoil', false)).toEqual({
      shot: { gates: { recoil: false } },
      audio: { preset: 'custom' },
    });
  });

  it('accepts only typed values inside the range', () => {
    expect(parseField('12.5', { min: 0, max: 40 })).toBe(12.5);
    expect(parseField('−1', { min: -5, max: 0 })).toBe(-1);
    expect(parseField('', { min: 0, max: 40 })).toBeNull();
    expect(parseField('41', { min: 0, max: 40 })).toBeNull();
    expect(parseField('abc', { min: 0, max: 40 })).toBeNull();
  });
});

describe('FR-SHOT-013 candidate dots', () => {
  it('places decisions on the meter, oldest first, with the reason in the tooltip', () => {
    const dots = candidateDots(
      [
        {
          id: 2,
          accepted: false,
          reason: 'Peak −27.0 dBFS is 15.0 dB below the recent shots median',
          reason_code: 'relative_level',
          level_dbfs: -27,
          snr_db: 38,
        },
        {
          id: 1,
          accepted: true,
          reason: 'Shot recorded',
          reason_code: null,
          level_dbfs: -12,
          similarity: 0.82,
        },
        { accepted: false, reason: 'Camera failed' },
      ],
      -80,
      0,
    );
    expect(dots).toHaveLength(2);
    expect(dots[0]).toMatchObject({ accepted: true, left: 85 });
    expect(dots[0].title).toBe('ACCEPTED · −12.0 dBFS · similarity 0.82');
    expect(dots[1].accepted).toBe(false);
    expect(dots[1].title).toContain('REJECTED: Too quiet (neighbour)');
    expect(dots[1].title).toContain('SNR 38.0 dB');
    expect(dots[1].title).toContain('15.0 dB below');
    expect(candidateDots(undefined, -80, 0)).toEqual([]);
    // FR-SHOT-015: the fire kind and the similarity to each taught fire kind.
    const [labelled] = candidateDots(
      [
        {
          accepted: true,
          reason: 'Shot recorded',
          level_dbfs: -12,
          fire_kind: 'dry',
          similarity: 0.91,
          similarity_dry: 0.91,
          similarity_live: 0.2,
        },
      ],
      -80,
      0,
    );
    expect(labelled.title).toBe(
      'ACCEPTED · −12.0 dBFS · Dry shot · similarity to the live shot 0.20 · similarity to the dry shot 0.91',
    );
    expect(reasonLabel('not_aiming')).toBe('Not aiming');
    expect(reasonLabel('unknown_code')).toBe('unknown_code');
    expect(reasonLabel(null)).toBe('Accepted');
  });
});
