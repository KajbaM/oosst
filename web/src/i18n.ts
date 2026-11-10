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
  'session.shooter': 'Shooter',
  'session.noShooter': 'No shooter',
  'session.equipment': 'Equipment profile',
  'session.discipline': 'Discipline',
  'session.noDiscipline': 'No discipline',
  'session.fireMode': 'Fire mode',
  'session.fire.dry': 'Dry fire',
  'session.fire.air': 'Air',
  'session.fire.cartridge': 'Cartridge',
  'session.setupLoadError': 'Could not load the session choices: {message}',
  'detection.params.title': 'Detector parameters',
  'detection.params.group.d2': 'D2 · edge fit',
  'detection.params.group.d3': 'D3 · circle search',
  'detection.params.range': 'Default {default}. Range {min} to {max}.',
  'detection.params.default': 'Default {default}.',
  'detection.params.invalid.range': 'Enter a value from {min} to {max}.',
  'detection.params.invalid.integer': 'Enter a whole number from {min} to {max}.',
  'detection.params.apply': 'Apply parameters',
  'detection.params.reset': 'Reset parameters',
  'detection.params.applied': 'Applied. The station uses these values from the next frame.',
  'detection.params.loadError': 'Could not load the detector parameters: {message}',
  'detection.params.saveError': 'Could not save the detector parameters: {message}',
  'detection.param.d2.rays': 'Rays',
  'detection.param.d2.rays.help':
    'Number of rays from the estimated centre. More rays give a more precise fit and use more CPU.',
  'detection.param.d2.search_band': 'Search band (× radius)',
  'detection.param.d2.search_band.help':
    'Part of the radius that each ray searches on each side of the expected edge.',
  'detection.param.d2.min_gradient': 'Minimum edge gradient (levels/px)',
  'detection.param.d2.min_gradient.help':
    'D2 rejects a ray with a weaker edge. Decrease this value for a target with low contrast.',
  'detection.param.d2.ransac_iters': 'RANSAC iterations',
  'detection.param.d2.ransac_iters.help':
    'Number of random 3-point circle tests in the robust fit. More tests reject more outliers and use more CPU.',
  'detection.param.d2.inlier_tol_px': 'Inlier tolerance (px)',
  'detection.param.d2.inlier_tol_px.help':
    'Largest distance from the circle for an edge point that the fit uses.',
  'detection.param.d2.fixed_radius': 'Fixed radius',
  'detection.param.d2.fixed_radius.help':
    'On fits only the centre at the expected radius. Automatic is on when the scale is locked.',
  'detection.param.d2.fixed_radius.auto': 'Automatic',
  'detection.param.d2.fixed_radius.on': 'On',
  'detection.param.d2.fixed_radius.off': 'Off',
  'detection.param.d3.min_gradient': 'Minimum edge gradient',
  'detection.param.d3.min_gradient.help':
    'Only pixels with a stronger Sobel gradient vote for a circle centre. Decrease this value for a blurred image.',
  'detection.param.d3.max_peaks': 'Centre candidates',
  'detection.param.d3.max_peaks.help': 'Number of the strongest centre peaks that D3 examines.',
  'detection.param.d3.min_contrast': 'Minimum contrast (levels)',
  'detection.param.d3.min_contrast.help':
    'The disk interior must be darker than its surround by this number of grey levels.',
  'detection.debugView': 'Debug view',
  'detection.debugView.help': 'Start the camera preview to see the debug overlay.',
  'calibration.eyebrow': 'EQUIPMENT AND TARGET',
  'calibration.title': 'Calibration',
  'calibration.rotate': 'Rotation (clockwise)',
  'calibration.rotateOption': '{degrees}°',
  'calibration.mirrorH': 'Mirror horizontally',
  'calibration.mirrorV': 'Mirror vertically',
  'calibration.roll': 'Roll (degrees)',
  'calibration.rollInvalid': 'Enter a roll from {min}° to {max}°.',
  'calibration.apply': 'Apply orientation',
  'calibration.versions': 'Calibration versions',
  'calibration.noVersions': 'No calibration versions yet.',
  'calibration.versionSummary': '{time} · {reason} · rotation {rotate}° · roll {roll}° · zero {x}, {y} mm',
  'calibration.loadError': 'Could not load the calibration: {message}',
  'calibration.saveError': 'Could not save the orientation: {message}',
  'correction.stored.fromShot':
    'Shot {shot} and all later shots move ({moved}). Earlier shots keep their positions.',
  'correction.stored.series':
    'Shots from {first} to the end of the session move ({moved}). Earlier series keep their positions.',
  'correction.stored.session': 'All {moved} shots and their traces move by the same offset.',
  'correction.stored.note':
    'The station moves the stored shots and traces and calculates the scores again. The live calibration does not change.',
  'history.adjustShot': 'Adjust shot',
  'history.adjustShotHelp':
    'Move the selected shot to where it really landed and correct the calibration of this session',
} as const;

export type MessageKey = keyof typeof en;

/** Returns the message for `key` with each `{name}` replaced by its value. */
export function t(key: MessageKey, values: Record<string, string | number> = {}): string {
  return en[key].replace(/\{(\w+)\}/g, (match: string, name: string) =>
    name in values ? String(values[name]) : match,
  );
}

/** Whether the catalogue has a message for `key` (for keys made from data). */
export function hasMessage(key: string): key is MessageKey {
  return Object.prototype.hasOwnProperty.call(en, key);
}
