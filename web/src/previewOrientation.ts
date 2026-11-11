/** Mounting orientation and roll of a calibration version (docs/10 §3, §4.5). */
export interface PreviewOrientation {
  rotate: number;
  mirror_h: boolean;
  mirror_v: boolean;
  roll_deg: number;
}

/**
 * The CSS transform that shows a raw W×H preview in the oriented,
 * roll-corrected frame (docs/10 §3: the client transforms the preview
 * image with the same setting). CSS applies the functions from right to
 * left: mirror first, then the clockwise rotation and the roll. The roll
 * φ turns the image clockwise on the screen, because the aim is
 * R(−φ)·a_cam and the image y axis points down. A quarter turn shrinks
 * the image so that it fits the W×H frame.
 */
export function previewTransform(orientation: PreviewOrientation, width: number, height: number): string {
  const quarter = orientation.rotate === 90 || orientation.rotate === 270;
  const fit = quarter && width > 0 && height > 0 ? Math.min(width / height, height / width) : 1;
  const sx = (orientation.mirror_h ? -1 : 1) * fit;
  const sy = (orientation.mirror_v ? -1 : 1) * fit;
  return `rotate(${orientation.rotate + orientation.roll_deg}deg) scale(${sx}, ${sy})`;
}
