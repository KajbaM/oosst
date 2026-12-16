/// <reference types="node" />
import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import ts from 'typescript';
import { describe, expect, it } from 'vitest';

/**
 * NFR-MAIN-003, AGENTS.md A3: the range of a setting is defined once, in the
 * core settings schema. A control with a `data-setting-key` attribute takes
 * its `min` and `max` from the generated schema (for example `boundsAt`). The
 * test parses each source module of `web/src` (not tests, not `generated/`)
 * and finds `min` or `max` attributes with a literal value on such a control.
 */

const here = dirname(fileURLToPath(import.meta.url));

function sourceFiles(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) return entry.name === 'generated' ? [] : sourceFiles(path);
    if (!/\.tsx$/.test(entry.name) || /\.test\.tsx$/.test(entry.name)) return [];
    return [path];
  });
}

function isLiteral(value: ts.JsxAttributeValue | undefined): boolean {
  if (value === undefined) return false;
  if (ts.isStringLiteral(value)) return true;
  if (ts.isJsxExpression(value) && value.expression !== undefined) {
    const expression = value.expression;
    if (ts.isNumericLiteral(expression) || ts.isStringLiteral(expression)) return true;
    return (
      ts.isPrefixUnaryExpression(expression) &&
      expression.operator === ts.SyntaxKind.MinusToken &&
      ts.isNumericLiteral(expression.operand)
    );
  }
  return false;
}

function literalBounds(path: string): string[] {
  const tree = ts.createSourceFile(
    path,
    readFileSync(path, 'utf8'),
    ts.ScriptTarget.Latest,
    true,
    ts.ScriptKind.TSX,
  );
  const found: string[] = [];
  const visit = (node: ts.Node): void => {
    if (ts.isJsxOpeningElement(node) || ts.isJsxSelfClosingElement(node)) {
      const attributes = node.attributes.properties.filter(ts.isJsxAttribute);
      const named = (name: string) => attributes.find((attribute) => attribute.name.getText() === name);
      const key = named('data-setting-key');
      if (key !== undefined) {
        for (const bound of ['min', 'max']) {
          if (isLiteral(named(bound)?.initializer)) {
            const { line } = tree.getLineAndCharacterOfPosition(node.getStart());
            found.push(`${relative(here, path)}:${line + 1} ${key.initializer?.getText() ?? ''} ${bound}`);
          }
        }
      }
    }
    ts.forEachChild(node, visit);
  };
  visit(tree);
  return found;
}

describe('NFR-MAIN-003 setting ranges come from the schema', () => {
  it('nfr_main_003_no_literal_min_or_max_on_a_setting_control', () => {
    expect(sourceFiles(here).flatMap(literalBounds)).toEqual([]);
  });
});
