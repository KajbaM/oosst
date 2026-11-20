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
});
