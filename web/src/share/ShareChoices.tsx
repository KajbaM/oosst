import type { ReactNode } from 'react';
import { t } from '../i18n';
import {
  STRONGEST_COMPARISON,
  chosenComparison,
  comparisonGroups,
  comparisonName,
  type Comparison,
} from './comparison';
import { highlightText, type Highlight, type HighlightKind, type ShareScores } from './highlights';
import type { ShareFormat } from './imageParts';
import { MAX_FACTS, shareFacts, type ShareOptions } from './shareOptions';

function Check({
  label,
  checked,
  disabled = false,
  onChange,
}: {
  label: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (checked: boolean) => void;
}) {
  return (
    <label className="share-check">
      <input
        type="checkbox"
        checked={checked}
        disabled={disabled}
        onChange={(event) => onChange(event.target.checked)}
      />
      {label}
    </label>
  );
}

/** The choices of the share image (FR-REP-010, docs/13 §6.5). */
export default function ShareChoices({
  options,
  scores,
  found,
  comparisons,
  showName,
  onChange,
  onShowName,
  children,
}: {
  options: ShareOptions;
  /** The scores that the image shows. */
  scores: ShareScores;
  /** All facts of the session, the strongest one first. */
  found: Highlight[];
  /** The results that fit the session (FR-REP-011). */
  comparisons: Comparison[];
  /** `null` for a session without a shooter. */
  showName: boolean | null;
  onChange: (options: ShareOptions) => void;
  onShowName: (show: boolean) => void;
  /** The import of comparison results, below their choice. */
  children?: ReactNode;
}) {
  const set = (change: Partial<ShareOptions>) => onChange({ ...options, ...change });
  const text = (fact: Highlight) => t('share.previewText', highlightText(fact, scores));
  const shown = found.length > 0 ? shareFacts(found, options) : null;
  const selected = shown?.facts.map((fact) => fact.kind) ?? [];
  return (
    <div className="share-choices">
      <label>
        {t('share.scores')}
        <select value={scores} onChange={(event) => set({ scores: event.target.value as ShareScores })}>
          <option value="decimal">{t('share.scores.decimal')}</option>
          <option value="integer">{t('share.scores.integer')}</option>
          <option value="both">{t('share.scores.both')}</option>
        </select>
      </label>
      <label>
        {t('share.headline')}
        <select
          value={options.headline !== null && shown ? shown.headline.kind : ''}
          onChange={(event) => set({ headline: (event.target.value || null) as HighlightKind | null })}
        >
          <option value="">{t('share.headline.automatic')}</option>
          {found.map((fact) => (
            <option key={fact.kind} value={fact.kind}>
              {text(fact)}
            </option>
          ))}
        </select>
      </label>
      <fieldset className="share-facts">
        <legend>{t('share.facts')}</legend>
        {found
          .filter((fact) => fact.kind !== shown?.headline.kind)
          .map((fact) => {
            const checked = selected.includes(fact.kind);
            return (
              <Check
                key={fact.kind}
                label={text(fact)}
                checked={checked}
                disabled={!checked && selected.length >= MAX_FACTS}
                onChange={(on) =>
                  set({
                    facts: on ? [...selected, fact.kind] : selected.filter((kind) => kind !== fact.kind),
                  })
                }
              />
            );
          })}
        <button
          type="button"
          className="button button-secondary"
          disabled={options.facts === null}
          onClick={() => set({ facts: null })}
        >
          {t('share.facts.automatic')}
        </button>
      </fieldset>
      <label>
        {t('share.comparison')}
        <select
          value={chosenComparison(comparisons, options.comparison) ? (options.comparison ?? '') : ''}
          disabled={comparisons.length === 0}
          onChange={(event) => set({ comparison: event.target.value || null })}
        >
          <option value="">
            {t(comparisons.length === 0 ? 'share.comparison.missing' : 'share.comparison.none')}
          </option>
          {comparisons.some(({ strongest }) => strongest) && (
            <option value={STRONGEST_COMPARISON}>{t('share.comparison.strongest')}</option>
          )}
          {comparisonGroups(comparisons).map(({ label, items }) => (
            <optgroup key={label} label={label}>
              {items.map((comparison) => (
                <option key={comparison.id} value={comparison.id}>
                  {comparisonName(comparison)}
                </option>
              ))}
            </optgroup>
          ))}
        </select>
      </label>
      {children}
      <label>
        {t('share.picture')}
        <select
          value={options.picture}
          onChange={(event) => set({ picture: event.target.value as ShareOptions['picture'] })}
        >
          <option value="trace">{t('share.picture.trace')}</option>
          <option value="shots">{t('share.picture.shots')}</option>
        </select>
      </label>
      <label>
        {t('share.format')}
        <select
          value={options.format}
          onChange={(event) => set({ format: event.target.value as ShareFormat })}
        >
          <option value="portrait">{t('share.format.portrait')}</option>
          <option value="story">{t('share.format.story')}</option>
        </select>
      </label>
      {showName !== null && <Check label={t('share.showName')} checked={showName} onChange={onShowName} />}
      <Check
        label={t('share.showTitle')}
        checked={options.showTitle}
        onChange={(on) => set({ showTitle: on })}
      />
      <Check
        label={t('share.showDate')}
        checked={options.showDate}
        onChange={(on) => set({ showDate: on })}
      />
    </div>
  );
}
