// The differences between two JSON values.

const short = (value) => String(JSON.stringify(value)).slice(0, 200);

/** Each difference as `place: first value -> second value`. */
export function changes(before, after, place = '') {
  const bothObjects = [before, after].every((value) => typeof value === 'object' && value !== null);
  const sameKind = bothObjects && Array.isArray(before) === Array.isArray(after);
  if (!sameKind || (Array.isArray(before) && before.length !== after.length)) {
    return JSON.stringify(before) === JSON.stringify(after)
      ? []
      : [`${place}: ${short(before)} -> ${short(after)}`];
  }
  const keys = new Set([...Object.keys(before), ...Object.keys(after)]);
  return [...keys].flatMap((key) => changes(before[key], after[key], `${place}/${key}`));
}
