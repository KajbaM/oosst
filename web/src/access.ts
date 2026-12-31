import { browser, isLoopbackHost } from './pairing';

/**
 * The role of this client in the UI (FR-NET-003, FR-UI-001, docs/17 §2,
 * §3.2). The station sends `role` and `permissions` in the `welcome`. The
 * UI only hides the controls of the commands that the connection cannot
 * send. The station checks each command and each route again: the UI is
 * never the enforcement.
 */
export type Role = 'owner' | 'coach' | 'viewer';

export interface Access {
  /** Null before the welcome and for a server without a role. */
  role: Role | null;
  /** The allowed command names; null hides nothing (no welcome yet, on the station computer). */
  permissions: readonly string[] | null;
}

const NO_PERMISSIONS: readonly string[] = [];
const ROLES: readonly string[] = ['owner', 'coach', 'viewer'];

/**
 * The access of the latest `welcome` in the stream status. Before the
 * welcome, a page on the station computer is the page of the owner. A page
 * on another computer has no rights until the station tells its role.
 */
export function accessOf(
  status: { role?: Role | null; permissions?: readonly string[] | null } | null,
): Access {
  const unknown = isLoopbackHost(browser.hostname()) ? null : NO_PERMISSIONS;
  return { role: status?.role ?? null, permissions: status?.permissions ?? unknown };
}

/** `role` and `permissions` of `welcome.data`. A value that is not valid gives no rights. */
export function parseAccess(data: Record<string, unknown>): Access {
  const role = typeof data.role === 'string' && ROLES.includes(data.role) ? (data.role as Role) : null;
  const permissions = Array.isArray(data.permissions)
    ? data.permissions.filter((name): name is string => typeof name === 'string')
    : [];
  return { role, permissions };
}

/** Whether the connection can send the command `name`. `prefix.*` covers each name with that prefix. */
export function allows(access: Access, name: string): boolean {
  if (access.permissions === null) return true;
  return access.permissions.some(
    (entry) => entry === name || (entry.endsWith('.*') && name.startsWith(entry.slice(0, -1))),
  );
}

/** The settings groups that only the owner can change (docs/17 §2, `access.rs`). */
export const OWNER_SETTINGS = ['network', 'station', 'storage'] as const;

/** True when a connection that is not the owner can change the setting `path`. */
export function coachSetting(path: string): boolean {
  return !OWNER_SETTINGS.some((group) => path.startsWith(`${group}.`));
}

/**
 * The Settings parts that the connection can use. A coach changes the
 * settings (`detector.set` has the same role class as the settings
 * routes). Only the owner selects the camera and its mode
 * (`camera.set_mode`) and manages the network and the pairing.
 */
export function settingsSections(access: Access) {
  return {
    tab: allows(access, 'detector.set'),
    cameraDevice: allows(access, 'camera.set_mode'),
    network: access.role === null ? access.permissions === null : access.role === 'owner',
  };
}

/**
 * The command name that decides each control without its own command
 * (docs/17 §2, §3.7). A REST route has a role class. The control uses a
 * command of the same class, so the UI hides it for the same roles:
 * - `DELETE /api/v1/history/sessions/{id}` and `…/restore` are `owner`
 *   routes, like `session.discard` and `session.discard.undo`.
 * - `…/recalibrate` changes the calibration of a stored session, like
 *   `calib.set_zero`. `…/correct-shot` moves a shot and the zero, like
 *   `calib.last_shot`. `…/exclude-shot` is the stored form of
 *   `shot.exclude`. These three are `coach` routes.
 * - `PUT` and `DELETE /api/v1/comparisons` are `coach` routes, like `shot.exclude`.
 * - The calibration wizard routes are `owner` routes (`calib.wizard.start`).
 * - `POST /api/v1/session/camera-shot` is a `coach` route, like `session.end`.
 */
export const CONTROL_COMMANDS = {
  historyDelete: 'session.discard',
  historyRestore: 'session.discard.undo',
  historyRecalibrate: 'calib.set_zero',
  historyCorrect: 'calib.last_shot',
  historyExclude: 'shot.exclude',
  /** `PATCH /api/v1/sessions/{id}` is a `coach` route (FR-SES-008, FR-SES-013). */
  historyDetails: 'session.update',
  comparisonImport: 'shot.exclude',
  /** `POST …/shot-delay` is an `owner` route (FR-PAR-014). */
  historyShotDelay: 'session.discard',
  calibrationWizard: 'calib.wizard.start',
  /** The teach runs and the fingerprints are `owner` routes (FR-SHOT-005). */
  teachShots: 'calib.wizard.start',
  cameraShot: 'session.end',
} as const;

export type Control = keyof typeof CONTROL_COMMANDS;

/** Which of the controls of `CONTROL_COMMANDS` the connection can use. */
export function controls(access: Access): Record<Control, boolean> {
  const entries = Object.entries(CONTROL_COMMANDS).map(([control, name]) => [control, allows(access, name)]);
  return Object.fromEntries(entries) as Record<Control, boolean>;
}
