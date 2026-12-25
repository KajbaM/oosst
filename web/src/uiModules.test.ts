import { describe, expect, it } from 'vitest';
import apTarget from '../../data/targets/issf_10m_air_pistol.json';
import { defaultAt, enumAt, settingAt } from './settingsSchema';
import { actionFor, comboFromEvent, defaultBindings, resolveBindings } from './shortcuts';
import { appendStart } from './targetRenderer';
import { TraceSegments } from './traceSegments';
import type { Target, TraceSegment } from './types';
import { boolCodec, enumCodec, numberCodec, viewKey } from './viewSettings';
import { autoZoom, fitZoom, nextFitMode, ringAt, ringZoom } from './zoom';

const target = apTarget as unknown as Target;
const key = (key: string, extra: Partial<KeyboardEvent> = {}) => ({
  key,
  code: '',
  ctrlKey: false,
  metaKey: false,
  altKey: false,
  shiftKey: false,
  ...extra,
});

describe('FR-UI-002 view settings', () => {
  it('stores keys under oosst.v1.view and validates values', () => {
    expect(viewKey('live', 'zoom_mode')).toBe('oosst.v1.view.live.zoom_mode');
    expect(boolCodec.parse('true')).toBe(true);
    expect(boolCodec.parse('yes')).toBeUndefined();
    expect(numberCodec(0, 4, [0.5, 1]).parse('2')).toBeUndefined();
    expect(numberCodec(0, 4, [0.5, 1]).parse('0.5')).toBe(0.5);
    expect(enumCodec(['a', 'b']).parse('c')).toBeUndefined();
  });
  it('reads nested schema defaults (A3)', () => {
    expect(defaultAt('display.zoom')).toBe('fit_black');
    expect(defaultAt('ui.footer.calibration_age_warn_days')).toBe(14);
    expect(defaultAt('live.replay_loop.before_ms')).toBe(3000);
    expect(enumAt('calibration.nudge_step_mm')).toEqual([0.1, 0.25, 0.5, 1, 2]);
    expect(enumAt('display.group_overlay')).toContain('r50');
    expect(settingAt('live.auto_replay.speed_pct')?.maximum).toBe(400);
  });
});

describe('FR-UI-003 shortcuts', () => {
  it('normalises key combinations', () => {
    expect(comboFromEvent(key(' '))).toBe('Space');
    expect(comboFromEvent(key('z'))).toBe('Z');
    expect(comboFromEvent(key('?', { shiftKey: true }))).toBe('?');
    expect(comboFromEvent(key('ArrowUp', { shiftKey: true }))).toBe('Shift+ArrowUp');
    expect(comboFromEvent(key('ń', { altKey: true, code: 'KeyN' }))).toBe('Alt+N');
    expect(comboFromEvent(key('Shift', { shiftKey: true }))).toBeNull();
  });
  it('maps the docs/13 defaults and overrides', () => {
    const bindings = defaultBindings();
    expect(actionFor(bindings, 'Space')).toBe('replay');
    expect(actionFor(bindings, '0')).toBe('zoom_ring_10');
    expect(actionFor(bindings, 'F2')).toBe('distance_mode');
    expect(actionFor(resolveBindings({ zoom_cycle: ['X'] }), 'Z')).toBeNull();
  });
});

describe('FR-LIVE-001 zoom', () => {
  it('frames fit modes and rings from the target definition', () => {
    expect(fitZoom(target, 'fit_scoring')).toBe(1);
    expect(fitZoom(target, 'fit_black')).toBeCloseTo(155.5 / 59.5, 6);
    expect(fitZoom(target, 'fit_card')).toBeLessThan(1);
    expect(ringZoom(target, 10)).toBeCloseTo(155.5 / 11.5, 6);
    expect(ringZoom(target, 42)).toBeNull();
    expect(ringAt(target, 0)).toBe(10);
    expect(ringAt(target, 100)).toBeNull();
    expect(nextFitMode('auto')).toBe('fit_card');
  });
  it('auto zoom keeps the zoom inside the hysteresis band', () => {
    const black = fitZoom(target, 'fit_black');
    expect(autoZoom(target, black, null)).toBe(black);
    const tight = autoZoom(target, black, 1);
    expect(tight).toBeGreaterThan(black);
    expect(autoZoom(target, tight, 1.2)).toBe(tight);
    expect(autoZoom(target, tight, 60)).toBeLessThan(black);
  });
});

describe('FR-LIVE-002 trace layer append', () => {
  const segment = (t: number, color = '#29a34a'): TraceSegment => ({
    from: { x_mm: t, y_mm: 0, t_us: t, seq: t, break_before: false },
    to: { x_mm: t + 1, y_mm: 0, t_us: t + 1, seq: t + 1, break_before: false },
    color,
  });
  it('appends only when the drawn trace is a prefix', () => {
    const drawn = TraceSegments.of([segment(0), segment(1)]);
    const next = (...segments: TraceSegment[]) => TraceSegments.of(segments);
    expect(appendStart(TraceSegments.EMPTY, drawn)).toBe(0);
    expect(appendStart(drawn, next(segment(0), segment(1), segment(2)))).toBe(2);
    expect(appendStart(drawn, next(segment(0), segment(1, '#f2c230'), segment(2)))).toBe(-1);
    expect(appendStart(drawn, next(segment(1), segment(2)))).toBe(-1);
  });
});
