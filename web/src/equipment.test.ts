import { describe, expect, it } from 'vitest';
import { equipmentState, parseProjectile, setCurrentEquipment } from './equipment';

describe('projectile override field', () => {
  it('gives null for an empty field', () => {
    expect(parseProjectile('')).toEqual({ value: null });
    expect(parseProjectile('  ')).toEqual({ value: null });
  });

  it('accepts a value more than 0 mm and 20 mm or less', () => {
    expect(parseProjectile('4.5')).toEqual({ value: 4.5 });
    expect(parseProjectile(' 5.6 ')).toEqual({ value: 5.6 });
    expect(parseProjectile('20')).toEqual({ value: 20 });
  });

  it('refuses zero, negative, too large and non-numeric values', () => {
    for (const text of ['0', '-1', '20.01', 'abc', 'Infinity']) {
      expect(parseProjectile(text)).toEqual({ error: 'equipment.projectileInvalid' });
    }
  });
});

describe('current equipment store', () => {
  it('increases the generation only when the user selects a profile', () => {
    const start = equipmentState().generation;
    setCurrentEquipment({ id: 'a', name: 'Air pistol' });
    expect(equipmentState()).toEqual({ current: { id: 'a', name: 'Air pistol' }, generation: start });
    setCurrentEquipment({ id: 'a', name: 'Air pistol 2' });
    expect(equipmentState()).toEqual({ current: { id: 'a', name: 'Air pistol 2' }, generation: start });
    setCurrentEquipment({ id: 'b', name: 'Air rifle' }, true);
    expect(equipmentState()).toEqual({ current: { id: 'b', name: 'Air rifle' }, generation: start + 1 });
  });

  it('keeps the same state object when nothing changes', () => {
    setCurrentEquipment({ id: 'c', name: 'Other' });
    const before = equipmentState();
    setCurrentEquipment({ id: 'c', name: 'Other' });
    expect(equipmentState()).toBe(before);
  });
});
