import { useEffect, useState } from 'react';
import { t } from '../i18n';
import { defaultAt } from '../settingsSchema';
import { showsSetting, useUiMode } from '../uiMode';
import { distanceMessage, SetupFields, type ToolSetup } from './SetupFields';
import { NumberField, useToolNumber } from './toolFields';
import { lensValues, type LensResult, type ToolAnswer } from './toolsModel';
import type { EquipmentLens } from './ToolsView';

type Given = 'black_px' | 'focal_mm';

/** A positive number of a text field, else null. */
function positive(text: string): number | null {
  const value = Number(text);
  return text.trim() !== '' && Number.isFinite(value) && value > 0 ? value : null;
}

/**
 * The lens calculator (FR-TOOL-004, docs/06 §3): focal length from a wanted
 * black diameter in px, or the black diameter from a focal length. The
 * camera values start from the equipment profile; a change here does not
 * change the profile.
 */
export default function LensTool(props: ToolSetup & { equipment: EquipmentLens | null }) {
  const { equipment, ...setup } = props;
  const distance = useToolNumber('tools.practice_distance_m');
  const offset = useToolNumber('tools.eye_offset_m');
  const pitch = useToolNumber(
    'tools.lens.pixel_pitch_um',
    equipment?.pixel_pitch_mm ? Number((equipment.pixel_pitch_mm * 1000).toPrecision(6)) : null,
  );
  const blackPx = useToolNumber('tools.lens.black_px');
  const [given, setGiven] = useState<Given>('black_px');
  // FR-UI-008: the simple mode hides the wanted black diameter; the result
  // list then shows the value that the calculation uses.
  const [mode] = useUiMode();
  const blackShown = showsSetting(mode, blackPx.key);
  const [width, setWidth] = useState(() => String(defaultAt<number>('camera.width')));
  const [focal, setFocal] = useState('');
  useEffect(() => {
    if (!equipment) return;
    if (equipment.width_px) setWidth(String(equipment.width_px));
    if (equipment.focal_mm) {
      setFocal(String(equipment.focal_mm));
      setGiven('focal_mm');
    }
  }, [equipment]);

  const { discipline, target } = setup;
  const widthPx = positive(width);
  const focalMm = positive(focal);
  const givenValue = given === 'black_px' ? blackPx.value : focalMm;
  const answer: ToolAnswer<LensResult> | null =
    discipline &&
    target &&
    distance.value !== null &&
    offset.value !== null &&
    pitch.value !== null &&
    widthPx !== null &&
    Number.isInteger(widthPx) &&
    givenValue !== null
      ? lensValues(discipline, target, {
          practice_distance_m: distance.value,
          eye_offset_m: offset.value,
          pixel_pitch_um: pitch.value,
          width_px: widthPx,
          given: given === 'black_px' ? { black_px: givenValue } : { focal_mm: givenValue },
        })
      : null;
  const result = answer?.ok ? answer.result : null;

  return (
    <section className="tool-panel" aria-label={t('tools.lens.title')} data-tool="lens">
      <h2>{t('tools.lens.title')}</h2>
      <p className="tool-help">{t('tools.lens.help')}</p>
      <div className="tool-inputs">
        <SetupFields
          setup={setup}
          distance={distance}
          offset={offset}
          distanceMessage={answer ? distanceMessage(answer, discipline) : null}
        />
        <NumberField field={pitch} label={t('tools.pixelPitch')} step="0.1" />
        <div className="tool-field">
          <label htmlFor="tool-width-px">{t('tools.widthPx')}</label>
          <input
            id="tool-width-px"
            name="width_px"
            type="number"
            inputMode="numeric"
            step="1"
            value={width}
            aria-invalid={widthPx === null || !Number.isInteger(widthPx) ? true : undefined}
            onChange={(event) => setWidth(event.target.value)}
          />
        </div>
        <fieldset className="tool-given">
          <legend>{t('tools.lens.given')}</legend>
          <label>
            <input
              type="radio"
              name="lens-given"
              checked={given === 'black_px'}
              onChange={() => setGiven('black_px')}
            />{' '}
            {t('tools.lens.givenBlack')}
          </label>
          <label>
            <input
              type="radio"
              name="lens-given"
              checked={given === 'focal_mm'}
              onChange={() => setGiven('focal_mm')}
            />{' '}
            {t('tools.lens.givenFocal')}
          </label>
        </fieldset>
        {given === 'black_px' ? (
          <NumberField field={blackPx} label={t('tools.blackPx')} step="1" />
        ) : (
          <div className="tool-field">
            <label htmlFor="tool-focal-mm">{t('tools.focal')}</label>
            <input
              id="tool-focal-mm"
              name="focal_mm"
              type="number"
              inputMode="decimal"
              step="0.1"
              value={focal}
              aria-invalid={focalMm === null ? true : undefined}
              onChange={(event) => setFocal(event.target.value)}
            />
          </div>
        )}
      </div>
      {result && (
        <>
          <dl className="tool-results">
            <dt>{t('tools.k')}</dt>
            <dd data-output="k">{result.k.toFixed(4)}</dd>
            <dt>{t('tools.pxPerMm')}</dt>
            <dd data-output="px_per_mm">{t('tools.unit.pxPerMm', { value: result.px_per_mm.toFixed(2) })}</dd>
            {given === 'black_px' ? (
              <>
                <dt>{t('tools.focal')}</dt>
                <dd data-output="focal">{t('tools.unit.mm', { value: result.focal_mm.toFixed(1) })}</dd>
                {!blackShown && (
                  <>
                    <dt>{t('tools.blackPx')}</dt>
                    <dd data-output="black_px">{t('tools.unit.px', { value: blackPx.saved.toFixed(1) })}</dd>
                  </>
                )}
              </>
            ) : (
              <>
                <dt>{t('tools.blackPx')}</dt>
                <dd data-output="black_px">{t('tools.unit.px', { value: result.black_px.toFixed(1) })}</dd>
              </>
            )}
            <dt>{t('tools.fov')}</dt>
            <dd data-output="fov">{t('tools.unit.nominalMm', { value: result.fov_x_mm.toFixed(0) })}</dd>
          </dl>
          {result.black_px_range !== 'recommended' && (
            <p className="settings-warning" role="status" data-range-warning={result.black_px_range}>
              {t('tools.lens.rangeWarning')}
            </p>
          )}
        </>
      )}
      {answer && !answer.ok && !distanceMessage(answer, discipline) && (
        <p className="settings-warning" role="alert">
          {answer.message}
        </p>
      )}
    </section>
  );
}
