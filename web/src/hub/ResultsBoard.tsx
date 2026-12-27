import { t } from '../i18n';
import { formatTotal, useScoreMode } from '../scoreMode';
import type { BoardRow } from './boardModel';
import { wallTime } from './hubModel';

/**
 * The results board of the hub (FR-HUB-006, docs/13 §5.4): one row for
 * each paired lane with the shooter, the discipline, the shots, the total
 * and the series totals of the headline shot kind. A lane without a
 * connection keeps its values with the time of the last data. The scores
 * follow the switch of the hub; the total shows the other value after it.
 */
export default function ResultsBoard({ rows }: { rows: BoardRow[] }) {
  const [mode] = useScoreMode();
  const otherMode = mode === 'integer' ? 'decimal' : 'integer';
  if (rows.length === 0) return null;
  return (
    <section className="hub-board" aria-label={t('hub.board.label')}>
      <table>
        <caption>{t('hub.board.label')}</caption>
        <thead>
          <tr>
            <th scope="col">{t('hub.board.lane')}</th>
            <th scope="col">{t('hub.board.shooter')}</th>
            <th scope="col">{t('hub.board.discipline')}</th>
            <th scope="col">{t('hub.board.shots')}</th>
            <th scope="col">{t('hub.board.total')}</th>
            <th scope="col">{t('hub.board.series')}</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => (
            <tr key={row.stationId} data-station={row.stationId}>
              <th scope="row">
                {t('hub.laneLabel', { lane: row.lane, name: row.name })}
                {row.oldSinceMs !== null && (
                  <span className="hub-board-old">
                    {t('hub.lastData', { time: wallTime(row.oldSinceMs) })}
                  </span>
                )}
              </th>
              <td>{row.shooter ?? '–'}</td>
              <td>{row.discipline ?? '–'}</td>
              <td className="hub-board-shots">{row.totals?.shots ?? '–'}</td>
              <td className="hub-board-total">
                {row.totals
                  ? t('hub.board.totalValue', {
                      total: formatTotal(row.totals, mode),
                      other: formatTotal(row.totals, otherMode),
                    })
                  : '–'}
              </td>
              <td>{row.series.length ? row.series.map((item) => formatTotal(item, mode)).join(' ') : '–'}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}
