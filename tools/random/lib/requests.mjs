// A correct request for each route. The tests then change it at random.

const TARGETS = ['issf_10m_air_pistol', 'issf_10m_air_rifle'];
const SCOPES = ['from_shot', 'series', 'session', 'from_now'];
const TIMES = [0, 1, -1, 500, 1000, 5000, 60_000, 2 ** 31, 2 ** 53]
  .map(String)
  .concat(['9223372036854775807', '-9223372036854775808', '9223372036854775']);
const QUERY_NAMES = [
  'control_ms',
  'shots',
  'before_ms',
  'after_ms',
  'from',
  'to',
  'limit',
  'cursor',
  'grouping',
  'max_points',
  'target_id',
  'include_archived',
  'hz',
  'device_id',
  'shooter_id',
  'discipline_id',
  'metric',
  'fps',
  'width',
  'overlay',
  'format',
  'window_s',
  'downsample',
  'scope',
];
const QUERY_VALUES = [
  '',
  ' ',
  '0',
  '-1',
  '1',
  '1,2,3',
  '1e308',
  'NaN',
  'true',
  'Šošić',
  'x'.repeat(3000),
  ...TIMES,
];

/** The ids that the station knows now. Each list has at least one wrong id. */
export class KnownIds {
  constructor(client) {
    this.client = client;
    this.lists = {};
  }

  async refresh() {
    const ids = (list) => (Array.isArray(list) ? list : []).map((item) => item.id).filter(Boolean);
    const get = (path) => this.client.get(path);
    this.lists = {
      sessions: ids(await get('history/sessions')),
      shooters: ids((await get('shooters'))?.shooters),
      targets: ids(await get('targets')),
      presets: ids(await get('presets')),
      equipment: ids((await get('equipment'))?.equipment),
      'calibration-profiles': ids((await get('calibration-profiles'))?.profiles),
    };
    this.epoch = (await get('info'))?.epoch;
  }

  pick(random, kind) {
    const list = this.lists[kind] ?? [];
    return list.length > 0 ? random.pick(list) : 'x';
  }
}

/** The correct body of a write route, or `{}` for a route without a body. */
export async function correctBody(random, ids, client, { method, path }) {
  const id = (kind) => ids.pick(random, kind);
  const target = () => random.pick(TARGETS);
  const scope = () => random.pick(SCOPES);
  const shot = { shot_number: random.pick([1, 1, 2, 3]) };
  const position = { x_mm: random.millimetres(20), y_mm: random.millimetres(20) };
  // A target, a preset or a settings file goes back to the station with a change.
  const stored = async (from) => (await client.get(from)) ?? {};
  const bodies = {
    'POST session': () => ({
      title: 'random',
      target_id: target(),
      input_mode: random.pick(['simulator', 'camera']),
      preset: id('presets'),
      notes: '',
      tags: ['a'],
      conditions: { wind: 'x' },
      overrides: {},
    }),
    'POST session/action': () => sessionAction(random, target()),
    'POST session/correct-shot': () => ({ ...shot, ...position, scope: scope() }),
    'POST session/zero': () => ({
      change: random.chance(0.5)
        ? { kind: 'nudge', direction: random.pick(['up', 'left']), step_mm: random.pick([1, 0.1, 1e300, -5]) }
        : { kind: 'set', ...position },
      scope: scope(),
    }),
    'PATCH sessions/{id}': () => ({ title: 't', notes: 'n', tags: [], shooter_id: null }),
    'POST sessions/{id}/annotations': () => ({ text: 'note', shot_number: 1 }),
    'PATCH sessions/{id}/annotations/{annotation_id}': () => ({ text: 'other' }),
    'POST sessions/{id}/correct-shot': () => ({ ...shot, ...position, scope: scope() }),
    'POST sessions/{id}/shot-delay': () => ({
      delay_us: random.pick([0, 1000, 50_000, 2 ** 40, -5000]),
      fire_kind: random.pick(['live', 'dry', null]),
    }),
    'POST sessions/{id}/exclude-shot': () => ({ ...shot, excluded: random.chance(0.5) }),
    'POST sessions/{id}/set-kind': () => ({ ...shot, kind: random.pick(['sighter', 'match', 'practice']) }),
    'POST sessions/{id}/recalibrate': () => ({
      ...shot,
      scope: scope(),
      change: random.pick([{ roll_deg: 1 }, { roll_deg: 1e308 }, { s_locked: 2 }, { s_locked: 1e-300 }, {}]),
    }),
    'POST sessions/{id}/recompute': () => ({ params: { control_time_ms: 1000 } }),
    'PUT settings/trace': () => ({ outside_hold_ms: 1000 }),
    'PATCH settings/app': () =>
      random.pick([
        { metrics: { control_time_ms: 900 } },
        { detect: { min_confidence: 0.5 } },
        { trace: { smoothing: 0.5 } },
        { audio: { rel_margin_db: 20 } },
        { sensors: { enabled: random.chance(0.5) } },
        { station: { lane_name: 'lane' } },
      ]),
    'POST settings/import': () => stored('settings/export?equipment=true'),
    'PUT settings/camera': () => ({ device_id: 'oosst-sim-camera' }),
    'PUT devices/cameras/{id}/mode': () => ({ width: 640, height: 480, fps: 100, fourcc: 'MJPG' }),
    'PUT devices/cameras/{id}/calibration/zero': () => ({ target_id: target(), zero_x_mm: 1, zero_y_mm: 1 }),
    'POST devices/cameras/{id}/calibration/scale': () => ({ target_id: target() }),
    'PUT devices/cameras/{id}/controls/{control_id}': () => ({ value: 3 }),
    'POST audio/start': () => ({ device_id: 'oosst-sim-microphone', threshold_dbfs: -30 }),
    'PUT audio/threshold': () => ({ threshold_dbfs: -30 }),
    'PUT audio/preset': () => ({ preset: 'standard' }),
    'POST audio/what-if': () => ({ audio: { max_rise_ms: 5, rel_margin_db: 20 } }),
    'POST audio/fingerprint/teach': () => ({ fire_kind: random.pick(['live', 'dry']) }),
    'POST shooters': () => ({ name: 'shooter' }),
    'PATCH shooters/{id}': () => ({ name: 'other', archived: random.chance(0.5) }),
    'POST equipment': () => ({ name: 'gun' }),
    'PATCH equipment/{id}': () => ({ name: 'other' }),
    'PUT equipment/current': () => ({ id: id('equipment') }),
    'PATCH calibration-profiles/current': () => ({ target_id: target(), roll_deg: 1 }),
    'POST calibration/wizard': () => ({ target_id: target() }),
    'POST simulator/events': () => simulatorEvent(random),
    'POST pairing/start': () => ({ role: 'coach' }),
    'POST pairing/complete': () => ({ pin: '123456', client_id: 'random', client_name: 'random' }),
    'POST data/delete-sessions': () => ({ confirm: 'DELETE' }),
    'POST targets': () => stored(`targets/${id('targets')}`),
    'POST targets/import': () => stored(`targets/${id('targets')}/export`),
    'PATCH targets/{id}': () => stored(`targets/${id('targets')}`),
    'POST presets': () => stored(`presets/${id('presets')}`),
    'POST presets/import': () => stored(`presets/${id('presets')}/export`),
    'PATCH presets/{id}': () => stored(`presets/${id('presets')}`),
  };
  return (await bodies[`${method} ${path.replace('/api/v1/', '')}`]?.()) ?? {};
}

function simulatorEvent(random) {
  const sound = { t_s: 1, db: -20 };
  const gap = { t_s: 1, duration_s: 0.5 };
  return random.pick([
    { type: 'neighbour_shot', ...sound },
    { type: 'handling_noise', ...sound },
    { type: 'camera_disconnect', ...gap },
    { type: 'microphone_disconnect', ...gap },
    { type: 'audio_dropout', ...gap },
    { type: 'sensor_disconnect', ...gap },
    { type: 'sensor_drop', ...gap },
    { type: 'clock_jump', t_s: 1, jump_ms: 100 },
  ]);
}

function sessionAction(random, target) {
  const shot = { shot_id: random.pick([0, 1, 2]) };
  return random.pick([
    { name: 'session.start', args: {} },
    { name: 'session.pause', args: {} },
    { name: 'session.resume', args: {} },
    { name: 'session.preview', args: { on: true } },
    { name: 'session.preview', args: { on: false } },
    { name: 'session.sighter', args: { on: random.chance(0.5) } },
    { name: 'session.phase.next', args: {} },
    { name: 'session.cancel', args: {} },
    { name: 'session.discard', args: { confirm: true } },
    { name: 'session.discard.undo', args: {} },
    { name: 'sim.shot', args: {} },
    { name: 'sim.shot', args: {} },
    { name: 'shot.undo', args: {} },
    { name: 'shot.delete', args: shot },
    { name: 'shot.restore', args: shot },
    { name: 'shot.exclude', args: shot },
    { name: 'shot.include', args: shot },
    { name: 'shot.set_kind', args: { ...shot, kind: 'sighter' } },
    { name: 'calib.nudge', args: { dx_mm: 1, dy_mm: 0.5 } },
    { name: 'calib.last_shot', args: { x_mm: 1, y_mm: 1, scope: 'session' } },
    { name: 'target.swap', args: { target_id: target } },
    { name: 'annotation.add', args: { text: 'note' } },
  ]);
}

/** A query for a `GET` route: usually the parameters that the route reads, else any. */
export function randomQuery(random, ids, path) {
  const time = () => random.pick(TIMES);
  const date = () =>
    random.pick(['2026-12-01T00:00:00Z', 'x', '9999-12-31T23:59:59Z', '-0001-01-01T00:00:00Z']);
  const queries = {
    'history/sessions/{id}/traces': () => ({
      shots: random.pick(['1', '1,2,3', '2', ',', '1,1,1', '99999999999']),
      before_ms: time(),
      after_ms: time(),
    }),
    'history/sessions/{id}/metrics': () => ({ control_ms: time() }),
    'history/sessions/{id}/shots/{number}': () => ({ control_ms: time() }),
    'history/sessions/{id}/episodes/{number}': () => ({ control_ms: time() }),
    'history/results': () => ({ from: date(), to: date() }),
    'sessions/{id}/aim': () => ({ t_from_us: time(), t_to_us: time() }),
    'sessions/{id}/streams/{stream_id}/chunks': () => ({ t_from_us: time(), t_to_us: time() }),
    'sessions/{id}/stats': () => ({
      scope: random.pick(['session', 'series:1', 'series:99999999999', 'phase:1', 'x', '']),
      control_ms: time(),
    }),
    sessions: () => ({
      limit: time(),
      q: random.pick(['%', '_', '"', 'f*', 'a'.repeat(5000)]),
      cursor: random.pick(['x', '', 'eyJ']),
    }),
    'live/aim': () => ({ epoch: ids.epoch ?? 'x', from_seq: time(), to_seq: time() }),
    'simulator/truth': () => ({ from_ms: time(), to_ms: time(), step_ms: time() }),
    'audio/envelope': () => ({ since_us: time() }),
    'calibration-profiles/current': () => ({ target_id: random.pick(TARGETS) }),
    readiness: () => ({ target_id: random.pick([...TARGETS, 'x', '']) }),
  };
  const known = queries[path.replace('/api/v1/', '')];
  if (known && random.chance(0.8)) return new URLSearchParams(known()).toString();
  const any = Array.from({ length: random.pick([0, 1, 1, 2, 3]) }, () => [
    random.pick(QUERY_NAMES),
    random.pick(QUERY_VALUES),
  ]);
  return new URLSearchParams(any).toString();
}

/** The path of a route with a value for each parameter, sometimes a wrong one. */
export function fillPath(random, ids, path) {
  const segments = path.split('/');
  const kind = segments.find((segment) => ids.lists[segment]);
  return segments
    .map((segment) => {
      if (!segment.startsWith('{')) return segment;
      if (random.chance(0.12)) {
        return random.pick([
          'x',
          '..',
          '%2e%2e%2f',
          '%00',
          '%C5%A0',
          '-1',
          '9'.repeat(20),
          'a'.repeat(3000),
          '%20',
        ]);
      }
      if (segment === '{number}') return random.pick(['1', '1', '2', '0', '-1', '99999999999']);
      if (segment === '{id}' && segments.includes('cameras')) return 'oosst-sim-camera';
      if (segment === '{id}' && kind) return encodeURIComponent(ids.pick(random, kind));
      return random.pick(['x', '1', 'exposure', 'live', 'dry']);
    })
    .join('/');
}
