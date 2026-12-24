/// <reference types="node" />
import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

/**
 * Design tokens are defined in one file (FR-UI-006, docs/13 §12): no style
 * sheet other than `theme.css` writes a colour literal.
 */

const here = dirname(fileURLToPath(import.meta.url));
const COLOUR = /#[0-9a-fA-F]{3,8}\b|\brgba?\(|\bhsla?\(|(?<![\w-])(?:white|black)(?![\w-])/g;

function styleSheets(folder: string): string[] {
  return readdirSync(folder, { withFileTypes: true }).flatMap((entry) => {
    const path = join(folder, entry.name);
    if (entry.isDirectory()) return entry.name === 'generated' ? [] : styleSheets(path);
    return entry.name.endsWith('.css') ? [path] : [];
  });
}

describe('FR-UI-006 design tokens', () => {
  it('fr_ui_006_no_colour_literal_outside_theme_css', () => {
    const findings: string[] = [];
    for (const path of styleSheets(here)) {
      if (relative(here, path) === 'theme.css') continue;
      readFileSync(path, 'utf8')
        .split('\n')
        .forEach((line, index) => {
          if (line.match(COLOUR)) findings.push(`${relative(here, path)}:${index + 1} ${line.trim()}`);
        });
    }
    expect(findings).toEqual([]);
  });

  it('fr_ui_006_light_theme_redefines_every_dark_token', () => {
    const theme = readFileSync(join(here, 'theme.css'), 'utf8');
    const block = (selector: string) => {
      const start = theme.indexOf(selector);
      expect(start).toBeGreaterThanOrEqual(0);
      const body = theme.slice(theme.indexOf('{', start) + 1, theme.indexOf('}', start));
      return new Set([...body.matchAll(/(--[\w-]+)\s*:/g)].map((match) => match[1]));
    };
    const dark = block(':root {');
    const light = block(":root[data-theme='light'] {");
    expect([...dark].filter((name) => !light.has(name))).toEqual([]);
  });

  // docs/13 §12: an overlay has one shadow token, and no element glows. The
  // light theme defines a dark shadow; the inverted `--n-00-*` tints are white there.
  it('fr_ui_006_outer_shadows_use_the_overlay_token', () => {
    const findings: string[] = [];
    for (const path of styleSheets(here)) {
      if (relative(here, path) === 'theme.css') continue;
      readFileSync(path, 'utf8')
        .split('\n')
        .forEach((line, index) => {
          const shadow = /box-shadow:\s*([^;]+);/.exec(line);
          if (!shadow || /\binset\b|^none$|var\(--shadow-overlay(-up)?\)/.test(shadow[1].trim())) return;
          findings.push(`${relative(here, path)}:${index + 1} ${line.trim()}`);
        });
    }
    expect(findings).toEqual([]);
    const theme = readFileSync(join(here, 'theme.css'), 'utf8');
    const light = theme.slice(theme.indexOf(":root[data-theme='light'] {"));
    expect(light).toMatch(/--shadow-overlay:\s*0 4px 16px hsl\(\d+ \d+% \d+% \/ 0\.\d+\);/);
  });

  // WCAG 2.1 SC 1.4.11 (NFR-USA-004): the border of each field comes from
  // `--control-border-color`. A component rule sets only a state colour or no border.
  it('nfr_usa_004_fields_use_the_control_border_token', () => {
    const allowed = /^(0|none|.*var\(--(control-border-color|lime|orange)\))$/;
    const findings: string[] = [];
    for (const path of styleSheets(here)) {
      const css = readFileSync(path, 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
      for (const [, selector, body] of css.matchAll(/([^{}]*)\{([^{}]*)\}/g)) {
        if (!/(?<![\w-])(select|textarea|input)(?![\w-])/.test(selector)) continue;
        for (const border of body.matchAll(/(?<![\w-])border(?:-color)?:\s*([^;]+);/g)) {
          if (!allowed.test(border[1].trim())) findings.push(`${relative(here, path)}: ${selector.trim()}`);
        }
      }
    }
    expect(findings).toEqual([]);
  });

  // docs/13 §12 (owner decision 2026-12-15, `ui-no-slop` 3.1): no text is smaller than 11 px.
  it('fr_ui_006_no_text_smaller_than_11_px', () => {
    const findings: string[] = [];
    const sizes = (value: string) =>
      [...value.matchAll(/(?<![\w.-])(\d+(?:\.\d+)?)px(?=\s*\/|\s+[A-Za-z'"]|\s*$)/g)].map((m) =>
        Number(m[1]),
      );
    for (const path of styleSheets(here)) {
      const css = readFileSync(path, 'utf8');
      for (const match of css.matchAll(/(?<![\w-])font(-size)?:\s*([^;{}]+);/g)) {
        const value = match[1] ? match[2].trim() : match[2];
        const small = (match[1] ? sizes(value.replace(/^(\d+(?:\.\d+)?px)$/, '$1 x')) : sizes(value)).filter(
          (size) => size < 11,
        );
        if (small.length) findings.push(`${relative(here, path)}: ${match[0].replace(/\s+/g, ' ')}`);
      }
    }
    for (const file of ['LiveGraphs.tsx', 'targetRenderer.ts', 'TimelineLanes.tsx']) {
      const code = readFileSync(join(here, file), 'utf8');
      for (const match of code.matchAll(/\b(?:font|labelFont)\s*[:=]\s*['`](\d+)px/g)) {
        if (Number(match[1]) < 11) findings.push(`${file}: ${match[0]}`);
      }
      for (const match of code.matchAll(/\?\s*(\d+)\s*:\s*(\d+)\s*\}px/g)) {
        if (Math.min(Number(match[1]), Number(match[2])) < 11) findings.push(`${file}: ${match[0]}`);
      }
    }
    expect(findings).toEqual([]);
  });
});

/** WCAG relative luminance of `#rrggbb` or `hsl(h s% l%)`. */
function luminance(value: string): number {
  let rgb: number[];
  const hsl = /^hsl\((\d+) (\d+)% (\d+)%\)$/.exec(value.trim());
  if (hsl) {
    const [h, s, l] = [Number(hsl[1]) / 360, Number(hsl[2]) / 100, Number(hsl[3]) / 100];
    const q = l < 0.5 ? l * (1 + s) : l + s - l * s;
    const p = 2 * l - q;
    const channel = (t: number) => {
      const x = t < 0 ? t + 1 : t > 1 ? t - 1 : t;
      if (x < 1 / 6) return p + (q - p) * 6 * x;
      if (x < 1 / 2) return q;
      if (x < 2 / 3) return p + (q - p) * (2 / 3 - x) * 6;
      return p;
    };
    rgb = [channel(h + 1 / 3), channel(h), channel(h - 1 / 3)];
  } else {
    const hex = value.trim().slice(1);
    rgb = [0, 2, 4].map((index) => parseInt(hex.slice(index, index + 2), 16) / 255);
  }
  const [r, g, b] = rgb.map((c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** The token values of each theme, and the token that a CSS alias names. */
function themes() {
  const theme = readFileSync(join(here, 'theme.css'), 'utf8');
  const styles = readFileSync(join(here, 'styles.css'), 'utf8');
  const aliases = new Map(
    [...styles.slice(0, styles.indexOf('@media')).matchAll(/(--[\w-]+):\s*var\((--[\w-]+)\)/g)].map((m) => [
      m[1],
      m[2],
    ]),
  );
  const block = (selector: string) => {
    const start = theme.indexOf(selector);
    const body = theme.slice(theme.indexOf('{', start) + 1, theme.indexOf('}', start));
    const tokens = new Map([...body.matchAll(/(--[\w-]+):\s*([^;]+);/g)].map((m) => [m[1], m[2]]));
    return (token: string) => tokens.get(aliases.get(token) ?? token) ?? '';
  };
  return [
    ['dark', block(':root {')],
    ['light', block(":root[data-theme='light'] {")],
  ] as const;
}

/** The text and background tokens of each CSS rule that has a text token. */
function textRules() {
  return styleSheets(here).flatMap((path) => {
    const css = readFileSync(path, 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
    return [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)].flatMap(([, selector, body]) => {
      const text = /(?<![\w-])color:\s*var\((--[\w-]+)\)/.exec(body)?.[1];
      const background = /(?<![\w-])background(?:-color)?:\s*var\((--[\w-]+)\)/.exec(body)?.[1];
      const name = `${relative(here, path)} ${selector.trim().replace(/\s+/g, ' ')}`;
      return text ? [{ name, text, background }] : [];
    });
  });
}

const OPAQUE = /^(#[0-9a-f]{6}|hsl\(\d+ \d+% \d+%\))$/;

function contrast(a: string, b: string): number {
  const [light, dark] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (light + 0.05) / (dark + 0.05);
}

describe('NFR-USA-004 text contrast', () => {
  it('fr_ui_006_nfr_usa_004_each_text_token_reaches_4_5_to_1_in_both_themes', () => {
    const rules = textRules();
    expect(rules.length).toBeGreaterThan(300);
    const failures = new Set<string>();
    let checked = 0;
    for (const [theme, value] of themes()) {
      for (const { name, text, background } of rules) {
        // A rule with a background has its own pair. Other text is on the
        // page, a panel or a raised surface.
        const backgrounds =
          background && OPAQUE.test(value(background))
            ? [background]
            : ['--n-10-3', '--panel', '--surface', '--surface-raised'];
        // An alias of one style sheet, for example `--stats-ink`, and a
        // translucent colour: the e2e test reads them from the page.
        if (!OPAQUE.test(value(text))) continue;
        for (const token of backgrounds) {
          const ratio = contrast(value(text), value(token));
          checked += 1;
          if (!(ratio >= 4.5)) failures.add(`${theme}: ${name}: ${text} on ${token} = ${ratio.toFixed(2)}`);
        }
      }
    }
    expect([...failures]).toEqual([]);
    expect(checked).toBeGreaterThan(1500);
  });
});

describe('NFR-USA-003 chart contrast', () => {
  it('fr_ui_006_nfr_usa_003_each_chart_series_reaches_3_to_1_in_both_themes', () => {
    const failures: string[] = [];
    for (const [theme, value] of themes()) {
      for (const name of ['teal', 'blue', 'amber', 'violet', 'green', 'model', 'raw']) {
        for (const background of ['--n-10-3', '--panel', '--surface']) {
          const ratio = contrast(value(`--series-${name}`), value(background));
          if (!(ratio >= 3))
            failures.push(`${theme}: --series-${name} on ${background} = ${ratio.toFixed(2)}`);
        }
      }
    }
    expect(failures).toEqual([]);
  });

  it('fr_ui_006_the_charts_have_no_colour_literal', () => {
    // The target face and the trace on it do not follow the theme.
    const charts = [
      'laneData.ts',
      'AnalysisCharts.tsx',
      'AnalysisGraphs.tsx',
      'LiveGraphs.tsx',
      'ScopeGraphs.tsx',
      'SessionStats.tsx',
      'TimelineLanes.tsx',
    ];
    const literals = charts.flatMap((name) =>
      [
        ...readFileSync(join(here, name), 'utf8').matchAll(
          /['"](#[0-9a-fA-F]{3,8}|(?:rgb|hsl)a?\([^'"]*)['"]/g,
        ),
      ].map((match) => `${name}: ${match[1]}`),
    );
    expect(literals).toEqual([]);
  });
});

describe('NFR-USA-003 focus ring contrast', () => {
  it('nfr_usa_003_focus_ring_token_reaches_3_to_1_on_the_backgrounds_in_both_themes', () => {
    // WCAG 2.1 SC 1.4.11: the focus ring (`--c-amber-50`, styles.css) is a
    // non-text indicator, so it needs 3:1 to the colours next to it.
    const theme = readFileSync(join(here, 'theme.css'), 'utf8');
    const styles = readFileSync(join(here, 'styles.css'), 'utf8');
    const aliases = new Map(
      [...styles.slice(0, styles.indexOf('@media')).matchAll(/(--[\w-]+):\s*var\((--[\w-]+)\)/g)].map((m) => [
        m[1],
        m[2],
      ]),
    );
    const block = (selector: string) => {
      const start = theme.indexOf(selector);
      const body = theme.slice(theme.indexOf('{', start) + 1, theme.indexOf('}', start));
      return new Map([...body.matchAll(/(--[\w-]+):\s*([^;]+);/g)].map((m) => [m[1], m[2]]));
    };
    const failures: string[] = [];
    for (const [name, tokens] of [
      ['dark', block(':root {')],
      ['light', block(":root[data-theme='light'] {")],
    ] as const) {
      const value = (token: string) => tokens.get(aliases.get(token) ?? token) ?? '';
      for (const background of ['--surface', '--panel', '--n-07', '--n-10']) {
        const [a, b] = [luminance(value('--c-amber-50')), luminance(value(background))].sort((x, y) => y - x);
        const ratio = (a + 0.05) / (b + 0.05);
        if (!(ratio >= 3)) failures.push(`${name}: --c-amber-50 on ${background} = ${ratio.toFixed(2)}`);
      }
    }
    expect(failures).toEqual([]);
  });
});
