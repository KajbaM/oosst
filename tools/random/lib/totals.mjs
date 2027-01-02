// The rules that connect the shots of a session, its totals and the views of
// the History. Each function reports a defect when a rule does not hold.

/** The fields of a shot that the live state and the library share. */
const FIELDS = [
  'id',
  'target_id',
  'number',
  'display_number',
  'x_mm',
  'y_mm',
  'score_int',
  'score_tenths',
  'inner_ten',
  'counted_int',
  'counted_tenths',
  'series_index',
  'status',
  'kind',
  'excluded_reason',
];

const json = (value) => JSON.stringify(value);
/** The library stores a position with a smaller type (A8). */
const plain = (value) =>
  Number.isInteger(value) || typeof value !== 'number' ? value : Number(value.toFixed(3));
const row = (shot) => FIELDS.map((field) => plain(shot[field] ?? null));

/** `[shots, points, tenths]` of a list of shots. */
const sum = (shots) =>
  shots.reduce(
    ([count, points, tenths], shot) => [count + 1, points + shot.counted_int, tenths + shot.counted_tenths],
    [0, 0, 0],
  );

const isValid = (shot) => shot.status === 'valid';

/** The totals of the summary for each kind with shots. */
function summaryTotals(session) {
  const kinds = Object.entries(session.summary?.by_kind ?? {}).filter(([, total]) => total.shots > 0);
  return Object.fromEntries(
    kinds.sort().map(([kind, total]) => [kind, [total.shots, total.total_int, total.total_tenths]]),
  );
}

/** The totals, the numbers and the counted values must agree with the shots. */
export function checkTotals(report, session, where) {
  if (!session.summary) return;
  const { shots, summary } = session;
  const kinds = [...new Set(shots.filter(isValid).map((shot) => shot.kind))].sort();
  const want = Object.fromEntries(
    kinds.map((kind) => [kind, sum(shots.filter((shot) => isValid(shot) && shot.kind === kind))]),
  );
  const have = summaryTotals(session);
  if (json(want) !== json(have))
    report.defect(
      `${where}: the totals are not the sum of the shots`,
      `shots ${json(want)}, summary ${json(have)}`,
    );
  for (const shot of shots) {
    const counts = isValid(shot) && !shot.out_of_window;
    if (counts && (shot.score_int !== shot.counted_int || shot.score_tenths !== shot.counted_tenths))
      report.defect(`${where}: a valid shot does not count its score`, json(row(shot)));
    if ((shot.status === 'deleted') !== (shot.display_number == null))
      report.defect(`${where}: the number of a shot does not agree with its status`, json(row(shot)));
  }
  for (const status of ['deleted', 'excluded']) {
    const count = shots.filter((shot) => shot.status === status).length;
    const given = summary[`${status}_shots`] ?? 0;
    if (given !== count) report.defect(`${where}: wrong number of ${status} shots`, `${given}, not ${count}`);
  }
}

/** Two states of one session must have the same shots and totals. */
export function checkSame(report, first, second, what) {
  const [a, b] = [first.shots.map(row), second.shots.map(row)];
  if (json(a) !== json(b)) {
    const other = a.flatMap((one, index) =>
      json(one) === json(b[index]) ? [] : [`${json(one)} | ${json(b[index])}`],
    );
    report.defect(
      `${what}: other shots`,
      `${a.length} and ${b.length} shots, ${other.slice(0, 3).join('; ')}`,
    );
  } else if (json(summaryTotals(first)) !== json(summaryTotals(second)))
    report.defect(`${what}: other totals`, `${json(summaryTotals(first))} | ${json(summaryTotals(second))}`);
}

/** The mean radius of the group on the target of the last shot, as the Progress page shows it. */
function meanRadius(shots) {
  if (shots.length === 0) return 0;
  const target = shots.at(-1).target_id;
  const group = shots.filter((shot) => shot.target_id === target);
  const mean = (values) => values.reduce((total, value) => total + value, 0) / values.length;
  const [x, y] = [mean(group.map((shot) => shot.x_mm)), mean(group.map((shot) => shot.y_mm))];
  return mean(group.map((shot) => Math.hypot(shot.x_mm - x, shot.y_mm - y)));
}

/**
 * The list of the History and the Progress page must show the result of the
 * session: its match shots, else its practice shots. The list also shows
 * the sighters of a session that has no other shot.
 */
export async function checkViews(report, client, id, session) {
  const good = session.shots.filter((shot) => isValid(shot) && shot.kind !== 'calibration');
  const kind = ['match', 'practice'].find((one) => good.some((shot) => shot.kind === one));
  for (const view of ['progress', 'sessions']) {
    const entry = (await client.get(`history/${view}`))?.find((one) => one.id === id);
    if (!entry) {
      report.defect(`history/${view} does not have the session`, id);
      continue;
    }
    const list = view === 'sessions';
    const result = good.filter((shot) => (kind ? shot.kind === kind : list));
    const given = list ? entry.analysis : entry;
    const have = [list ? given.shots : given.result_shots, given.total_int, given.total_tenths];
    const want = sum(result);
    if (json(have) !== json(want))
      report.defect(`history/${view}: other result than the session`, `${json(have)}, not ${json(want)}`);
    const series = given.series_tenths.reduce((total, one) => total + one, 0);
    if (kind && series !== want[2])
      report.defect(
        `history/${view}: the series are not the total`,
        `${json(given.series_tenths)}, not ${want[2]}`,
      );
    if (list) continue;
    if (entry.shots !== good.length)
      report.defect('history/progress: wrong number of shots', `${entry.shots}, not ${good.length}`);
    const radius = meanRadius(result);
    if (Math.abs((entry.mean_radius_mm ?? 0) - radius) > 1e-6)
      report.defect('history/progress: wrong mean radius', `${entry.mean_radius_mm}, not ${radius}`);
  }
  report.count('checked views');
}
