import { useRef, useState, type MouseEvent, type PointerEvent, type RefObject } from 'react';
import { LOGICAL_SIZE, type ViewGeometry } from './targetRenderer';
import type { Correction } from './targetScene';
import type { AimPoint, Target } from './types';
import { toLogical, type TargetZoom } from './useTargetZoom';
import { DOUBLE_TAP_MS, isDoubleTap, pinchStep, ringAt, TAP_SLOP_PX, type Tap } from './zoom';

/**
 * The mouse, pen and finger gestures of the target canvas (FR-PAR-003,
 * FR-UI-007): drag, pinch, double tap, rubber band, double click on a ring,
 * and the position of a shot correction.
 */
export function useTargetPointer({
  view,
  target,
  correction,
  geometry,
}: {
  view: TargetZoom;
  target: Target | null;
  correction: Correction | null | undefined;
  /** The drawing transform of the last frame. */
  geometry: RefObject<ViewGeometry>;
}) {
  const correcting = useRef(false);
  const pointers = useRef(new Map<number, { x: number; y: number }>());
  // Rubber-band zoom (FR-PAR-003): the start of a Shift + drag (CSS px from the
  // canvas corner) and the rectangle to show (CSS px in the target stage).
  const bandStart = useRef<{ id: number; x: number; y: number } | null>(null);
  const [band, setBand] = useState<{ left: number; top: number; width: number; height: number } | null>(null);
  // Touch gestures (FR-UI-007): the open tap, the last tap and the type of the last pointer.
  const tapStart = useRef<(Tap & { id: number }) | null>(null);
  const lastTap = useRef<Tap | null>(null);
  const lastPointerType = useRef('mouse');

  /** Pointer position in nominal target millimetres. */
  function toTarget(event: PointerEvent<HTMLCanvasElement> | MouseEvent<HTMLCanvasElement>): AimPoint {
    const bounds = event.currentTarget.getBoundingClientRect();
    const { centerX, centerY, scale } = geometry.current;
    const x = ((event.clientX - bounds.left) * LOGICAL_SIZE) / bounds.width;
    const y = ((event.clientY - bounds.top) * LOGICAL_SIZE) / bounds.height;
    return { x_mm: (x - centerX) / scale, y_mm: -(y - centerY) / scale };
  }
  function onDoubleClick(event: MouseEvent<HTMLCanvasElement>) {
    // A double tap resets the zoom (FR-UI-007): ignore the double click of a touch.
    if (lastPointerType.current === 'touch') return;
    // FR-PAR-003: double-click a ring zooms to it; the background resets.
    const point = toTarget(event);
    const ring = target ? ringAt(target, Math.hypot(point.x_mm, point.y_mm)) : null;
    if (ring === null) view.fitTarget();
    else view.zoomToRing(ring);
  }
  function onPointerDown(event: PointerEvent<HTMLCanvasElement>) {
    // The other buttons open the menu of the browser or scroll (FR-PAR-003).
    if (event.button !== 0) return;
    lastPointerType.current = event.pointerType;
    // Shift + drag with a mouse or a pen draws a rubber band (FR-PAR-003).
    if (!correction && event.shiftKey && event.pointerType !== 'touch' && pointers.current.size === 0) {
      const bounds = event.currentTarget.getBoundingClientRect();
      bandStart.current = {
        id: event.pointerId,
        x: event.clientX - bounds.left,
        y: event.clientY - bounds.top,
      };
      event.currentTarget.setPointerCapture(event.pointerId);
      return;
    }
    // A tap has one touch pointer only. A second pointer starts a pinch.
    tapStart.current =
      event.pointerType === 'touch' && pointers.current.size === 0
        ? { id: event.pointerId, t_ms: event.timeStamp, x: event.clientX, y: event.clientY }
        : null;
    pointers.current.set(event.pointerId, { x: event.clientX, y: event.clientY });
    event.currentTarget.setPointerCapture(event.pointerId);
    correcting.current = Boolean(correction) && pointers.current.size === 1;
    if (correcting.current) correction?.onPoint(toTarget(event));
  }
  function onPointerMove(event: PointerEvent<HTMLCanvasElement>) {
    const start = bandStart.current;
    if (start?.id === event.pointerId) {
      const canvas = event.currentTarget;
      const bounds = canvas.getBoundingClientRect();
      const x = event.clientX - bounds.left;
      const y = event.clientY - bounds.top;
      setBand({
        left: canvas.offsetLeft + Math.min(start.x, x),
        top: canvas.offsetTop + Math.min(start.y, y),
        width: Math.abs(x - start.x),
        height: Math.abs(y - start.y),
      });
      return;
    }
    const previous = pointers.current.get(event.pointerId);
    if (!previous) return;
    const tap = tapStart.current;
    if (tap?.id === event.pointerId && Math.hypot(event.clientX - tap.x, event.clientY - tap.y) > TAP_SLOP_PX)
      tapStart.current = null;
    if (correcting.current && pointers.current.size === 1) {
      correction?.onPoint(toTarget(event));
      return;
    }
    correcting.current = false;
    const bounds = event.currentTarget.getBoundingClientRect();
    const other = [...pointers.current.entries()].find(([id]) => id !== event.pointerId)?.[1];
    if (other) {
      // Pinch (FR-UI-007): zoom about the midpoint, and pan with the midpoint.
      const step = pinchStep(
        toLogical(bounds, previous.x, previous.y),
        toLogical(bounds, event.clientX, event.clientY),
        toLogical(bounds, other.x, other.y),
      );
      if (step) view.pinchZoom(step.ratio, step.from, step.to);
    } else {
      view.moveView(
        ((event.clientX - previous.x) * LOGICAL_SIZE) / bounds.width,
        ((event.clientY - previous.y) * LOGICAL_SIZE) / bounds.height,
      );
    }
    pointers.current.set(event.pointerId, { x: event.clientX, y: event.clientY });
  }
  function onPointerUp(event: PointerEvent<HTMLCanvasElement>) {
    const band = bandStart.current;
    if (band?.id === event.pointerId) {
      bandStart.current = null;
      setBand(null);
      event.currentTarget.releasePointerCapture(event.pointerId);
      const bounds = event.currentTarget.getBoundingClientRect();
      view.zoomToBand(bounds, band, { x: event.clientX - bounds.left, y: event.clientY - bounds.top });
      return;
    }
    correcting.current = false;
    pointers.current.delete(event.pointerId);
    event.currentTarget.releasePointerCapture(event.pointerId);
    // A double tap resets the zoom and the pan (FR-UI-007).
    const start = tapStart.current;
    tapStart.current = null;
    if (start?.id !== event.pointerId || correction) return;
    // A long press is not a tap.
    if (event.timeStamp - start.t_ms > DOUBLE_TAP_MS) {
      lastTap.current = null;
      return;
    }
    const tap = { t_ms: event.timeStamp, x: event.clientX, y: event.clientY };
    if (isDoubleTap(lastTap.current, tap)) {
      lastTap.current = null;
      view.fitTarget();
    } else lastTap.current = tap;
  }
  function onPointerCancel(event: PointerEvent<HTMLCanvasElement>) {
    if (bandStart.current?.id === event.pointerId) {
      bandStart.current = null;
      setBand(null);
    }
    pointers.current.delete(event.pointerId);
    tapStart.current = null;
  }
  return {
    /** The rectangle of the open rubber band (CSS px in the target stage). */
    band,
    handlers: {
      onDoubleClick: correction ? undefined : onDoubleClick,
      onPointerDown,
      onPointerMove,
      onPointerUp,
      onPointerCancel,
    },
  };
}
