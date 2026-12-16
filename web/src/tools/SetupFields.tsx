import { t } from '../i18n';
import { showsSetting, useUiMode } from '../uiMode';
import { NumberField, type ToolNumber } from './toolFields';
import type { ToolDiscipline, ToolTarget } from './toolsModel';

/** The discipline and target that a tool uses. */
export interface ToolSetup {
  disciplines: ToolDiscipline[];
  discipline: ToolDiscipline | null;
  setDisciplineId: (id: string) => void;
  target: ToolTarget | null;
}

/** The discipline, the practice distance and the eye offset, shared by the tools. */
export function SetupFields({
  setup,
  distance,
  offset,
  distanceMessage,
}: {
  setup: ToolSetup;
  distance: ToolNumber;
  offset: ToolNumber;
  distanceMessage: string | null;
}) {
  // FR-UI-008: the simple mode hides the eye offset (an advanced setting) and its help.
  const [mode] = useUiMode();
  return (
    <>
      <div className="tool-field">
        <label htmlFor="tool-discipline">{t('tools.discipline')}</label>
        <select
          id="tool-discipline"
          value={setup.discipline?.id ?? ''}
          data-setting-key="tools.discipline"
          onChange={(event) => setup.setDisciplineId(event.target.value)}
        >
          {setup.disciplines.map((item) => (
            <option key={item.id} value={item.id}>
              {item.name}
            </option>
          ))}
        </select>
      </div>
      <NumberField
        field={distance}
        label={t('tools.practiceDistance')}
        step="0.1"
        message={distanceMessage}
      />
      <NumberField field={offset} label={t('tools.eyeOffset')} step="0.05" />
      {showsSetting(mode, offset.key) && <p className="tool-help">{t('tools.eyeOffsetHelp')}</p>}
    </>
  );
}

/** The message of a core field error for the practice distance. */
export function distanceMessage(
  answer: { ok: true } | { ok: false; field: string | null },
  discipline: ToolDiscipline | null,
): string | null {
  if (answer.ok || answer.field !== 'practice_distance_m' || !discipline) return null;
  return t('tools.beyondNominal', { max: discipline.nominal_distance_m });
}

/** A number with a real minus sign, for example "−1.07". */
export function signed(value: number, digits: number): string {
  const text = Math.abs(value).toFixed(digits);
  if (Number(text) === 0) return text;
  return value < 0 ? `−${text}` : `+${text}`;
}
