import { useState } from 'react';
import { t } from '../i18n';
import { distanceMessage, SetupFields, signed, type ToolSetup } from './SetupFields';
import { NumberField, PageNumber, positive, useToolNumber } from './toolFields';
import { cardDistance, reducedDistance, type ReducedResult, type ToolAnswer } from './toolsModel';

/**
 * The Reduced distance tool (FR-TOOL-002, FR-TOOL-003, docs/10 §7): print
 * scale, scaled sizes, mounting height, elevation angle and single-sheet fit.
 * An existing card gives the practice distance (FR-TOOL-007).
 */
export default function ReducedDistanceTool(setup: ToolSetup) {
  const distance = useToolNumber('tools.practice_distance_m');
  const offset = useToolNumber('tools.eye_offset_m');
  const eye = useToolNumber('tools.eye_height_m');
  const { discipline, target } = setup;
  const answer: ToolAnswer<ReducedResult> | null =
    discipline && target && distance.value !== null && offset.value !== null && eye.value !== null
      ? reducedDistance(discipline, target, {
          practice_distance_m: distance.value,
          eye_offset_m: offset.value,
          eye_height_m: eye.value,
        })
      : null;
  const result = answer?.ok ? answer.result : null;
  const [measured, setMeasured] = useState('');
  const measuredMm = positive(measured);
  const card =
    discipline && target && offset.value !== null && measuredMm !== null
      ? cardDistance(discipline, target, { eye_offset_m: offset.value, measured_black_mm: measuredMm })
      : null;
  // One decimal place is 10 cm, too coarse for a distance of 5 m.
  const cardMetres = card?.ok ? (card.result.practice_distance_mm / 1000).toFixed(2) : null;
  const sheet = (mm: number | null) =>
    mm === null ? t('tools.noFit') : t('tools.unit.m', { value: (mm / 1000).toFixed(2) });

  return (
    <section className="tool-panel" aria-label={t('tools.reduced.title')} data-tool="reduced">
      <h2>{t('tools.reduced.title')}</h2>
      <p className="tool-help">{t('tools.reduced.help')}</p>
      <div className="tool-inputs">
        <SetupFields
          setup={setup}
          distance={distance}
          offset={offset}
          distanceMessage={answer ? distanceMessage(answer, discipline) : null}
        />
        <NumberField field={eye} label={t('tools.eyeHeight')} step="0.01" />
      </div>
      {result && (
        <dl className="tool-results">
          <dt>{t('tools.k')}</dt>
          <dd data-output="k">{result.k.toFixed(4)}</dd>
          <dt>{t('tools.card')}</dt>
          <dd data-output="card">
            {t('tools.unit.cardMm', {
              width: result.card_width_mm.toFixed(1),
              height: result.card_height_mm.toFixed(1),
            })}
          </dd>
          <dt>{t('tools.black')}</dt>
          <dd data-output="black">{t('tools.unit.mm', { value: result.black_diameter_mm.toFixed(1) })}</dd>
          <dt>{t('tools.tenRing')}</dt>
          <dd data-output="ten">{t('tools.unit.mm', { value: result.ten_ring_diameter_mm.toFixed(1) })}</dd>
          <dt>{t('tools.mountHeight')}</dt>
          <dd data-output="height">
            {t('tools.unit.m', { value: (result.mounting_height_mm / 1000).toFixed(3) })}
          </dd>
          <dt>{t('tools.elevation')}</dt>
          <dd data-output="angle">{t('tools.unit.deg', { value: signed(result.elevation_deg, 2) })}</dd>
          <dt>{t('tools.sheetA4')}</dt>
          <dd data-output="a4">{sheet(result.max_single_sheet_mm.a4)}</dd>
          <dt>{t('tools.sheetA3')}</dt>
          <dd data-output="a3">{sheet(result.max_single_sheet_mm.a3)}</dd>
        </dl>
      )}
      <div className="tool-extra">
        <h3>{t('tools.card.title')}</h3>
        <p className="tool-help">{t('tools.card.help')}</p>
        <div className="tool-inputs">
          <PageNumber
            id="tool-measured-black"
            label={t('tools.card.measured')}
            step="0.1"
            value={measured}
            invalid={(measured !== '' && measuredMm === null) || card?.ok === false}
            onChange={setMeasured}
          />
        </div>
        {cardMetres !== null && (
          <p className="tool-answer" role="status">
            <span data-output="card_distance">{t('tools.card.distance', { value: cardMetres })}</span>
            <button
              type="button"
              className="button button-secondary"
              onClick={() => distance.setText(cardMetres)}
            >
              {t('tools.card.use')}
            </button>
          </p>
        )}
        {card?.ok === false && target && (
          <p className="settings-warning" role="alert">
            {t('tools.card.invalid', { max: target.black.diameter_mm })}
          </p>
        )}
      </div>
      {answer && !answer.ok && !distanceMessage(answer, discipline) && (
        <p className="settings-warning" role="alert">
          {answer.message}
        </p>
      )}
    </section>
  );
}
