/// <reference types="node" />
import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import ts from 'typescript';
import { describe, expect, it } from 'vitest';
import { detectionFields } from './audioDetection';
import { PARAMETER_FIELDS } from './detectorParameters';
import { hasMessage } from './i18n';
import { SETTINGS_FORM_GROUPS } from './settingFields';
import schema from './generated/settings.schema.json';
import { PREVIEW_LIMIT_KEYS } from './previewLimits';
import { TRACKING_FIELDS } from './TrackingSettings';
import { TOOL_NUMBER_KEYS } from './tools/toolFields';

/**
 * FR-SET-001, AGENTS.md A11, docs/19 §6: each key of the settings schema
 * has a UI control or an exemption with a reason in `SETTING_EXEMPTIONS`.
 *
 * The test parses each source module of `web/src` (not tests, not
 * `generated/`) and reads each JSX attribute `data-setting-key`:
 * - A string literal gives one key, or several keys with a space between them.
 * - A template literal gives a pattern: each substitution is one segment.
 * - Any other value comes from a field list. DYNAMIC_CONTROLS gives the keys
 *   of these field lists for each module.
 * The one field component `SettingsField` sets the attribute from its schema
 * field, so a call `settingField('<key>')` with a string literal gives one key.
 */

const here = dirname(fileURLToPath(import.meta.url));

/**
 * The kinds of an exemption:
 * - `flow`: another UI flow sets the value, for example the scale lock.
 * - `gap`: the product does not use a changed value yet, or a control
 *   needs a flow that does not exist yet. A control would do nothing,
 *   which A11 and AGENTS.md §8 do not permit. `openspec/GAPS.md` lists
 *   these keys.
 * - `fixed`: the key has only one permitted value.
 */
type ExemptionKind = 'flow' | 'gap' | 'fixed';

interface Exemption {
  kind: ExemptionKind;
  reason: string;
}

interface Node {
  $ref?: string;
  properties?: Record<string, Node>;
  'x-leaf'?: boolean;
  'x-oosst-level'?: unknown;
}

const root = schema as unknown as Node & { $defs: Record<string, Node> };

/**
 * The dotted keys of all leaf settings, in schema order. The walk is the
 * same as `Settings::leaves` in the core (appendix A lists the same keys).
 */
function schemaLeaves(): string[] {
  return schemaLeafNodes(root).map(([key]) => key);
}

/** The dotted key and the schema node (not resolved) of each leaf setting. */
function schemaLeafNodes(schemaRoot: Node & { $defs?: Record<string, Node> }): [string, Node][] {
  const leaves: [string, Node][] = [];
  const resolveIn = (node: Node): Node =>
    node.$ref ? resolveIn(schemaRoot.$defs?.[node.$ref.replace('#/$defs/', '')] ?? {}) : node;
  const walk = (node: Node, prefix: string) => {
    const resolved = resolveIn(node);
    const leafObject = (node['x-leaf'] ?? resolved['x-leaf']) === true;
    if (resolved.properties && !leafObject) {
      for (const [name, child] of Object.entries(resolved.properties)) {
        walk(child, prefix ? `${prefix}.${name}` : name);
      }
    } else leaves.push([prefix, node]);
  };
  walk(schemaRoot, '');
  return leaves;
}

/**
 * FR-UI-008: the keys of a schema whose leaf node has no `x-oosst-level`
 * `basic` or `advanced`. The simple mode of the UI reads this level.
 */
function keysWithoutLevel(schemaRoot: Node & { $defs?: Record<string, Node> }): string[] {
  return schemaLeafNodes(schemaRoot)
    .filter(([, node]) => node['x-oosst-level'] !== 'basic' && node['x-oosst-level'] !== 'advanced')
    .map(([key]) => key);
}

/**
 * A key pattern of a `data-setting-key` attribute. A template literal gives
 * `*` for each substitution, and `*` stands for one key segment.
 */
function keyMatches(pattern: string, key: string): boolean {
  const parts = pattern.split('.');
  const segments = key.split('.');
  return parts.length === segments.length && parts.every((part, i) => part === '*' || part === segments[i]);
}

/** The schema keys that no control pattern covers and that have no exemption. */
function uncoveredKeys(
  leaves: readonly string[],
  patterns: readonly string[],
  exemptions: Readonly<Record<string, Exemption>>,
): string[] {
  return leaves.filter(
    (key) => !(key in exemptions) && !patterns.some((pattern) => keyMatches(pattern, key)),
  );
}

const gap = (reason: string): Exemption => ({ kind: 'gap', reason });
const flow = (reason: string): Exemption => ({ kind: 'flow', reason });

const NOT_READ = 'No part of the station or the UI reads this key yet.';
const CAMERA_STORE =
  'The Camera page sets the device, the mode and the driver controls in the camera store of the ' +
  'equipment profile (docs/13 §7.1). The station does not read this schema key yet.';
const SCALE =
  'The scale lock sets this value: Lock scale in Settings → Detection, or step 4 of the ' +
  'calibration wizard (docs/10 §4.2).';
const LENS_CALIBRATION =
  'A control needs a lens calibration step that writes a calibration version (docs/10 §4.4, §8). ' +
  'That step does not exist yet. The default k1 = 0 turns the correction off.';

/**
 * The schema keys without a UI control, each with its reason. A key moves
 * out of this list when a control for it is added (the test refuses both).
 */
const SETTING_EXEMPTIONS: Readonly<Record<string, Exemption>> = {
  'calibration.hole_detection.enabled': gap(`Hole detection is not implemented. ${NOT_READ}`),
  'calibration.hole_detection.k': gap(`Hole detection is not implemented. ${NOT_READ}`),
  'calibration.hole_detection.lambda': gap(`Hole detection is not implemented. ${NOT_READ}`),
  'calibration.reference_px': gap(
    'No calibration flow sets a reference pixel yet. The default `null` is the image centre (docs/10 §4.3).',
  ),
  'calibration.scale_ema_alpha': gap(NOT_READ),
  'calibration.scale_locked_px_per_mm': flow(SCALE),
  'calibration.scale_mode': flow(SCALE),
  'camera.controls': flow(CAMERA_STORE),
  'camera.device_id': flow(CAMERA_STORE),
  'camera.format': flow(CAMERA_STORE),
  'camera.fps': flow(CAMERA_STORE),
  'camera.height': flow(CAMERA_STORE),
  'camera.width': flow(CAMERA_STORE),
  'd4.enabled': gap(`The D4 template detector is not implemented (docs/08 §4.4). ${NOT_READ}`),
  'display.language': {
    kind: 'fixed',
    reason: 'The only permitted value is `en`. A choice with one value is a placeholder (A11).',
  },
  'lens.focal_px': gap(LENS_CALIBRATION),
  'lens.k1': gap(LENS_CALIBRATION),
  'network.https': gap(`HTTPS (FR-NET-007) is not implemented. ${NOT_READ}`),
};

/** The keys of the controls that a field list makes, by module. */
const DYNAMIC_CONTROLS: Record<string, () => string[]> = {
  // The field lists that the pages give to the one field component.
  'SettingsField.tsx': () => [
    ...detectionFields().map((field) => `${field.group}.${field.key}`),
    ...PARAMETER_FIELDS.map((field) => field.path),
    ...SETTINGS_FORM_GROUPS.flatMap((group) => [...group.paths]),
    ...PREVIEW_LIMIT_KEYS,
    ...TRACKING_FIELDS.map((field) => `${field.group}.${field.key}`),
  ],
  'tools/toolFields.tsx': () => [...TOOL_NUMBER_KEYS],
};

interface Attribute {
  file: string;
  line: number;
  /** Keys or patterns; empty for a value that comes from a field list. */
  patterns: string[];
}

function sourceModules(directory = here): string[] {
  return readdirSync(directory, { withFileTypes: true })
    .flatMap((entry) => {
      const path = join(directory, entry.name);
      if (entry.isDirectory()) return entry.name === 'generated' ? [] : sourceModules(path);
      return /\.tsx?$/.test(entry.name) && !/\.test\.tsx?$/.test(entry.name) ? [path] : [];
    })
    .sort();
}

function attributePatterns(value: ts.Node): string[] {
  if (ts.isJsxExpression(value) && value.expression) return attributePatterns(value.expression);
  if (ts.isStringLiteral(value) || ts.isNoSubstitutionTemplateLiteral(value)) {
    return value.text.split(/\s+/).filter(Boolean);
  }
  if (ts.isTemplateExpression(value)) {
    return [[value.head.text, ...value.templateSpans.map((span) => span.literal.text)].join('*')];
  }
  return [];
}

function settingAttributes(): Attribute[] {
  return sourceModules().flatMap((path) => {
    const file = relative(here, path).replace(/\\/g, '/');
    const kind = path.endsWith('.tsx') ? ts.ScriptKind.TSX : ts.ScriptKind.TS;
    const tree = ts.createSourceFile(file, readFileSync(path, 'utf8'), ts.ScriptTarget.Latest, true, kind);
    const found: Attribute[] = [];
    const visit = (node: ts.Node) => {
      if (ts.isJsxAttribute(node) && node.name.getText(tree) === 'data-setting-key' && node.initializer) {
        const { line } = tree.getLineAndCharacterOfPosition(node.getStart(tree));
        found.push({ file, line: line + 1, patterns: attributePatterns(node.initializer) });
      }
      if (
        ts.isCallExpression(node) &&
        node.expression.getText(tree) === 'settingField' &&
        node.arguments[0] !== undefined &&
        ts.isStringLiteral(node.arguments[0])
      ) {
        const { line } = tree.getLineAndCharacterOfPosition(node.getStart(tree));
        found.push({ file, line: line + 1, patterns: [node.arguments[0].text] });
      }
      ts.forEachChild(node, visit);
    };
    visit(tree);
    return found;
  });
}

function controlPatterns(): string[] {
  const literal = settingAttributes().flatMap((attribute) => attribute.patterns);
  const dynamic = Object.values(DYNAMIC_CONTROLS).flatMap((keys) => keys());
  return [...literal, ...dynamic];
}

describe('settings coverage (FR-SET-001)', () => {
  const leaves = schemaLeaves();

  it('fr_set_001_each_schema_key_has_a_control_or_an_exemption', () => {
    expect(uncoveredKeys(leaves, controlPatterns(), SETTING_EXEMPTIONS)).toEqual([]);
  });

  it('fr_set_001_reports_a_key_without_a_control_or_an_exemption', () => {
    const exemption = { kind: 'gap', reason: 'Nothing reads this key.' } as const;
    expect(uncoveredKeys(['a.b', 'a.c', 'd'], ['a.*'], {})).toEqual(['d']);
    expect(uncoveredKeys(['a.b', 'a.c', 'd'], ['a.b'], { d: exemption })).toEqual(['a.c']);
    expect(uncoveredKeys(['a.b'], ['a.b.c', 'b.*'], {})).toEqual(['a.b']);
  });

  it('fr_ui_008_every_setting_has_a_level', () => {
    expect(keysWithoutLevel(root)).toEqual([]);
  });

  it('fr_ui_008_reports_a_key_without_a_level', () => {
    const sample = {
      properties: {
        a: { $ref: '#/$defs/A' },
        b: { 'x-oosst-level': 'basic' },
        c: { 'x-oosst-level': 'expert' },
      },
      $defs: { A: { properties: { x: { 'x-oosst-level': 'advanced' }, y: {} } } },
    };
    expect(keysWithoutLevel(sample)).toEqual(['a.y', 'c']);
  });

  it('fr_set_001_reads_the_schema_leaves', () => {
    expect(leaves).toContain('d1.threshold');
    expect(leaves).toContain('shot.gates.air.G7');
    // An `x-leaf` object is one setting.
    expect(leaves).toContain('display.trace_colors');
    expect(leaves.some((key) => key.startsWith('display.trace_colors.'))).toBe(false);
    expect(new Set(leaves).size).toBe(leaves.length);
  });

  it('fr_set_001_each_control_names_a_schema_key', () => {
    const attributes = settingAttributes();
    const unknown = [
      ...attributes.flatMap((attribute) =>
        attribute.patterns
          .filter((pattern) => !leaves.some((key) => keyMatches(pattern, key)))
          .map((pattern) => `${attribute.file}:${attribute.line} ${pattern}`),
      ),
      ...Object.values(DYNAMIC_CONTROLS)
        .flatMap((keys) => keys())
        .filter((key) => !leaves.includes(key)),
    ];
    expect(unknown).toEqual([]);
    // A pattern starts with its group name, so it cannot cover all keys.
    const open = attributes.flatMap((attribute) =>
      attribute.patterns.filter((pattern) => pattern.startsWith('*')),
    );
    expect(open).toEqual([]);
  });

  it('fr_set_001_each_field_list_control_is_listed', () => {
    const dynamic = [
      ...new Set(
        settingAttributes()
          .filter((attribute) => attribute.patterns.length === 0)
          .map((attribute) => attribute.file),
      ),
    ].sort();
    expect(dynamic).toEqual(Object.keys(DYNAMIC_CONTROLS).sort());
  });

  it('fr_set_001_each_generic_form_field_has_a_label', () => {
    const missing = SETTINGS_FORM_GROUPS.flatMap((group) => [
      ...(hasMessage(`settings.group.${group.id}`) ? [] : [`settings.group.${group.id}`]),
      ...group.paths.filter((path) => !hasMessage(`settings.field.${path}`)),
    ]);
    expect(missing).toEqual([]);
  });

  it('fr_set_001_each_exemption_is_a_schema_key_without_a_control', () => {
    const patterns = controlPatterns();
    const wrong = Object.entries(SETTING_EXEMPTIONS)
      .filter(
        ([key, exemption]) =>
          !leaves.includes(key) ||
          patterns.some((pattern) => keyMatches(pattern, key)) ||
          exemption.reason.trim().length === 0,
      )
      .map(([key]) => key);
    expect(wrong).toEqual([]);
  });
});
