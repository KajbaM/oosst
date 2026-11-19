import { hasMessage, t } from './i18n';

/**
 * Voice cues (FR-MOD-004, docs/12 §3.3, ADR-015).
 *
 * The product ships no recorded clips in M7, so each voice cue uses speech
 * synthesis. The text of a clip id comes from the message catalogue
 * (FR-UI-005) under the key `signals.voice.<clip id>`.
 */

/** The text of the voice clip `clipId`, or null for a clip id that is not known. */
export function voiceText(clipId: string): string | null {
  const key = `signals.voice.${clipId}`;
  return hasMessage(key) ? t(key) : null;
}

/** The speech output of this client. `onError` is called when the browser cannot speak the text. */
export interface SpeechOutput {
  speak(text: string, onError: () => void): void;
}

/** The language of the catalogue texts. */
const VOICE_LANG = 'en';

/** The Web Speech API output of the browser, or null when the browser has no speech synthesis. */
export function browserSpeech(): SpeechOutput | null {
  if (
    typeof window === 'undefined' ||
    !window.speechSynthesis ||
    typeof window.SpeechSynthesisUtterance !== 'function'
  ) {
    return null;
  }
  const synthesis = window.speechSynthesis;
  return {
    speak(text, onError) {
      const utterance = new window.SpeechSynthesisUtterance(text);
      utterance.lang = VOICE_LANG;
      utterance.onerror = (event) => {
        // A cancel by the browser or by a new text is not a failure.
        if (event.error !== 'canceled' && event.error !== 'interrupted') onError();
      };
      try {
        synthesis.speak(utterance);
      } catch {
        onError();
      }
    },
  };
}
