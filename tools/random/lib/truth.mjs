// Compares the shots of a camera session with the shots of the simulator.

/** A shot of the session belongs to a shot of the simulator up to this time difference. */
const SAME_SHOT_MS = 60;
/**
 * The station takes one shot for each aiming run. The next run needs this
 * time outside the target (FR-TRK-002, `trace.outside_hold_ms` and a margin).
 */
const OUTSIDE_MS = 1700;
/** The first and the last time of a session, in which a test does not check a shot. */
const EDGE_MS = 1500;

/**
 * Ends the session of the station and reads the ground truth of its time.
 * All times are ms from the start of the session. Returns `null` when the
 * station has no session.
 */
export async function endSession({ client }) {
  const live = await client.get('session');
  const origin = (await client.get('simulator'))?.session_origin_us;
  await client.command('session.end');
  const ended = await client.get('session');
  if (!live || origin == null || !ended) return null;
  const length = Math.floor(live.elapsed_us / 1000);
  const from = Math.floor(origin / 1000);
  const truth = await client.get(`simulator/truth?from_ms=${from}&to_ms=${from + length}&step_ms=1`);
  if (!truth) return null;
  return {
    origin,
    length,
    truth,
    fired: truth.shots.map((shot) => (shot.t_us - origin) / 1000),
    shots: ended.shots.map((shot) => ({
      ...shot,
      ms: shot.t_us / 1000,
      error_mm: positionError(shot, origin, truth),
    })),
    sounds: ended.sound_events ?? [],
  };
}

/** The distance in mm to the true aim at the time of the shot, or `null` without a position. */
function positionError(shot, origin, { path }) {
  const index = Math.round((shot.t_us + origin - path.from_us) / path.step_us);
  const [x, y] = [path.x_mm[index], path.y_mm[index]];
  return shot.x_mm == null || x === undefined ? null : Math.hypot(shot.x_mm - x, shot.y_mm - y);
}

/** True when one of the other times is the same shot. */
export const sameShot = (time, others) => others.some((other) => Math.abs(time - other) <= SAME_SHOT_MS);

/** True when the time is not at the start or at the end of the session. */
export const inside = (time, length) => time > EDGE_MS && time < length - EDGE_MS;

/**
 * True when the aim was outside the target for a sufficient time between the
 * former shot and the shot at `time`. A stopped station does not see it.
 */
export function newAim(truth, former, time, stalls = []) {
  if (!(former > 0)) return true;
  let seen = 0;
  for (let ms = Math.round(former); ms < time; ms += 1) {
    const stopped = stalls.some(({ start, duration_s }) => ms >= start && ms < start + duration_s * 1000);
    if (truth.path.phase[ms] === 'off_target' && !stopped) seen += 1;
  }
  return seen >= OUTSIDE_MS;
}
