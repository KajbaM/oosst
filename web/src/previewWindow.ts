/** The page of the camera preview in its own window (docs/17 §1). */
export const PREVIEW_PATH = '/preview';

/** The address of the preview window of one camera and target. */
export function previewHref(deviceId: string, targetId: string): string {
  return `${PREVIEW_PATH}?${new URLSearchParams({ camera: deviceId, target: targetId }).toString()}`;
}
