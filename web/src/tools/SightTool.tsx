import { useState } from 'react';
import { group_summary_json } from '../../pkg/oosst_wasm';
import { errorMessage, requestJson } from '../api';
import { t, tCount } from '../i18n';
import { resultShots } from '../shotNumbers';
import type { Snapshot } from '../types';
import type { ToolSetup } from './SetupFields';
import { NumberField, PageNumber, useToolNumber } from './toolFields';
import { sightClicks } from './toolsModel';
import { fixed } from '../decimalText';

/** A number of a text field with any sign, else null. */
function coordinate(text: string): number | null {
  const value = Number(text);
  return text.trim() !== '' && Number.isFinite(value) ? value : null;
}

/** "5 clicks to the right", "1 click down" or "no change". */
function direction(clicks: number, axis: 'x' | 'y'): string {
  if (clicks === 0) return t('tools.sight.none');
  const way = axis === 'x' ? (clicks > 0 ? 'right' : 'left') : clicks > 0 ? 'up' : 'down';
  return t(Math.abs(clicks) === 1 ? `tools.sight.${way}One` : `tools.sight.${way}`, {
    count: Math.abs(clicks),
  });
}

/**
 * The Sight adjustment tool (FR-TOOL-008, docs/10 §7): the clicks that move
 * the group to the centre. The user enters the group centre, or takes it
 * from the last session of the station.
 */
export default function SightTool({ disciplines, discipline, setDisciplineId }: ToolSetup) {
  const click = useToolNumber('tools.sight.click_mm');
  const clickDistance = useToolNumber('tools.sight.click_distance_m');
  const [x, setX] = useState('');
  const [y, setY] = useState('');
  const [notice, setNotice] = useState('');
  const xMm = coordinate(x);
  const yMm = coordinate(y);
  const answer =
    discipline && click.value !== null && clickDistance.value !== null && xMm !== null && yMm !== null
      ? sightClicks(discipline, {
          mpi_x_mm: xMm,
          mpi_y_mm: yMm,
          click_mm: click.value,
          click_distance_m: clickDistance.value,
        })
      : null;

  async function takeSession() {
    setNotice('');
    try {
      const session = await requestJson<Snapshot>('/api/v1/session');
      const shots = resultShots(session.shots);
      const group = JSON.parse(group_summary_json(JSON.stringify(shots))) as {
        mpi_x_mm: number | null;
        mpi_y_mm: number | null;
      };
      if (shots.length === 0 || group.mpi_x_mm === null || group.mpi_y_mm === null) {
        setNotice(t('tools.sight.noShots'));
        return;
      }
      // The group is in nominal mm at the distance of the session's discipline.
      if (disciplines.some((item) => item.id === session.discipline_id))
        setDisciplineId(session.discipline_id!);
      setX(fixed(group.mpi_x_mm, 1));
      setY(fixed(group.mpi_y_mm, 1));
      setNotice(
        tCount('tools.sight.fromSession', shots.length, { count: shots.length, title: session.title }),
      );
    } catch (reason) {
      setNotice(errorMessage(reason));
    }
  }

  return (
    <section className="tool-panel" aria-label={t('tools.sight.title')} data-tool="sight">
      <h2>{t('tools.sight.title')}</h2>
      <p className="tool-help">{t('tools.sight.help')}</p>
      <div className="tool-inputs">
        <div className="tool-field">
          <label htmlFor="tool-discipline">{t('tools.discipline')}</label>
          <select
            id="tool-discipline"
            value={discipline?.id ?? ''}
            data-setting-key="tools.discipline"
            onChange={(event) => setDisciplineId(event.target.value)}
          >
            {disciplines.map((item) => (
              <option key={item.id} value={item.id}>
                {item.name}
              </option>
            ))}
          </select>
        </div>
        <NumberField field={click} label={t('tools.sight.clickMm')} step="0.1" />
        <NumberField field={clickDistance} label={t('tools.sight.clickDistance')} step="1" />
        <PageNumber
          id="tool-mpi-x"
          label={t('tools.sight.mpiX')}
          step="0.1"
          value={x}
          signed
          invalid={(x !== '' && xMm === null) || (answer?.ok === false && answer.field === 'mpi_x_mm')}
          onChange={setX}
        />
        <PageNumber
          id="tool-mpi-y"
          label={t('tools.sight.mpiY')}
          step="0.1"
          value={y}
          signed
          invalid={(y !== '' && yMm === null) || (answer?.ok === false && answer.field === 'mpi_y_mm')}
          onChange={setY}
        />
      </div>
      <p className="tool-answer">
        <button type="button" className="button button-secondary" onClick={() => void takeSession()}>
          {t('tools.sight.takeSession')}
        </button>
        <span role="status">{notice}</span>
      </p>
      {answer?.ok && (
        <dl className="tool-results">
          <dt>{t('tools.sight.horizontal')}</dt>
          <dd data-output="clicks_x">{direction(answer.result.clicks_x, 'x')}</dd>
          <dt>{t('tools.sight.vertical')}</dt>
          <dd data-output="clicks_y">{direction(answer.result.clicks_y, 'y')}</dd>
          <dt>{t('tools.sight.clickNominal')}</dt>
          <dd data-output="click_nominal">
            {t('tools.unit.nominalMm', { value: answer.result.click_nominal_mm.toFixed(2) })}
          </dd>
        </dl>
      )}
      {answer?.ok === false && (
        <p className="settings-warning" role="alert">
          {t('tools.sight.tooFar')}
        </p>
      )}
    </section>
  );
}
