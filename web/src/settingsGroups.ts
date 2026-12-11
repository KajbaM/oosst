import { enumCodec } from './viewSettings';

/**
 * The groups of the Settings view (FR-SET-013, docs/13 §7). The view shows
 * one group at a time. The order is the setup order: first the camera and
 * the vision, then the sound, then the scoring, the library and the station.
 */
export const SETTINGS_GROUPS = [
  'camera',
  'detection',
  'calibration',
  'sound',
  'display',
  'library',
  'station',
] as const;

export type SettingsGroup = (typeof SETTINGS_GROUPS)[number];

/** The group that a new browser shows first. */
export const DEFAULT_SETTINGS_GROUP: SettingsGroup = 'camera';

/** The view setting `oosst.v1.view.settings.group` keeps the last group of this browser. */
export const SETTINGS_GROUP_VIEW = 'settings';
export const SETTINGS_GROUP_KEY = 'group';
export const settingsGroupCodec = enumCodec(SETTINGS_GROUPS);

const HASH_PREFIX = '#settings';

/** Whether the hash is a Settings link: `#settings` or `#settings/<group>`. */
export function isSettingsHash(hash: string): boolean {
  return hash === HASH_PREFIX || hash.startsWith(`${HASH_PREFIX}/`);
}

/** The group of a `#settings/<group>` hash, or null for each other hash and an unknown group. */
export function settingsGroupFromHash(hash: string): SettingsGroup | null {
  if (!hash.startsWith(`${HASH_PREFIX}/`)) return null;
  return settingsGroupCodec.parse(hash.slice(HASH_PREFIX.length + 1)) ?? null;
}

/** The hash of a group, for example `#settings/sound`. */
export function settingsHash(group: SettingsGroup): string {
  return `${HASH_PREFIX}/${group}`;
}

/**
 * The group that a key selects in the vertical tab list (WAI-ARIA tabs
 * pattern). The arrow keys move to the next or the previous group and wrap.
 * Home and End go to the first and the last group. A narrow screen shows
 * the list as a row, so the left and right arrows also work. Each other
 * key gives null.
 */
export function groupForKey(
  groups: readonly SettingsGroup[],
  current: SettingsGroup,
  key: string,
): SettingsGroup | null {
  if (groups.length === 0) return null;
  const index = Math.max(0, groups.indexOf(current));
  switch (key) {
    case 'ArrowDown':
    case 'ArrowRight':
      return groups[(index + 1) % groups.length];
    case 'ArrowUp':
    case 'ArrowLeft':
      return groups[(index + groups.length - 1) % groups.length];
    case 'Home':
      return groups[0];
    case 'End':
      return groups[groups.length - 1];
    default:
      return null;
  }
}

/** The group that fixes a readiness item that is not ready (docs/13 §3). */
export function readinessGroup(item: 'camera' | 'microphone' | 'calibration' | 'disk'): SettingsGroup {
  switch (item) {
    case 'camera':
      return 'camera';
    case 'microphone':
      return 'sound';
    case 'calibration':
      return 'calibration';
    case 'disk':
      return 'station';
  }
}

/** The group of the "Open settings" action of a banner, or null for a banner without that action. */
export function bannerGroup(id: string): SettingsGroup | null {
  if (id === 'camera') return 'camera';
  if (id === 'calibration') return 'calibration';
  return null;
}
