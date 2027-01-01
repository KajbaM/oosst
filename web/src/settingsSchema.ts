import schema from './generated/settings.schema.json';

/**
 * Read access to the generated settings schema (AGENTS.md A3): ranges,
 * defaults and enum values come from here, never from UI literals.
 */
export interface SchemaNode {
  $ref?: string;
  type?: string | string[];
  properties?: Record<string, SchemaNode>;
  items?: SchemaNode;
  enum?: unknown[];
  minimum?: number;
  maximum?: number;
  exclusiveMinimum?: number;
  minItems?: number;
  default?: unknown;
  anyOf?: SchemaNode[];
  /** The decision code of a gate switch, G1 to G7 (FR-SHOT-004). */
  'x-oosst-gate'?: string;
  /** The unit of a value: `pct_width` is % of the image width (FR-DET-008). */
  'x-oosst-unit'?: string;
  /** An object that is one setting. */
  'x-leaf'?: boolean;
}

const root = schema as unknown as SchemaNode & { $defs: Record<string, SchemaNode> };

export function resolveSchema(node: SchemaNode | undefined): SchemaNode | undefined {
  if (!node?.$ref) return node;
  return resolveSchema(root.$defs[node.$ref.replace('#/$defs/', '')]);
}

/** The schema of the leaf `group.key`, for example `d1.threshold`. */
export function settingSchema(group: string, key: string): SchemaNode | undefined {
  return resolveSchema(root.properties?.[group])?.properties?.[key];
}

/** The leaf names of a settings group, for example `detector`. */
export function groupKeys(group: string): string[] {
  return Object.keys(resolveSchema(root.properties?.[group])?.properties ?? {});
}

/** Integer bounds and default of a numeric leaf. */
export function numericSetting(group: string, key: string): { min: number; max: number; default: number } {
  const node = settingSchema(group, key);
  if (
    typeof node?.minimum !== 'number' ||
    typeof node.maximum !== 'number' ||
    typeof node.default !== 'number'
  ) {
    throw new Error(`settings schema: ${group}.${key} is not a bounded number`);
  }
  return { min: node.minimum, max: node.maximum, default: node.default };
}

/** Allowed string values of an enum leaf (or of its array items). */
export function enumValues(group: string, key: string): string[] {
  const node = settingSchema(group, key);
  const target = resolveSchema(node?.items) ?? resolveSchema(node);
  return (target?.enum ?? []).filter((value): value is string => typeof value === 'string');
}

/** The schema of a dotted leaf path of any depth, for example `ui.footer.fps_warn_pct`. */
export function settingAt(path: string): SchemaNode | undefined {
  let node: SchemaNode | undefined = root;
  for (const part of path.split('.')) {
    const raw: SchemaNode | undefined = resolveSchema(node)?.properties?.[part];
    // Keep the keywords next to a `$ref` (for example `default`).
    node = raw && { ...resolveSchema(raw), ...raw, $ref: undefined };
  }
  return node;
}

/** The default of a dotted leaf path; throws when it is missing (A3). */
export function defaultAt<T>(path: string): T {
  const node = settingAt(path);
  if (node?.default !== undefined) return node.default as T;
  // Leaves of a nested object take their default from the parent's default.
  const parts = path.split('.');
  const parent = settingAt(parts.slice(0, -1).join('.'));
  const value = (parent?.default as Record<string, unknown> | undefined)?.[parts.at(-1) ?? ''];
  if (value === undefined) throw new Error(`settings schema: ${path} has no default`);
  return value as T;
}

/** Bounds of a dotted numeric leaf path. */
export function boundsAt(path: string): { min: number; max: number } {
  const node = settingAt(path);
  if (typeof node?.minimum !== 'number' || typeof node.maximum !== 'number') {
    throw new Error(`settings schema: ${path} is not bounded`);
  }
  return { min: node.minimum, max: node.maximum };
}

/** The dotted keys of all leaf settings, in schema order, as `Settings::leaves` in the core. */
export function settingLeaves(): string[] {
  const walk = (node: SchemaNode, path: string): string[] => {
    const resolved = resolveSchema(node);
    const leafObject = node['x-leaf'] ?? resolved?.['x-leaf'];
    if (!resolved?.properties || leafObject) return [path];
    return Object.entries(resolved.properties).flatMap(([name, child]) =>
      walk(child, path === '' ? name : `${path}.${name}`),
    );
  };
  return walk(root, '');
}

/** Allowed values of a dotted enum leaf path (strings or numbers). */
export function enumAt<T>(path: string): T[] {
  const node = settingAt(path);
  const target = resolveSchema(node?.items) ?? node;
  // A nullable enum is `anyOf: [{$ref}, {type: null}]`.
  const options = target?.enum ?? target?.anyOf?.flatMap((option) => resolveSchema(option)?.enum ?? []);
  return (options ?? []) as T[];
}
