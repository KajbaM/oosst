/**
 * Message catalogue (docs/13 §1, principle 8). English is the complete
 * catalogue. A message can hold `{name}` arguments, as in ICU
 * MessageFormat. Components get their text from `t` only.
 */
const en = {
  'shooters.eyebrow': 'PROFILES',
  'shooters.title': 'Shooters',
  'shooters.new': 'New shooter',
  'shooters.showArchived': 'Show archived shooters',
  'shooters.empty': 'No shooters yet. Add a shooter to start.',
  'shooters.loading': 'Loading shooters...',
  'shooters.listLabel': 'Shooter profiles',
  'shooters.archivedTag': 'ARCHIVED',
  'shooters.edit': 'Edit',
  'shooters.editLabel': 'Edit {name}',
  'shooters.archive': 'Archive',
  'shooters.archiveLabel': 'Archive {name}',
  'shooters.restore': 'Restore',
  'shooters.restoreLabel': 'Restore {name}',
  'shooters.formNew': 'New shooter',
  'shooters.formEdit': 'Edit shooter',
  'shooters.name': 'Name',
  'shooters.handedness': 'Shooting hand',
  'shooters.dominantEye': 'Dominant eye',
  'shooters.birthYear': 'Birth year',
  'shooters.notes': 'Notes',
  'shooters.side.right': 'Right',
  'shooters.side.left': 'Left',
  'shooters.summary': 'Hand: {hand} · Eye: {eye}',
  'shooters.summaryYear': 'Hand: {hand} · Eye: {eye} · Born {year}',
  'shooters.save': 'Save shooter',
  'shooters.cancel': 'Cancel',
  'shooters.loadError': 'Could not load the shooters: {message}',
  'shooters.saveError': 'Could not save the shooter: {message}',
} as const;

export type MessageKey = keyof typeof en;

/** Returns the message for `key` with each `{name}` replaced by its value. */
export function t(key: MessageKey, values: Record<string, string | number> = {}): string {
  return en[key].replace(/\{(\w+)\}/g, (match: string, name: string) =>
    name in values ? String(values[name]) : match,
  );
}
