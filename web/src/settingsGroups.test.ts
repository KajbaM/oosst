import { afterEach, describe, expect, it } from 'vitest';
import {
  bannerGroup,
  DEFAULT_SETTINGS_GROUP,
  groupForKey,
  isSettingsHash,
  readinessGroup,
  SETTINGS_GROUP_KEY,
  SETTINGS_GROUP_VIEW,
  SETTINGS_GROUPS,
  settingsGroupCodec,
  settingsGroupFromHash,
  settingsHash,
  settingsOfHiddenGroups,
  shownGroup,
  visibleGroups,
} from './settingsGroups';
import { hasMessage } from './i18n';
import { readView, viewKey, writeView } from './viewSettings';

describe('FR-SET-013 settings groups', () => {
  afterEach(() => localStorage.clear());

  it('fr_set_013 has seven groups in setup order, each with a label and a help text', () => {
    expect(SETTINGS_GROUPS).toEqual([
      'camera',
      'detection',
      'calibration',
      'sound',
      'display',
      'library',
      'station',
    ]);
    expect(DEFAULT_SETTINGS_GROUP).toBe('camera');
    for (const group of SETTINGS_GROUPS) {
      expect(hasMessage(`settings.nav.${group}`)).toBe(true);
      expect(hasMessage(`settings.nav.${group}.help`)).toBe(true);
    }
  });

  it('fr_set_013 reads the group of a settings hash', () => {
    expect(settingsGroupFromHash('#settings/sound')).toBe('sound');
    expect(settingsGroupFromHash('#settings/station')).toBe('station');
    expect(settingsGroupFromHash('#settings')).toBeNull();
    expect(settingsGroupFromHash('#settings/nothing')).toBeNull();
    expect(settingsGroupFromHash('#tools/lens')).toBeNull();
    expect(settingsGroupFromHash('')).toBeNull();
    expect(isSettingsHash('#settings')).toBe(true);
    expect(isSettingsHash('#settings/library')).toBe(true);
    expect(isSettingsHash('#settingsx')).toBe(false);
    expect(isSettingsHash('#tools')).toBe(false);
    for (const group of SETTINGS_GROUPS) expect(settingsGroupFromHash(settingsHash(group))).toBe(group);
  });

  it('fr_ui_008 the simple mode has no tab for a group without a basic setting', () => {
    expect(visibleGroups('simple')).toEqual([
      'camera',
      'calibration',
      'sound',
      'display',
      'library',
      'station',
    ]);
    expect(visibleGroups('advanced')).toEqual([...SETTINGS_GROUPS]);
    // A link or a stored value of a hidden group shows a visible group.
    expect(shownGroup('simple', 'detection')).toBe('calibration');
    // The score display is a basic setting (FR-SCO-010).
    expect(shownGroup('simple', 'display')).toBe('display');
    expect(shownGroup('simple', 'sound')).toBe('sound');
    expect(shownGroup('advanced', 'display')).toBe('display');
    // The settings of the hidden groups stay in the count (A10).
    expect(settingsOfHiddenGroups('simple')).toEqual(
      expect.arrayContaining(['kf.q', 'detector.fusion', 'gate.radius_pct', 'trace.gap_break_ms']),
    );
    expect(settingsOfHiddenGroups('advanced')).toEqual([]);
  });

  it('fr_set_013 moves the selection with the arrow keys, Home and End', () => {
    const groups = SETTINGS_GROUPS;
    expect(groupForKey(groups, 'camera', 'ArrowDown')).toBe('detection');
    expect(groupForKey(groups, 'camera', 'ArrowRight')).toBe('detection');
    expect(groupForKey(groups, 'camera', 'ArrowUp')).toBe('station');
    expect(groupForKey(groups, 'station', 'ArrowDown')).toBe('camera');
    expect(groupForKey(groups, 'sound', 'ArrowLeft')).toBe('calibration');
    expect(groupForKey(groups, 'sound', 'Home')).toBe('camera');
    expect(groupForKey(groups, 'sound', 'End')).toBe('station');
    expect(groupForKey(groups, 'sound', 'Enter')).toBeNull();
    expect(groupForKey([], 'sound', 'ArrowDown')).toBeNull();
  });

  it('fr_set_013 opens the group that fixes a readiness item or a banner', () => {
    expect(readinessGroup('camera')).toBe('camera');
    expect(readinessGroup('microphone')).toBe('sound');
    expect(readinessGroup('calibration')).toBe('calibration');
    expect(readinessGroup('disk')).toBe('station');
    expect(bannerGroup('camera')).toBe('camera');
    expect(bannerGroup('calibration')).toBe('calibration');
    expect(bannerGroup('microphone')).toBeNull();
  });

  it('fr_set_013 keeps the group of this browser under oosst.v1.view.settings.group', () => {
    expect(viewKey(SETTINGS_GROUP_VIEW, SETTINGS_GROUP_KEY)).toBe('oosst.v1.view.settings.group');
    writeView(SETTINGS_GROUP_VIEW, SETTINGS_GROUP_KEY, settingsGroupCodec, 'library');
    expect(localStorage.getItem('oosst.v1.view.settings.group')).toBe('library');
    expect(
      readView(SETTINGS_GROUP_VIEW, SETTINGS_GROUP_KEY, settingsGroupCodec, DEFAULT_SETTINGS_GROUP),
    ).toBe('library');
    // A stored value that is not valid gives the default (FR-UI-002).
    localStorage.setItem('oosst.v1.view.settings.group', 'nonsense');
    expect(
      readView(SETTINGS_GROUP_VIEW, SETTINGS_GROUP_KEY, settingsGroupCodec, DEFAULT_SETTINGS_GROUP),
    ).toBe('camera');
  });
});
