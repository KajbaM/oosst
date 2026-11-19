import type { Role } from './access';
import { defaultAt, enumAt } from './settingsSchema';
import { enumCodec, readView, type ViewCodec } from './viewSettings';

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

/** The values of the signal choice, from the schema key `display.signals` (A3). */
export const SIGNAL_CHOICES = enumAt<SignalChoice>('display.signals');

/** The stored form of the view setting `live.signals`: one of the schema values. */
export const signalChoiceCodec = enumCodec(SIGNAL_CHOICES);

/**
 * The view setting `live.signals` with null for "no stored choice", so the
 * default of the role applies when the role becomes known. Null is never
 * written.
 */
export const storedSignalChoiceCodec: ViewCodec<SignalChoice | null> = {
  parse: signalChoiceCodec.parse,
  serialize: (value) => value ?? '',
};

/** The stored choice `oosst.v1.view.live.signals` of this browser, else the default of the role. */
export function signalChoice(role: Role | null): SignalChoice {
  return readView('live', 'signals', signalChoiceCodec, defaultSignalChoice(role));
}
