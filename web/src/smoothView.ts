import { useEffect, useState } from 'react';
import { SMOOTH_ZOOM_MS, interpolateView, type ZoomView } from './zoom';

const sameView = (a: ZoomView, b: ZoomView) =>
  a.zoom === b.zoom && a.pan.x === b.pan.x && a.pan.y === b.pan.y;

/**
 * The view to draw (FR-PAR-003 smooth zoom). When `wanted` changes and
 * `animate` is true, the shown view moves to `wanted` in `SMOOTH_ZOOM_MS`.
 * Otherwise the shown view is `wanted` at once.
 */
export function useSmoothView(wanted: ZoomView, animate: boolean): ZoomView {
  const [target, setTarget] = useState(wanted);
  // `start` and `at` are times of animation frames; null before the first one.
  const [motion, setMotion] = useState<{
    from: ZoomView;
    start: number | null;
    at: number | null;
  } | null>(null);
  const viewOf = (moving: NonNullable<typeof motion>, to: ZoomView) =>
    interpolateView(moving.from, to, ((moving.at ?? 0) - (moving.start ?? 0)) / SMOOTH_ZOOM_MS);
  let current = motion;
  if (!sameView(target, wanted)) {
    // The new movement starts at the shown view. It keeps the frame time, so
    // a target that moves with each frame does not stop the movement.
    current = animate
      ? { from: motion ? viewOf(motion, target) : target, start: motion?.at ?? null, at: motion?.at ?? null }
      : null;
    setTarget(wanted);
    setMotion(current);
  }
  const moving = current !== null;
  useEffect(() => {
    if (!moving) return;
    let frame = 0;
    const step = (time: number) => {
      setMotion((last) => {
        if (!last) return null;
        const start = last.start ?? time;
        return time - start >= SMOOTH_ZOOM_MS ? null : { ...last, start, at: time };
      });
      frame = requestAnimationFrame(step);
    };
    frame = requestAnimationFrame(step);
    return () => cancelAnimationFrame(frame);
  }, [moving]);
  return current ? viewOf(current, wanted) : wanted;
}
