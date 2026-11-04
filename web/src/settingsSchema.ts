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
  minItems?: number;
  default?: unknown;
  anyOf?: SchemaNode[];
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
