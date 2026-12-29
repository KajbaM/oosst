import { jsonCodec, useViewSetting } from '../viewSettings';
import type { Highlight, HighlightKind, ShareScores } from './highlights';
import type { ShareFormat } from './imageParts';

/**
 * The choices of the share image (FR-REP-010, docs/13 §6.5). The browser
 * keeps them for the next image, but not the shooter name: it is private
 * until the user shows it, each time.
 */
export interface ShareOptions {
  format: ShareFormat;
  picture: 'trace' | 'shots';
  /** `null`: the score display of the browser (FR-SCO-010). */
  scores: ShareScores | null;
  /** `null`: the strongest fact of the session. */
  headline: HighlightKind | null;
  /** `null`: the automatic selection of the core. */
  facts: HighlightKind[] | null;
  /** The id of a comparison, or `STRONGEST_COMPARISON` (FR-REP-011). Choices of older versions do not have it. */
  comparison?: string | null;
  showDate: boolean;
  showTitle: boolean;
}

export const DEFAULT_SHARE_OPTIONS: ShareOptions = {
  format: 'portrait',
  picture: 'trace',
  scores: null,
  headline: null,
  facts: null,
  comparison: null,
  showDate: true,
  showTitle: false,
};

/** The tiles below the target: two rows of four. */
export const MAX_FACTS = 8;

const oneOf = (value: unknown, values: readonly unknown[]) => values.includes(value);

/** A stored kind can be unknown to this version; `shareFacts` then leaves it out. */
export function isShareOptions(value: unknown): value is ShareOptions {
  if (typeof value !== 'object' || value === null) return false;
  const options = value as Record<string, unknown>;
  return (
    oneOf(options.format, ['portrait', 'story']) &&
    oneOf(options.picture, ['trace', 'shots']) &&
    oneOf(options.scores, ['decimal', 'integer', 'both', null]) &&
    (options.headline === null || typeof options.headline === 'string') &&
    (options.facts === null ||
      (Array.isArray(options.facts) && options.facts.every((kind) => typeof kind === 'string'))) &&
    typeof (options.comparison ?? '') === 'string' &&
    typeof options.showDate === 'boolean' &&
    typeof options.showTitle === 'boolean'
  );
}

const codec = jsonCodec(isShareOptions);

export function useShareOptions() {
  return useViewSetting<ShareOptions>('history', 'share_options', codec, DEFAULT_SHARE_OPTIONS);
}

/**
 * The headline and the tiles of the image, in the order of the core. A
 * selected fact that this session does not have is left out; without the
 * selected headline, the strongest fact is the headline.
 */
export function shareFacts(
  found: Highlight[],
  { headline, facts }: Pick<ShareOptions, 'headline' | 'facts'>,
): { headline: Highlight; facts: Highlight[] } {
  const first = found.find((fact) => fact.kind === headline) ?? found[0];
  const shown = found.filter(
    (fact) => fact.kind !== first.kind && (facts === null ? fact.automatic : facts.includes(fact.kind)),
  );
  return { headline: first, facts: shown.slice(0, MAX_FACTS) };
}
