/**
 * Schedules the computation of the live trace view (NFR-PERF-005).
 *
 * Aim events can arrive faster than the display refresh, so the view is
 * computed at most once per animation frame. When no view shows the live
 * trace (Settings, History, Tools, Diagnostics), only the status footer
 * reads it. The view is then computed at most once per `backgroundMs`, so a
 * running session does not render the whole page at the display rate.
 */
export interface TraceRefresh {
  /** Asks for a computation of the view. */
  request(): void;
  /** Sets whether a view shows the live trace. A view that becomes visible computes on the next frame. */
  setVisible(visible: boolean): void;
  /** Cancels the pending computation. Later requests do nothing. */
  dispose(): void;
}

export interface TraceRefreshOptions {
  compute: () => void;
  visible: boolean;
  backgroundMs: number;
  requestFrame?: (callback: () => void) => number;
  cancelFrame?: (handle: number) => void;
}

export function createTraceRefresh(options: TraceRefreshOptions): TraceRefresh {
  const requestFrame =
    options.requestFrame ?? ((callback: () => void) => window.requestAnimationFrame(callback));
  const cancelFrame = options.cancelFrame ?? ((handle: number) => window.cancelAnimationFrame(handle));
  let visible = options.visible;
  let disposed = false;
  let frame = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;

  const clearTimer = () => {
    if (timer !== undefined) clearTimeout(timer);
    timer = undefined;
  };
  const run = () => {
    frame = 0;
    if (!disposed) options.compute();
  };
  const scheduleFrame = () => {
    clearTimer();
    if (!frame) frame = requestFrame(run);
  };
  const request = () => {
    if (disposed || frame) return;
    if (visible) {
      scheduleFrame();
    } else if (timer === undefined) {
      timer = setTimeout(() => {
        timer = undefined;
        if (!disposed) scheduleFrame();
      }, options.backgroundMs);
    }
  };

  return {
    request,
    setVisible(next) {
      const shown = next && !visible;
      visible = next;
      if (shown && !disposed) scheduleFrame();
    },
    dispose() {
      disposed = true;
      clearTimer();
      if (frame) cancelFrame(frame);
      frame = 0;
    },
  };
}
