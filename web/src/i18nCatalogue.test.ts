/// <reference types="node" />
import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import ts from 'typescript';
import { describe, expect, it } from 'vitest';
import { hasMessage, messageKeys, t } from './i18n';

/**
 * FR-UI-005, NFR-I18N-001: every user-visible string comes from the `en`
 * catalogue in `i18n.ts`. This test parses each source module of `web/src`
 * (not tests, not `generated/`, not `i18n.ts`) and reports these forms:
 *
 * 1. JSX text that contains a letter.
 * 2. A string or template literal with a letter in a visible JSX attribute
 *    (VISIBLE_ATTRIBUTES) or in a visible object property (VISIBLE_PROPERTIES).
 * 3. Any other string or template literal that reads as text: two words with
 *    a space (and optional punctuation) between them, a capital letter
 *    followed by a small letter, or one word in capital letters. A prop of a
 *    component (for example `value` of a table row) is in this group too.
 *    This form finds toast texts, error texts, labels in tables and
 *    returned messages.
 *
 * These positions are never text, so the test ignores them: import and
 * export paths, literal types, `case` labels, operands of `===` and `!==`,
 * element access keys, property names, arguments of `t`, `hasMessage` and
 * `console.*`, attributes of HTML elements that are not visible (for
 * example `className`, `data-testid`, `role`, `type`, `value`), and a literal that
 * is a catalogue key (the code gives it to `t` later).
 *
 * Unit symbols (mm, s, Hz, dBFS) are catalogue messages too, because the
 * catalogue already holds `stats.unit.mm`. Text without a letter (for
 * example "·", "—", "%", "×") is a symbol and needs no message.
 */

const here = dirname(fileURLToPath(import.meta.url));

const VISIBLE_ATTRIBUTES = new Set([
  'title',
  'aria-label',
  'aria-description',
  'aria-valuetext',
  'aria-roledescription',
  'placeholder',
  'alt',
  'label',
]);

const VISIBLE_PROPERTIES = new Set([
  'label',
  'title',
  'text',
  'placeholder',
  'help',
  'note',
  'description',
  'hint',
]);

interface Allowed {
  /** The module name, or `*` for all modules. */
  file: string;
  match: RegExp;
  reason: string;
}

/**
 * Literals that the scan finds but that are not user-visible text. Each
 * entry must still match a finding, so the list cannot become stale.
 */
const ALLOWED: Allowed[] = [
  { file: 'api.ts', match: /^Bearer \{\}$/, reason: 'HTTP Authorization header value, not UI text.' },
  { file: '*', match: /^(GET|POST|PUT|PATCH|DELETE)$/, reason: 'HTTP method names, not UI text.' },
  { file: 'historyScope.ts', match: /^NFD$/, reason: 'Name of a Unicode form, not UI text.' },
  {
    file: 'importFile.ts',
    match: /^SQLite format 3/,
    reason: 'The first bytes of a session file, not UI text.',
  },
  {
    file: '*',
    match:
      /^(linear-gradient\(|rotate\(|\((prefers-reduced-motion|prefers-color-scheme|forced-colors): |button, summary, input$)/,
    reason: 'CSS values, media queries and selectors, not UI text.',
  },
  {
    file: 'keyboard.ts',
    match: /^(a\[href\], button|textarea:not|\[hidden\], \[inert\]$)/,
    reason: 'CSS selectors of the focusable elements of a dialog (NFR-USA-003), not UI text.',
  },
  {
    file: 'settingsSchema.ts',
    match: /^settings schema: /,
    reason: 'Developer assertion for a broken schema file. The vitest schema tests stop such a file.',
  },
  {
    file: '*',
    match: /^(\{\}|\d+)px [\w\s,-]+$/,
    reason: 'CSS font shorthand for a canvas or a chart, not UI text.',
  },
  {
    file: 'deviceBanners.ts',
    match: /^(Camera|Microphone) lost:$/,
    reason: 'Prefix of the error text that the station sends. The station text is English only.',
  },
  {
    file: 'shortcuts.ts',
    match: /^(Target|Replay|Session|Calibration|View)$/,
    reason: 'Shortcut group ids. ShortcutHelp shows each group with a catalogue message.',
  },
  {
    file: 'shortcuts.ts',
    match:
      /^((Ctrl|Alt|Shift)\+)*(Space|Enter|Esc|PageUp|PageDown|Home|End|Arrow\w*|Key|Shift|Control|Alt|Meta|AltGraph|CapsLock|Dead|Ctrl|[A-Z0-9])$/,
    reason: 'KeyboardEvent key names and key combination ids. The stored bindings use them.',
  },
];

const LETTER = /\p{L}/u;

function readsAsText(text: string): boolean {
  // A substitution counts as a word: "(mode {} fps)" reads as text.
  const value = text.replace(/\{\}/g, 'x').trim();
  return /\p{L}\p{P}*\s+\p{P}*\p{L}/u.test(value) || /^\p{Lu}(\p{Ll}|\p{Lu}+$)/u.test(value);
}

function nameOf(node: ts.PropertyName | ts.JsxAttributeName): string {
  if (ts.isIdentifier(node) || ts.isStringLiteral(node) || ts.isNumericLiteral(node)) return node.text;
  if (ts.isPrivateIdentifier(node)) return node.text;
  if (ts.isJsxNamespacedName(node)) return `${node.namespace.text}:${node.name.text}`;
  return '';
}

function calleeName(call: ts.CallExpression): string {
  const callee = call.expression;
  if (ts.isIdentifier(callee)) return callee.text;
  if (ts.isPropertyAccessExpression(callee) && ts.isIdentifier(callee.expression)) {
    return `${callee.expression.text}.${callee.name.text}`;
  }
  return '';
}

/** Literal text of a string or template literal; `{}` marks each substitution. */
function literalText(node: ts.Node): string | null {
  if (ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)) return node.text;
  if (ts.isTemplateExpression(node)) {
    return [node.head.text, ...node.templateSpans.map((span) => span.literal.text)].join('{}');
  }
  return null;
}

type Context = 'ignore' | 'visible' | 'other';

/** Where a literal sits: in a position that is never text, a visible one, or another one. */
/**
 * Whether `parent` gives the value of `child` on as its own value: a
 * parenthesis, a type assertion, a branch of `?:`, an operand of `&&`, `||`,
 * `??` or `+`, or a template substitution.
 */
function passesValue(parent: ts.Node, child: ts.Node): boolean {
  if (
    ts.isParenthesizedExpression(parent) ||
    ts.isAsExpression(parent) ||
    ts.isSatisfiesExpression(parent) ||
    ts.isNonNullExpression(parent) ||
    ts.isTemplateSpan(parent) ||
    ts.isTemplateExpression(parent)
  ) {
    return true;
  }
  if (ts.isConditionalExpression(parent)) return parent.condition !== child;
  if (ts.isBinaryExpression(parent)) {
    const kind = parent.operatorToken.kind;
    return (
      kind === ts.SyntaxKind.AmpersandAmpersandToken ||
      kind === ts.SyntaxKind.BarBarToken ||
      kind === ts.SyntaxKind.QuestionQuestionToken ||
      kind === ts.SyntaxKind.PlusToken
    );
  }
  return false;
}

function isComponentTag(tag: ts.JsxTagNameExpression): boolean {
  return !ts.isIdentifier(tag) || /^[A-Z]/.test(tag.text);
}

function isComparison(kind: ts.SyntaxKind): boolean {
  return (
    kind === ts.SyntaxKind.EqualsEqualsEqualsToken ||
    kind === ts.SyntaxKind.ExclamationEqualsEqualsToken ||
    kind === ts.SyntaxKind.EqualsEqualsToken ||
    kind === ts.SyntaxKind.ExclamationEqualsToken ||
    kind === ts.SyntaxKind.InKeyword
  );
}

function contextOf(node: ts.Node): Context {
  let child: ts.Node = node;
  for (let parent = child.parent; parent; child = parent, parent = parent.parent) {
    if (passesValue(parent, child)) continue;
    if (
      ts.isImportDeclaration(parent) ||
      ts.isExportDeclaration(parent) ||
      ts.isExternalModuleReference(parent) ||
      ts.isLiteralTypeNode(parent) ||
      ts.isCaseClause(parent) ||
      (ts.isBinaryExpression(parent) && isComparison(parent.operatorToken.kind)) ||
      (ts.isElementAccessExpression(parent) && parent.argumentExpression === child) ||
      (ts.isPropertyAssignment(parent) && parent.name === child)
    ) {
      return 'ignore';
    }
    if (ts.isJsxAttribute(parent)) {
      if (VISIBLE_ATTRIBUTES.has(nameOf(parent.name))) return 'visible';
      // A prop of a component (capital tag name) can be text, for example `value` of a row.
      return isComponentTag(parent.parent.parent.tagName) ? 'other' : 'ignore';
    }
    if (ts.isJsxExpression(parent)) {
      if (parent.parent && ts.isJsxAttribute(parent.parent)) continue;
      return 'visible';
    }
    if (ts.isPropertyAssignment(parent)) {
      return VISIBLE_PROPERTIES.has(nameOf(parent.name)) ? 'visible' : 'other';
    }
    if (ts.isCallExpression(parent) && parent.expression !== child) {
      const callee = calleeName(parent);
      if (callee === 't' || callee === 'tCount' || callee === 'hasMessage' || callee.startsWith('console.'))
        return 'ignore';
    }
    return 'other';
  }
  return 'other';
}

export interface Finding {
  file: string;
  line: number;
  text: string;
}

/** The inline user-visible strings of one source module. */
export function findInlineStrings(file: string, source: string): Finding[] {
  const kind = file.endsWith('.tsx') ? ts.ScriptKind.TSX : ts.ScriptKind.TS;
  const tree = ts.createSourceFile(file, source, ts.ScriptTarget.Latest, true, kind);
  const findings: Finding[] = [];
  const report = (node: ts.Node, text: string) => {
    const { line } = tree.getLineAndCharacterOfPosition(node.getStart(tree));
    findings.push({ file, line: line + 1, text: text.trim().replace(/\s+/g, ' ') });
  };
  const visit = (node: ts.Node) => {
    if (ts.isJsxText(node)) {
      if (LETTER.test(node.text)) report(node, node.text);
      return;
    }
    const text = literalText(node);
    if (text !== null && LETTER.test(text) && !hasMessage(text)) {
      const context = contextOf(node);
      if (context === 'visible' || (context === 'other' && readsAsText(text))) report(node, text);
    }
    ts.forEachChild(node, visit);
  };
  visit(tree);
  return findings;
}

function sourceModules(): string[] {
  return readdirSync(here)
    .filter((name) => /\.tsx?$/.test(name) && !/\.test\.tsx?$/.test(name) && name !== 'i18n.ts')
    .sort();
}

function allFindings(): Finding[] {
  return sourceModules().flatMap((name) => findInlineStrings(name, readFileSync(join(here, name), 'utf8')));
}

function isAllowed(finding: Finding, entry: Allowed): boolean {
  return (entry.file === '*' || finding.file === entry.file) && entry.match.test(finding.text);
}

describe('FR-UI-005 inline string check', () => {
  it('finds an inline string in each user-visible position', () => {
    const source = [
      'const a = <p>Shot list</p>;',
      'const b = <button title="Zoom in" aria-label={busy ? \'Saving\' : \'Save\'} className="zoom-in" />;',
      "notify({ tone: 'error', label: 'Station message', text: `Shot ${n} rejected` });",
      "const c = { key: 'cam', label: 'cam' };",
      "setError('Could not save.');",
      'const d = <Row label={name} value="no data yet" />;',
      "const e = ok('RUNNING');",
      'const f = `REJECTED: ${reason}`;',
    ].join('\n');
    expect(findInlineStrings('Probe.tsx', source).map((finding) => finding.text)).toEqual([
      'Shot list',
      'Zoom in',
      'Saving',
      'Save',
      'Station message',
      'Shot {} rejected',
      'cam',
      'Could not save.',
      'no data yet',
      'RUNNING',
      'REJECTED: {}',
    ]);
  });

  it('ignores literals that are never text', () => {
    const source = [
      "import { t } from './i18n';",
      "type Mode = 'Fit card' | 'auto';",
      'const a = <div className="Target view" data-testid="Live target" role="group">{t(\'target.zoomIn\')}</div>;',
      "if (mode === 'Fit card') console.log('Some text');",
      "switch (key) { case 'Page Up': break; }",
      "const b = map['Some key'];",
      'const c = <p>{count} · {total} %</p>;',
    ].join('\n');
    expect(findInlineStrings('Probe.tsx', source)).toEqual([]);
  });

  it('finds no user-visible string literal outside the catalogue', () => {
    const findings = allFindings().filter((finding) => !ALLOWED.some((entry) => isAllowed(finding, entry)));
    expect(
      findings.map((finding) => `${finding.file}:${finding.line} ${JSON.stringify(finding.text)}`),
    ).toEqual([]);
  });

  it('keeps each allow-list entry in use and gives it a reason', () => {
    const findings = allFindings();
    for (const entry of ALLOWED) {
      expect(entry.reason.length, `${entry.file} ${entry.match}`).toBeGreaterThan(10);
      expect(
        findings.some((finding) => isAllowed(finding, entry)),
        `${entry.file} ${entry.match}`,
      ).toBe(true);
    }
  });
});

describe('FR-UI-005 catalogue keys', () => {
  it('has a message for each literal key that the code asks for', () => {
    const missing: string[] = [];
    for (const name of sourceModules()) {
      const source = readFileSync(join(here, name), 'utf8');
      for (const match of source.matchAll(/\b(?:t|tCount)\(\s*'([^']+)'/g)) {
        if (!hasMessage(match[1])) missing.push(`${name}: ${match[1]}`);
      }
    }
    expect(missing).toEqual([]);
  });

  it('has at least one message for each key prefix made from data', () => {
    const missing: string[] = [];
    for (const name of sourceModules()) {
      const source = readFileSync(join(here, name), 'utf8');
      for (const match of source.matchAll(/\bt\(\s*`([^`$]+)\$\{/g)) {
        if (!messageKeys().some((key) => key.startsWith(match[1]))) missing.push(`${name}: ${match[1]}`);
      }
    }
    expect(missing).toEqual([]);
  });

  it('has no empty message', () => {
    expect(messageKeys().filter((key) => t(key).trim() === '')).toEqual([]);
  });

  it('shows the key, not an empty string, for a key that is not in the catalogue', () => {
    expect(t('no.such.key' as never)).toBe('no.such.key');
  });
});
