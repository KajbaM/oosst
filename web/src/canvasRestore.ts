import { useSyncExternalStore } from 'react';

/**
 * The browser can lose the pixels of all canvases, for example when the
 * graphics driver starts again after a sleep of the device. It then gives an
 * empty canvas back and sends `contextrestored`. A picture that changes only
 * with its data must be drawn again (NFR-REL-018).
 */
let revision = 0;
const listeners = new Set<() => void>();

function restored(): void {
  revision += 1;
  for (const listener of listeners) listener();
}

const EVENT = 'contextrestored';

function subscribe(listener: () => void): () => void {
  // The event does not bubble, but the capture phase runs on the document.
  if (listeners.size === 0) document.addEventListener(EVENT, restored, true);
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
    if (listeners.size === 0) document.removeEventListener(EVENT, restored, true);
  };
}

/** A number that changes when the browser gives an empty canvas back. An effect that draws depends on it. */
export function useCanvasRevision(): number {
  return useSyncExternalStore(subscribe, () => revision);
}

/** A canvas for a cached layer. It is not in the document, so it needs its own listener. */
export function layerCanvas(): HTMLCanvasElement {
  const canvas = document.createElement('canvas');
  canvas.addEventListener(EVENT, restored);
  return canvas;
}
