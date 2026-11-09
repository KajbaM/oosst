import { describe, expect, it } from 'vitest';
import { t } from './i18n';

describe('message catalogue', () => {
  it('replaces the named arguments of a message', () => {
    expect(t('shooters.editLabel', { name: 'Ana' })).toBe('Edit Ana');
    expect(t('shooters.summary', { hand: 'Left', eye: 'Right' })).toBe('Hand: Left · Eye: Right');
  });

  it('keeps an argument that has no value', () => {
    expect(t('shooters.editLabel')).toBe('Edit {name}');
  });
});
