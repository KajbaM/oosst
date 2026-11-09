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
  'equipment.eyebrow': 'PROFILES',
  'equipment.title': 'Equipment',
  'equipment.new': 'New equipment profile',
  'equipment.empty': 'No equipment profiles yet.',
  'equipment.loading': 'Loading equipment profiles...',
  'equipment.listLabel': 'Equipment profiles',
  'equipment.currentTag': 'CURRENT',
  'equipment.edit': 'Edit',
  'equipment.editLabel': 'Edit {name}',
  'equipment.select': 'Make current',
  'equipment.selectLabel': 'Make {name} current',
  'equipment.formNew': 'New equipment profile',
  'equipment.formEdit': 'Edit equipment profile',
  'equipment.name': 'Name',
  'equipment.gunType': 'Gun type',
  'equipment.projectile': 'Projectile diameter (mm)',
  'equipment.projectileHelp': 'Leave empty to use the projectile of the discipline.',
  'equipment.projectileInvalid': 'Enter a projectile diameter more than 0 mm and 20 mm or less.',
  'equipment.notes': 'Notes',
  'equipment.gun.air_pistol': 'Air pistol',
  'equipment.gun.air_rifle': 'Air rifle',
  'equipment.gun.pistol_22': '.22 pistol',
  'equipment.gun.rifle_22': '.22 rifle',
  'equipment.gun.pistol_cf': 'Centrefire pistol',
  'equipment.gun.other': 'Other',
  'equipment.summary': '{gun} · Projectile {mm} mm',
  'equipment.summaryDefault': '{gun} · Projectile of the discipline',
  'equipment.save': 'Save equipment profile',
  'equipment.cancel': 'Cancel',
  'equipment.loadError': 'Could not load the equipment profiles: {message}',
  'equipment.saveError': 'Could not save the equipment profile: {message}',
  'equipment.selectError': 'Could not change the current equipment profile: {message}',
  'equipment.savedTo': 'Saved to equipment profile: {name}',
} as const;

export type MessageKey = keyof typeof en;

/** Returns the message for `key` with each `{name}` replaced by its value. */
export function t(key: MessageKey, values: Record<string, string | number> = {}): string {
  return en[key].replace(/\{(\w+)\}/g, (match: string, name: string) =>
    name in values ? String(values[name]) : match,
  );
}
