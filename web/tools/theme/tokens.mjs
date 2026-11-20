// One-time token migration (FR-UI-006, docs/13 §12). Run from `web/`:
//   node tools/theme/tokens.mjs
// It finds each colour literal in the style sheets of `src/`, writes the
// tokens with a dark and a light value to `src/theme.css`, and replaces each
// literal with `var(--token)`. Keep it for review; it is not part of the build.
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join, relative } from 'node:path';

const SRC = 'src';
const THEME = join(SRC, 'theme.css');
const LITERAL =
  /#[0-9a-fA-F]{8}\b|#[0-9a-fA-F]{6}\b|#[0-9a-fA-F]{4}\b|#[0-9a-fA-F]{3}\b|rgba?\([^)]*\)|(?<![\w-])(?:white|black)(?![\w-])/g;

function sheets(folder) {
  return readdirSync(folder, { withFileTypes: true }).flatMap((entry) => {
    const path = join(folder, entry.name);
    if (entry.isDirectory()) return entry.name === 'generated' ? [] : sheets(path);
    return entry.name.endsWith('.css') && path !== THEME ? [path] : [];
  });
}

function parse(text) {
  const named = { white: [255, 255, 255, 1], black: [0, 0, 0, 1] };
  if (named[text]) return named[text];
  if (text.startsWith('#')) {
    let hex = text.slice(1);
    if (hex.length <= 4) hex = [...hex].map((c) => c + c).join('');
    const n = (i) => parseInt(hex.slice(i, i + 2), 16);
    return [n(0), n(2), n(4), hex.length === 8 ? n(6) / 255 : 1];
  }
  const parts = text
    .replace(/rgba?\(|\)/g, '')
    .split(/[\s,/]+/)
    .filter(Boolean);
  const alpha =
    parts[3] === undefined ? 1 : parts[3].endsWith('%') ? parseFloat(parts[3]) / 100 : parseFloat(parts[3]);
  return [Number(parts[0]), Number(parts[1]), Number(parts[2]), alpha];
}

function hsl([r, g, b]) {
  const [R, G, B] = [r / 255, g / 255, b / 255];
  const max = Math.max(R, G, B);
  const min = Math.min(R, G, B);
  const l = (max + min) / 2;
  if (max === min) return [0, 0, l];
  const d = max - min;
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
  const h = max === R ? (G - B) / d + (G < B ? 6 : 0) : max === G ? (B - R) / d + 2 : (R - G) / d + 4;
  return [h * 60, s, l];
}

function css([h, s, l], alpha) {
  const body = `${Math.round(h)} ${Math.round(s * 100)}% ${Math.round(l * 100)}%`;
  return alpha < 1 ? `hsl(${body} / ${Number(alpha.toFixed(3))})` : `hsl(${body})`;
}

const HUES = [
  [15, 'red'],
  [40, 'orange'],
  [50, 'amber'],
  [65, 'yellow'],
  [90, 'lime'],
  [150, 'green'],
  [175, 'teal'],
  [200, 'cyan'],
  [250, 'blue'],
  [290, 'violet'],
  [335, 'magenta'],
  [361, 'red'],
];
const hueName = (h) => HUES.find(([limit]) => h < limit)[1];

const found = new Map(); // literal (lower case) -> token
const tokens = new Map(); // token -> { dark, light }
for (const path of sheets(SRC)) {
  for (const literal of readFileSync(path, 'utf8').match(LITERAL) ?? []) {
    const key = literal.toLowerCase().replace(/\s+/g, ' ');
    if (found.has(key)) continue;
    const [r, g, b, a] = parse(key);
    const [h, s, l] = hsl([r, g, b]);
    const neutral = s < 0.25;
    let base = neutral
      ? `--n-${String(Math.round(l * 100)).padStart(2, '0')}`
      : `--c-${hueName(h)}-${Math.round(l * 100)}`;
    if (a < 1) base += `-a${Math.round(a * 100)}`;
    let name = base;
    for (let i = 2; tokens.has(name); i += 1) name = `${base}-${i}`;
    // Light value: neutrals and dark tints invert their lightness; bright
    // accents get darker for contrast on a light background (design 2).
    const lightL = neutral || l < 0.35 ? 1 - l : Math.min(l, 0.45);
    tokens.set(name, { dark: key, light: css([h, s, lightL], a) });
    found.set(key, name);
  }
}

const sorted = [...tokens.entries()].sort(([a], [b]) => a.localeCompare(b));
const theme = [
  '/* Design tokens (FR-UI-006, docs/13 §12). The only style sheet with colour',
  '   literals. `:root` is the dark theme; the light theme redefines every',
  '   token with the same semantics. Generated once by tools/theme/tokens.mjs;',
  '   edit the values here. */',
  ':root {',
  '  color-scheme: dark;',
  ...sorted.map(([name, value]) => `  ${name}: ${value.dark};`),
  '}',
  '',
  ":root[data-theme='light'] {",
  '  color-scheme: light;',
  ...sorted.map(([name, value]) => `  ${name}: ${value.light};`),
  '}',
  '',
].join('\n');
writeFileSync(THEME, theme);

for (const path of sheets(SRC)) {
  const text = readFileSync(path, 'utf8');
  const next = text.replace(
    LITERAL,
    (literal) => `var(${found.get(literal.toLowerCase().replace(/\s+/g, ' '))})`,
  );
  if (next !== text) writeFileSync(path, next);
}
console.log(`${tokens.size} tokens in ${relative('.', THEME)}`);
