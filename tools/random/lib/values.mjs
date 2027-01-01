// Wrong and extreme values, and the random changes of a correct message.

// `JSON.rawJSON` keeps an integer that a JavaScript number cannot hold.
const INTEGERS = ['9223372036854775807', '-9223372036854775808', '18446744073709551615'];

export const WRONG_VALUES = [
  null,
  true,
  false,
  0,
  -1,
  1,
  2 ** 31,
  2 ** 53,
  ...INTEGERS.map((text) => JSON.rawJSON(text)),
  1e308,
  -1e308,
  1e-308,
  0.1,
  '',
  ' ',
  'x',
  'x'.repeat(5000),
  '\u0000',
  'Šošić ♥',
  '../../etc/passwd',
  "' OR 1=1 --",
  '2026-13-45',
  '1',
  'NaN',
  [],
  {},
  [null],
  [[]],
  { a: { b: [] } },
];

/** Texts that are not a correct JSON object. */
export const BROKEN_JSON = ['', '{', 'null', '[]', '['.repeat(50_000), '{"a":1,"a":2}'];

const isObject = (value) => typeof value === 'object' && value !== null && !JSON.isRawJSON(value);

/** A copy of `value` with one random change: a field is missing, added, or has a wrong value. */
export function mutate(random, value) {
  if (Array.isArray(value)) return mutateList(random, value);
  if (!isObject(value)) return random.pick(WRONG_VALUES);
  const copy = { ...value };
  const keys = Object.keys(copy);
  const choice = random.next();
  if (keys.length === 0 || choice < 0.05) copy.extra = random.pick(WRONG_VALUES);
  else if (choice < 0.15) delete copy[random.pick(keys)];
  else {
    const key = random.pick(keys);
    copy[key] = random.chance(0.8) ? mutate(random, copy[key]) : random.pick(WRONG_VALUES);
  }
  return copy;
}

function mutateList(random, list) {
  const choice = random.next();
  if (list.length === 0 || choice < 0.3) return random.pick(WRONG_VALUES);
  const copy = [...list];
  const index = random.below(copy.length);
  if (choice < 0.4) copy.splice(index, 1);
  else if (choice < 0.5)
    return Array(random.pick([2, 50]))
      .fill(copy)
      .flat();
  else copy[index] = mutate(random, copy[index]);
  return copy;
}
