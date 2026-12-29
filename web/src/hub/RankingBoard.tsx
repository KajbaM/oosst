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

const timeOfDay = (ms: number) => new Date(ms).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });

/**
 * The view Results of the hub (FR-HUB-009, docs/13 §5.4): the ranking of
 * the lanes in large text for a screen that all people on the range see.
 * It follows the switch Decimal | Integer of the toolbar.
 */
export default function RankingBoard({
  rows,
  start = false,
}: {
  rows: BoardRow[];
  /** Shows the start time of each session (FR-HUB-011). */
  start?: boolean;
}) {
  const [mode] = useScoreMode();
  const [rank] = useState(createRanker);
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
              {start && <th scope="col">{t('hub.ranking.start')}</th>}
              <th scope="col">{t('hub.board.series')}</th>
              <th scope="col">{t('hub.board.shots')}</th>
              <th scope="col">{t('hub.board.total')}</th>
            </tr>
          </thead>
          <tbody>
            {group.rows.map(({ row, place }) => (
              <tr key={row.id} data-station={row.id}>
                <td className="hub-ranking-place">{place?.rank ?? '–'}</td>
                <th scope="row">
                  {row.shooter ?? '–'}
                  {row.oldSinceMs !== null && (
                    <span className="hub-board-old">
                      {t('hub.lastData', { time: wallTime(row.oldSinceMs) })}
                    </span>
                  )}
                </th>
                <td>{row.lane ?? '–'}</td>
                {start && (
                  <td>{row.startedMs === null ? t('hub.ranking.onLane') : timeOfDay(row.startedMs)}</td>
                )}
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
