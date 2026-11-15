import type { Role } from './access';
import { defaultAt, enumAt } from './settingsSchema';
import { enumCodec, readView } from './viewSettings';

/** The signal choice of one client (docs/12 §3.3): play, visual only or mute. */
export type SignalChoice = 'play' | 'visual' | 'mute';

/**
 * The default signal choice of this client (FR-NET-003, FR-MOD-004). The
 * schema default of `display.signals` applies to each client when it is not
 * null. The value null means "play on the shooter display, visual
 * elsewhere". The shooter display is the station computer, which is the
 * owner. A paired coach or viewer is elsewhere, so it gets `visual`.
 */
export function defaultSignalChoice(role: Role | null): SignalChoice {
  const schemaDefault = defaultAt<SignalChoice | null>('display.signals');
  if (schemaDefault !== null) return schemaDefault;
  return role === 'coach' || role === 'viewer' ? 'visual' : 'play';
}

/** The stored choice `oosst.v1.view.live.signals` of this browser, else the default of the role. */
export function signalChoice(role: Role | null): SignalChoice {
  const codec = enumCodec(enumAt<SignalChoice>('display.signals'));
  return readView('live', 'signals', codec, defaultSignalChoice(role));
}
