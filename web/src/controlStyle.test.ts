/// <reference types="node" />
import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import ts from 'typescript';
import { describe, expect, it } from 'vitest';

/**
 * FR-UI-009 "Style check" (docs/13 §12): a button, a text or number input
 * and a select get the height and the font from the control tokens of
 * `theme.css` (`controls.css` applies them). No other style sheet sets a
 * height, a font size or a font family on a control with a literal value.
 *
 * A rule targets a control when the last compound selector of one of its
 * selectors has the type `button`, `input` or `select`, the class `.button`,
 * a class that ends in `-button` (for example `.icon-button`), or a class
 * that a `<button>`, `<input>` or `<select>` element of a source module has
 * in its `className` (a string literal in the attribute). A text area has
 * many lines of text, so FR-UI-009 does not cover its height;
 * `controls.css` gives it the control font.
 *
 * A literal is a length other than 0 (px, pt, em, rem, vh, vw) in `height`,
 * `min-height`, `max-height` or `font-size`, or a `font-family` value
 * other than one `var(--…)` token. The shorthand `font` is always a
 * finding: it also sets the size, and `font: inherit` replaces the tokens
 * with the font of the parent. A size can use `var(--…)` tokens, `auto`,
 * `none`, `0` and percentages.
 */

const here = dirname(fileURLToPath(import.meta.url));

/**
 * The control kinds that FR-UI-009 does not cover, with the reason. A
 * selector with one of these parts is not a control rule.
 */
const EXEMPT_SELECTORS: Record<string, string> = {
  "[type='checkbox']": 'A check box is not a text control. It has a fixed square size.',
  "[type='radio']": 'A radio button is not a text control. It has a fixed square size.',
  "[type='range']": 'A slider is not a text control. Its track has its own height.',
  "[type='color']": 'A colour well is a swatch, not a text control.',
  "[type='file']": 'The file input is hidden; a styled button opens it.',
  '.view-tab': 'A view tab of the top bar is navigation (docs/13 §2), not a control of a row.',
  '.settings-nav-tab': 'A settings page tab is navigation (docs/13 §7), not a control of a row.',
  '.side-tab': 'A side tab is navigation of a panel, not a control of a row.',
  '.history-session': 'A session of the History list is a list row with several lines of text.',
  '.link-button': 'A link button shows as a link inside a line of text.',
  '.text-action': 'A text action shows as a link inside a line of text.',
  '.stats-link': 'A statistics link shows as a link on a value.',
  '.advanced-changed-show': 'The Show link of the simple mode note shows as a link inside a line of text.',
  '.library-import input': 'The file input is visually hidden; a styled button opens it.',
  '.ui-mode-switch input': 'The mode switch is a check box.',
  '.toggle-control input': 'The camera toggle is a check box.',
};

/** The classes in the `className` of each `<button>`, `<input>` and `<select>` of the source modules. */
function controlClasses(): string[] {
  const classes = new Set<string>();
  const sources = (folder: string): string[] =>
    readdirSync(folder, { withFileTypes: true }).flatMap((entry) => {
      const path = join(folder, entry.name);
      if (entry.isDirectory()) return entry.name === 'generated' ? [] : sources(path);
      return entry.name.endsWith('.tsx') && !entry.name.includes('.test.') ? [path] : [];
    });
  for (const path of sources(here)) {
    const tree = ts.createSourceFile(
      path,
      readFileSync(path, 'utf8'),
      ts.ScriptTarget.Latest,
      true,
      ts.ScriptKind.TSX,
    );
    const visit = (node: ts.Node) => {
      if (
        (ts.isJsxOpeningElement(node) || ts.isJsxSelfClosingElement(node)) &&
        ['button', 'input', 'select'].includes(node.tagName.getText(tree))
      ) {
        for (const attribute of node.attributes.properties) {
          if (
            !ts.isJsxAttribute(attribute) ||
            attribute.name.getText(tree) !== 'className' ||
            !attribute.initializer
          )
            continue;
          const literals = (child: ts.Node) => {
            if (
              ts.isStringLiteralLike(child) ||
              ts.isTemplateHead(child) ||
              ts.isTemplateMiddle(child) ||
              ts.isTemplateTail(child)
            )
              for (const name of child.text.split(/\s+/)) if (/^[a-z][\w-]*$/.test(name)) classes.add(name);
            ts.forEachChild(child, literals);
          };
          literals(attribute.initializer);
        }
      }
      ts.forEachChild(node, visit);
    };
    visit(tree);
  }
  return [...classes].sort();
}

const CONTROL_CLASSES = controlClasses().filter(
  (name) => !Object.keys(EXEMPT_SELECTORS).includes(`.${name}`),
);

const CONTROL_SUBJECT = new RegExp(
  `(?:^|[\\s>+~(])(?:button|input|select)(?![\\w-])|\\.(?:button|[\\w-]+-button|${CONTROL_CLASSES.join('|')})(?![\\w-])`,
);
const LENGTH = /(?<![\w.#-])(?!0(?:\.0+)?[a-z])\d*\.?\d+(?:px|pt|em|rem|vh|vw)\b/;

function styleSheets(folder: string): string[] {
  return readdirSync(folder, { withFileTypes: true }).flatMap((entry) => {
    const path = join(folder, entry.name);
    if (entry.isDirectory()) return entry.name === 'generated' ? [] : styleSheets(path);
    return entry.name.endsWith('.css') ? [path] : [];
  });
}

/** The last compound selector: the element that the rule styles. */
function subject(selector: string): string {
  const parts = selector.trim().split(/\s*[\s>+~]\s*(?![^(]*\))/);
  return parts[parts.length - 1] ?? '';
}

function isControlSelector(selector: string): boolean {
  if (Object.keys(EXEMPT_SELECTORS).some((part) => selector.includes(part))) return false;
  return CONTROL_SUBJECT.test(` ${subject(selector)}`);
}

function literalFinding(property: string, value: string): boolean {
  const withoutTokens = value.replace(/var\(--[\w-]+\)/g, '');
  if (['height', 'min-height', 'max-height', 'font-size'].includes(property))
    return LENGTH.test(withoutTokens);
  if (property === 'font-family') return !/^\s*var\(--[\w-]+\)\s*$/.test(value);
  if (property === 'font') return true;
  return false;
}

/** Each control rule of a style sheet that sets a literal size or font. */
function controlStyleFindings(name: string, css: string): string[] {
  const findings: string[] = [];
  const source = css.replace(/\/\*[\s\S]*?\*\//g, (comment) => comment.replace(/[^\n]/g, ' '));
  for (const rule of source.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    const selectors = rule[1].split(',').map((selector) => selector.trim());
    if (!selectors.some(isControlSelector)) continue;
    for (const declaration of rule[2].matchAll(/(?:^|;)\s*([\w-]+)\s*:\s*([^;]+)/g)) {
      const [property, value] = [declaration[1], declaration[2].trim()];
      if (!literalFinding(property, value)) continue;
      const line = source.slice(0, (rule.index ?? 0) + rule[1].length).split('\n').length;
      findings.push(`${name}:${line} ${selectors.join(', ')} { ${property}: ${value} }`);
    }
  }
  return findings;
}

describe('FR-UI-009 style check', () => {
  it('fr_ui_009_style_check_finds_a_literal_size_or_font_on_a_control', () => {
    expect(controlStyleFindings('a.css', '.toolbar select { height: 26px; }')).toHaveLength(1);
    expect(controlStyleFindings('a.css', '.row .icon-button { min-height: 30px; }')).toHaveLength(1);
    expect(controlStyleFindings('a.css', 'button.big { font-size: 16px; }')).toHaveLength(1);
    expect(controlStyleFindings('a.css', '.x input { font: 11px/1 monospace; }')).toHaveLength(1);
    expect(controlStyleFindings('a.css', '.settings-control { font-family: system-ui; }')).toHaveLength(1);
    expect(controlStyleFindings('a.css', '.x select { font: inherit; }')).toHaveLength(1);
    expect(
      controlStyleFindings('a.css', '@media (pointer: coarse) { .a .button { height: 44px; } }'),
    ).toHaveLength(1);
  });

  it('fr_ui_009_style_check_accepts_tokens_and_other_elements', () => {
    expect(controlStyleFindings('a.css', '.x select { height: var(--control-height); }')).toEqual([]);
    expect(
      controlStyleFindings('a.css', '.x button { min-height: max(var(--control-height), var(--hit-min)); }'),
    ).toEqual([]);
    expect(controlStyleFindings('a.css', '.x button { min-height: 0; width: 40px; }')).toEqual([]);
    expect(controlStyleFindings('a.css', '.x button svg { height: 14px; }')).toEqual([]);
    expect(controlStyleFindings('a.css', '.button-row { height: 40px; }')).toEqual([]);
    expect(controlStyleFindings('a.css', ".x input[type='checkbox'] { height: 16px; }")).toEqual([]);
    expect(controlStyleFindings('a.css', '.view-tab { font: 11px/1 monospace; }')).toEqual([]);
  });

  it('fr_ui_009_style_check_no_literal_size_or_font_on_a_control_outside_theme_css', () => {
    const findings = styleSheets(here)
      .filter((path) => relative(here, path) !== 'theme.css')
      .flatMap((path) => controlStyleFindings(relative(here, path), readFileSync(path, 'utf8')));
    expect(findings).toEqual([]);
  });

  it('fr_ui_009_style_check_knows_the_classes_of_the_control_elements', () => {
    expect(CONTROL_CLASSES).toEqual(expect.arrayContaining(['numeric-control', 'readiness-indicator']));
    expect(CONTROL_CLASSES).not.toContain('view-tab');
  });

  it('fr_ui_009_theme_css_defines_the_control_tokens', () => {
    const theme = readFileSync(join(here, 'theme.css'), 'utf8');
    for (const token of [
      '--control-height',
      '--control-font-family',
      '--control-font-size',
      '--control-padding-x',
      '--control-border-width',
      '--control-radius',
    ]) {
      expect(theme).toMatch(new RegExp(`${token}:`));
    }
  });
});
