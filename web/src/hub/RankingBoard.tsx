import { useState } from 'react';
import { t } from '../i18n';
import { formatTotal, useScoreMode, type ScoreMode } from '../scoreMode';
import type { Totals } from '../types';
import type { BoardRow } from './boardModel';
import { wallTime } from './hubModel';
import { createRanker, rankRows } from './ranking';

/** The total with the inner tens of a full-ring score: "571-12x". */
function rankedTotal(totals: Totals, mode: ScoreMode): string {
  const total = formatTotal(totals, mode);
  return mode === 'integer' ? t('hub.ranking.innerTens', { total, inner: totals.inner_tens }) : total;
}

/**
 * The view Results of the hub (FR-HUB-009, docs/13 §5.4): the ranking of
 * the lanes in large text for a screen that all people on the range see.
 * It follows the switch Decimal | Integer of the toolbar.
 */
export default function RankingBoard({ rows }: { rows: BoardRow[] }) {
  const [mode] = useScoreMode();
  const [rank] = useState(createRanker);
  if (rows.length === 0) return <p className="hub-empty">{t('hub.empty')}</p>;
  return (
    <section className="hub-ranking" aria-label={t('hub.ranking.label')}>
      {rankRows(rows, mode, rank).map((group) => (
        <table key={group.discipline ?? ''}>
          <caption>{group.discipline ?? t('hub.ranking.noDiscipline')}</caption>
          <thead>
            <tr>
              <th scope="col">{t('hub.ranking.place')}</th>
              <th scope="col">{t('hub.board.shooter')}</th>
              <th scope="col">{t('hub.board.lane')}</th>
              <th scope="col">{t('hub.board.series')}</th>
              <th scope="col">{t('hub.board.shots')}</th>
              <th scope="col">{t('hub.board.total')}</th>
            </tr>
          </thead>
          <tbody>
            {group.rows.map(({ row, place }) => (
              <tr key={row.stationId} data-station={row.stationId}>
                <td className="hub-ranking-place">{place?.rank ?? '–'}</td>
                <th scope="row">
                  {row.shooter ?? '–'}
                  {row.oldSinceMs !== null && (
                    <span className="hub-board-old">
                      {t('hub.lastData', { time: wallTime(row.oldSinceMs) })}
                    </span>
                  )}
                </th>
                <td>{row.lane}</td>
                <td>
                  {row.series.length ? row.series.map((item) => formatTotal(item, mode)).join(' ') : '–'}
                </td>
                <td>{row.totals?.shots ?? '–'}</td>
                <td className="hub-ranking-total">
                  {row.totals ? rankedTotal(row.totals, mode) : '–'}
                  {place?.decided_by && place.decided_by !== 'total' && (
                    <span className="hub-ranking-step">{t(`hub.ranking.by.${place.decided_by}`)}</span>
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      ))}
      <p className="hub-ranking-rule">
        {t(mode === 'integer' ? 'hub.ranking.ruleInteger' : 'hub.ranking.ruleDecimal')}
      </p>
    </section>
  );
}
