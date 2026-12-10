/**
 * The replay playhead at an animation frame (FR-REP-002, docs/design/13).
 *
 * The replay reads `performance.now()` in each animation frame. It does not
 * use the time stamp that the browser gives to the frame callback. In a loaded
 * Windows 11 VM that time stamp stayed the same for more than 1.5 s, and it
 * was up to 1.4 s behind `performance.now()`. The playhead then stopped, or
 * moved back before the start of the loop window. The elapsed time is also
 * never less than zero, so the playhead never moves back before its origin.
 *
 * @param originUs  The playhead at the start of the playback, in µs.
 * @param startedMs The `performance.now()` value at the start of the playback.
 * @param frameMs   The `performance.now()` value in the animation frame.
 * @param speed     The replay speed (1 = real time).
 */
export function playheadAt(originUs: number, startedMs: number, frameMs: number, speed: number): number {
  return originUs + Math.max(0, frameMs - startedMs) * 1000 * speed;
}
