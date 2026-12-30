import { boundsAt, defaultAt, enumAt } from './settingsSchema';
import type { GroupOverlayKind, InterpolatedStyle } from './targetRenderer';
import { boolCodec, enumCodec, jsonCodec, numberCodec, useViewSetting } from './viewSettings';

/**
 * The view settings that the target view and its panel "Display options"
 * share (docs/13 §1.1). Each hook reads the same stored value, so a change
 * in the panel shows on the target at once.
 */

const interpolatedCodec = enumCodec<InterpolatedStyle>(['hidden', 'dashed', 'solid']);
export const OVERLAYS = enumAt<GroupOverlayKind>('display.group_overlay');
const overlayCodec = jsonCodec(
  (value): value is GroupOverlayKind[] =>
    Array.isArray(value) && value.every((item) => OVERLAYS.includes(item as GroupOverlayKind)),
);
export const pauseBounds = boundsAt('live.auto_replay.pause_ms');
export const speedPctBounds = boundsAt('live.auto_replay.speed_pct');

/** The previous trace behind the present one. */
export const useGhostTrace = () =>
  useViewSetting('live', 'ghost', boolCodec, defaultAt<boolean>('display.ghost_previous'));

/** The replay after each shot (FR-PAR-001). */
export const useAutoReplay = () =>
  useViewSetting('live', 'auto_replay', boolCodec, defaultAt<boolean>('live.auto_replay.enabled'));

export const useAutoReplayPause = () =>
  useViewSetting(
    'live',
    'auto_replay_pause_ms',
    numberCodec(pauseBounds.min, pauseBounds.max),
    defaultAt<number>('live.auto_replay.pause_ms'),
  );

export const useAutoReplaySpeed = () =>
  useViewSetting(
    'live',
    'auto_replay_speed_pct',
    numberCodec(speedPctBounds.min, speedPctBounds.max),
    defaultAt<number>('live.auto_replay.speed_pct'),
  );

export const useSmoothZoom = () =>
  useViewSetting('live', 'smooth_zoom', boolCodec, defaultAt<boolean>('display.smooth_zoom'));

/** How the target shows the segments over missing samples. */
export const useInterpolatedStyle = () =>
  useViewSetting(
    'live',
    'show_interpolated',
    interpolatedCodec,
    defaultAt<InterpolatedStyle>('display.show_interpolated'),
  );

/** The parts of the group overlay. */
export const useGroupOverlays = () =>
  useViewSetting(
    'live',
    'group_overlay',
    overlayCodec,
    defaultAt<GroupOverlayKind[]>('display.group_overlay'),
  );
