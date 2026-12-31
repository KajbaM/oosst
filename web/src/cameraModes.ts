import type { CameraFrameRate, CameraModes, CameraModeSetting } from './types';

/** The frame rate of the list that the mode has, or `undefined`. */
export function rateOf(rates: CameraFrameRate[], mode: CameraModeSetting | null) {
  return rates.find(
    (rate) =>
      mode &&
      rate.interval_numerator * mode.interval_denominator ===
        rate.interval_denominator * mode.interval_numerator,
  );
}

export function formatOf(modes: CameraModes | null, fourcc: string | undefined) {
  return modes?.formats.find((format) => format.fourcc === fourcc);
}

export function sizeOf(modes: CameraModes | null, mode: CameraModeSetting | null) {
  return formatOf(modes, mode?.fourcc)?.sizes.find(
    (size) => size.width === mode?.width && size.height === mode?.height,
  );
}

/**
 * The mode after the user selected another format or another size
 * (FR-CAP-002). It keeps the size and the frame rate of `mode` when the
 * camera has them. Else it takes the nearest size, and the highest frame
 * rate that the USB link can move. `null` when the format has no mode.
 */
export function changedMode(modes: CameraModes, mode: CameraModeSetting): CameraModeSetting | null {
  const distance = (size: { width: number; height: number }) =>
    Math.abs(size.width - mode.width) + Math.abs(size.height - mode.height);
  const sizes = (formatOf(modes, mode.fourcc)?.sizes ?? []).filter((size) => size.frame_rates.length > 0);
  const [size] = [...sizes].sort((a, b) => distance(a) - distance(b) || b.width - a.width);
  if (!size) return null;
  const fitting = size.frame_rates.filter((rate) => rate.bandwidth?.level !== 'insufficient');
  const rates = fitting.length > 0 ? fitting : size.frame_rates;
  const rate = rateOf(rates, mode) ?? [...rates].sort((a, b) => b.fps - a.fps)[0];
  return {
    fourcc: mode.fourcc,
    width: size.width,
    height: size.height,
    interval_numerator: rate.interval_numerator,
    interval_denominator: rate.interval_denominator,
  };
}
