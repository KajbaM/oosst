import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import {
  CONTROL_COMMANDS,
  OWNER_SETTINGS,
  accessOf,
  allows,
  coachSetting,
  controls,
  settingsSections,
} from './access';
import { CLIENT_TOKEN_KEY, browser, storedClientToken } from './pairing';
import { defaultAt, enumAt } from './settingsSchema';
import { defaultSignalChoice, signalChoice } from './signalChoice';
import { StationStream, type StreamStatus } from './stream';

class FakeSocket {
  binaryType: BinaryType = 'blob';
  readyState = 0;
  sent: Record<string, unknown>[] = [];
  onopen: ((event: Event) => void) | null = null;
  onclose: ((event: CloseEvent) => void) | null = null;
  onerror: ((event: Event) => void) | null = null;
  onmessage: ((event: MessageEvent) => void) | null = null;
  send(data: string) {
    this.sent.push(JSON.parse(data) as Record<string, unknown>);
  }
  close() {
    this.readyState = 3;
  }
  open() {
    this.readyState = 1;
    this.onopen?.({} as Event);
  }
  receive(data: unknown) {
    this.onmessage?.({ data: JSON.stringify(data) } as MessageEvent);
  }
}

function connect() {
  const socket = new FakeSocket();
  let status: StreamStatus | null = null;
  const stream = new StationStream({
    url: 'ws://station/api/v1/ws',
    onEvent: () => {},
    onStatus: (next) => (status = next),
    createSocket: () => socket,
  });
  stream.start();
  socket.open();
  return { stream, socket, status: () => status };
}

/** The `coach` rows of the station permission table (docs/17 §3.7, `access.rs`). */
const COACH = [
  'annotation.add',
  'annotation.delete',
  'annotation.edit',
  'audio.set',
  'calib.last_shot',
  'calib.mpi_zero',
  'calib.nudge',
  'calib.set_av_offset',
  'calib.set_zero',
  'camera.set_control',
  'detector.set',
  'session.cancel',
  'session.end',
  'session.new',
  'session.pause',
  'session.phase.next',
  'session.preview',
  'session.resume',
  'session.sighter',
  'session.start',
  'session.update',
  'shot.delete',
  'shot.exclude',
  'shot.include',
  'shot.place',
  'shot.promote',
  'shot.restore',
  'shot.set_kind',
  'shot.undo',
  'target.confirm',
  'timer.extend',
  'timer.skip',
];
/** The rows of the station table that only the `owner` has. */
const OWNER_ONLY = [
  'calib.wizard.cancel',
  'calib.wizard.start',
  'calib.wizard.step',
  'camera.set_mode',
  'session.discard',
  'session.discard.undo',
  'sim.*',
];

describe('FR-NET-003 role in the UI', () => {
  let stop: (() => void) | null = null;
  beforeEach(() => localStorage.clear());
  afterEach(() => {
    stop?.();
    stop = null;
  });

  it('fr_net_003_owner_settings_are_the_groups_of_the_station', () => {
    const access = readFileSync(resolve(__dirname, '../../crates/oosst-station/src/access.rs'), 'utf8');
    const groups = /const OWNER_SETTINGS: \[&str; \d+\] = \[(.*)\];/.exec(access)?.[1];
    expect(groups).toBe(OWNER_SETTINGS.map((group) => `"${group}"`).join(', '));
    expect(coachSetting('storage.backups_keep')).toBe(false);
    expect(coachSetting('coach.quick_tags')).toBe(true);
  });

  it('fr_net_003_controls_follow_welcome_permissions', () => {
    const { stream, socket, status } = connect();
    stop = () => stream.stop();
    // Before the welcome the UI hides nothing: the station is the enforcement.
    expect(accessOf(status())).toEqual({ role: null, permissions: null });
    expect(settingsSections(accessOf(status()))).toEqual({ tab: true, cameraDevice: true, network: true });
    socket.receive({
      type: 'welcome',
      data: { epoch: 'e1', channels: {}, role: 'coach', permissions: COACH },
    });
    const coach = accessOf(status());
    expect(coach).toEqual({ role: 'coach', permissions: COACH });
    expect(allows(coach, 'session.pause')).toBe(true);
    expect(allows(coach, 'session.discard')).toBe(false);
    expect(allows(coach, 'sim.shot')).toBe(false);
    expect(settingsSections(coach)).toEqual({ tab: true, cameraDevice: false, network: false });

    const viewer = { role: 'viewer', permissions: [] } as const;
    expect(allows(viewer, 'session.pause')).toBe(false);
    expect(settingsSections(viewer)).toEqual({ tab: false, cameraDevice: false, network: false });

    // A name that ends with `.*` covers each name with that prefix (docs/17 §3.2).
    const owner = { role: 'owner', permissions: [...COACH, ...OWNER_ONLY] } as const;
    expect(allows(owner, 'sim.shot')).toBe(true);
    expect(allows(owner, 'simulate')).toBe(false);
    expect(settingsSections(owner)).toEqual({ tab: true, cameraDevice: true, network: true });

    // History and Settings controls use the station command names (docs/17 §2, §3.7).
    for (const name of Object.values(CONTROL_COMMANDS)) expect([...COACH, ...OWNER_ONLY]).toContain(name);
    const all = (value: boolean) => ({
      historyDelete: value,
      historyRestore: value,
      historyRecalibrate: value,
      historyCorrect: value,
      historyExclude: value,
      historyDetails: value,
      comparisonImport: value,
      historyShotDelay: value,
      calibrationWizard: value,
      teachShots: value,
      cameraShot: value,
    });
    expect(controls({ role: null, permissions: null })).toEqual(all(true));
    expect(controls(owner)).toEqual(all(true));
    expect(controls(viewer)).toEqual(all(false));
    // The History delete and restore and the calibration wizard are owner routes.
    expect(controls(coach)).toEqual({
      ...all(true),
      historyDelete: false,
      historyRestore: false,
      historyShotDelay: false,
      calibrationWizard: false,
      teachShots: false,
    });
    // A role or a permission list that is not valid gives no rights.
    socket.receive({
      type: 'welcome',
      data: { epoch: 'e2', channels: {}, role: 'admin', permissions: 'all' },
    });
    expect(accessOf(status())).toEqual({ role: null, permissions: [] });
  });

  it('fr_net_003_remote_page_shows_no_controls_before_its_role_is_known', () => {
    const { hostname } = browser;
    try {
      browser.hostname = () => '192.0.2.5';
      const unknown = accessOf(null);
      expect(unknown).toEqual({ role: null, permissions: [] });
      expect(settingsSections(unknown)).toEqual({ tab: false, cameraDevice: false, network: false });
      expect(Object.values(controls(unknown))).not.toContain(true);
      const { stream, socket, status } = connect();
      stop = () => stream.stop();
      socket.receive({
        type: 'welcome',
        data: { epoch: 'e3', channels: {}, role: 'coach', permissions: COACH },
      });
      expect(allows(accessOf(status()), 'session.pause')).toBe(true);
    } finally {
      browser.hostname = hostname;
    }
  });

  it('fr_net_003_paired_client_sends_its_token_and_forgets_it_after_revoke', () => {
    localStorage.setItem(CLIENT_TOKEN_KEY, 'tok-1');
    const { stream, socket } = connect();
    stop = () => stream.stop();
    expect((socket.sent[0].data as Record<string, unknown>).token).toBe('tok-1');
    socket.receive({ type: 'error', data: { code: 'revoked', message: 'the owner revoked this client' } });
    expect(storedClientToken()).toBeNull();
  });

  it('fr_net_003_paired_client_default_signal_choice_is_visual', () => {
    // The schema default `null` means: play on the shooter display, visual elsewhere.
    expect(defaultAt('display.signals')).toBeNull();
    expect(enumAt('display.signals')).toEqual(['play', 'visual', 'mute']);
    expect(defaultSignalChoice('coach')).toBe('visual');
    expect(defaultSignalChoice('viewer')).toBe('visual');
    expect(defaultSignalChoice('owner')).toBe('play');
    expect(signalChoice('viewer')).toBe('visual');
    // The user can change the choice on each client.
    localStorage.setItem('oosst.v1.view.live.signals', 'mute');
    expect(signalChoice('viewer')).toBe('mute');
    localStorage.setItem('oosst.v1.view.live.signals', 'loud');
    expect(signalChoice('coach')).toBe('visual');
  });
});
