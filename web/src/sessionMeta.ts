/**
 * Session notes, tags and conditions of the New session dialog and History
 * (FR-SES-008, docs/13 §4). The station checks the limits with the core
 * validator. This module only converts the text fields.
 */

/** The text of the metadata fields in the New session dialog. */
export interface SessionMetaText {
  notes: string;
  /** Tags separated by commas. */
  tags: string;
  /** One condition on each line, as `name: value`. */
  conditions: string;
}

export const emptyMetaText: SessionMetaText = { notes: '', tags: '', conditions: '' };

/** The tags of a comma-separated text, without empty items. */
export function parseTags(text: string): string[] {
  return text
    .split(',')
    .map((tag) => tag.trim())
    .filter((tag) => tag !== '');
}

/**
 * The conditions of a text with one `name: value` on each line. Returns
 * `null` when a line that is not empty has no name before a colon.
 */
export function parseConditions(text: string): Record<string, string> | null {
  const conditions: Record<string, string> = {};
  for (const line of text.split('\n')) {
    if (line.trim() === '') continue;
    const colon = line.indexOf(':');
    const name = colon < 0 ? '' : line.slice(0, colon).trim();
    if (name === '') return null;
    conditions[name] = line.slice(colon + 1).trim();
  }
  return conditions;
}

/** The conditions as `name: value` lines, in the order of the object. */
export function conditionLines(conditions: Record<string, string> | undefined): string[] {
  return Object.entries(conditions ?? {}).map(([name, value]) => `${name}: ${value}`);
}

/** The `session.new` metadata fields, or `null` for a refused condition line. */
export function metaRequest(
  text: SessionMetaText,
): { notes: string; tags: string[]; conditions: Record<string, string> } | null {
  const conditions = parseConditions(text.conditions);
  if (!conditions) return null;
  return { notes: text.notes.trim(), tags: parseTags(text.tags), conditions };
}
