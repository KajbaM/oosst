import { Fragment, memo, type KeyboardEvent, type MouseEvent } from 'react';
import { Ban, CircleCheck, Columns3, Crosshair, Play, RotateCcw, Trash2 } from 'lucide-react';
import {
  classicColumns,
  formatMetricValue,
  shownUnit,
  metricDefinitions,
  type MetricCollection,
} from './analysisPreferences';
import { formatShotScore, type ScoreMode } from './scoreMode';
import { t } from './i18n';
import { countsAsZero, endsElimination, shotLabel, shotName } from './shotNumbers';
import { shotDirection } from './ShotSummary';
import type { Shot } from './types';
import { jsonCodec, useViewSetting } from './viewSettings';
import './ShotTable.css';
import { fixed } from './decimalText';

/** Built-in columns; metric columns use the metric registry keys. */
const BUILT_IN = [
  { key: 'no', label: t('shotTable.no'), unit: '', title: t('shotTable.shotNumber') },
  { key: 'd', label: t('shotTable.d'), unit: '', title: t('shotTable.direction8WayArrow') },
  { key: 'r', label: t('shotTable.r'), unit: '', title: t('shotTable.score') },
  { key: 't', label: t('shotTable.time'), unit: 's', title: t('shotTable.shotTime') },
  { key: 'x', label: t('shotTable.x'), unit: 'mm', title: t('shotTable.horizontalPosition') },
  { key: 'y', label: t('shotTable.y'), unit: 'mm', title: t('shotTable.verticalPosition') },
  { key: 'ten', label: t('shotTable.innerTen'), unit: '', title: t('shotTable.innerTen') },
];

const columnsCodec = jsonCodec(
  (value): value is string[] => Array.isArray(value) && value.every((item) => typeof item === 'string'),
);

interface Column {
  key: string;
  label: string;
  unit: string;
  title: string;
  decimals?: number;
}

export function availableColumns(): Column[] {
  return [
    ...BUILT_IN,
    ...metricDefinitions().map((metric) => ({
      key: metric.key,
      label: metric.short ?? metric.label,
      unit: metric.unit,
      title: metric.label,
      decimals: metric.decimals,
    })),
  ];
}

interface Props {
  shots: Shot[];
  metrics: MetricCollection | null;
  running: boolean;
  mode: ScoreMode;
  onReplay: (number: number) => void;
  /**
   * Delete or restore a shot by engine id (FR-SES-006). Without it the
   * table is read-only (History): rows have Replay only.
   */
  onEdit?: (name: 'shot.delete' | 'shot.restore', shotId: number) => void;
  /**
   * Excludes a shot from statistics or includes it again (FR-SES-005).
   * Without it the table has no exclude action.
   */
  onExclude?: (shot: Shot, excluded: boolean) => void;
  /** Record number of the highlighted row (the History replay). */
  selected?: number | null;
  /** Live lists the newest shot first; History lists the shots in time order. */
  newestFirst?: boolean;
  /** Match shot numbers with an elimination point after them (FR-MOD-006). */
  eliminationPoints?: number[];
  /** The note texts of each shot by record number: the row tooltip (FR-COACH-005). */
  notes?: ReadonlyMap<number, readonly string[]>;
  /**
   * Selects a row by record number, or clears the selection with null
   * (the Coach view, FR-COACH-005). Without it the rows are not selectable.
   */
  onSelect?: (number: number | null) => void;
  /** A tick column for the trace compare (FR-REP-004). */
  ticks?: { ticked: readonly number[]; limit: number; onTick: (number: number) => void };
}

const NO_POINTS: number[] = [];

/** The row tooltip with the notes of the shot, or none. */
function noteTitle(texts: readonly string[] | undefined): string | undefined {
  return texts?.length ? t('shot.notesTitle', { notes: texts.join('\n') }) : undefined;
}

/**
 * The props of a selectable row. A click or Enter selects the row, and a
 * second one clears the selection. The row buttons keep their own action.
 */
function selectable(number: number, isSelected: boolean, onSelect: (number: number | null) => void) {
  const toggle = () => onSelect(isSelected ? null : number);
  return {
    tabIndex: 0,
    'aria-selected': isSelected,
    onClick: (event: MouseEvent<HTMLTableRowElement>) => {
      if (!(event.target as HTMLElement).closest('button, summary, input')) toggle();
    },
    onKeyDown: (event: KeyboardEvent<HTMLTableRowElement>) => {
      if (event.target !== event.currentTarget || (event.key !== 'Enter' && event.key !== ' ')) return;
      event.preventDefault();
      toggle();
    },
  };
}

/**
 * Session shot log with the per-client column choice (FR-LIVE-003,
 * docs/13 §5.3), in Live and History (FR-REP-009). The action column stays
 * at the right edge while the other columns scroll. Memoised so live trace
 * frames do not re-render it.
 */
const ShotTable = memo(function ShotTable({
  shots,
  metrics,
  running,
  mode,
  onReplay,
  onEdit,
  onExclude,
  selected = null,
  newestFirst = true,
  eliminationPoints = NO_POINTS,
  notes,
  onSelect,
  ticks,
}: Props) {
  const [chosen, setChosen] = useViewSetting('live', 'columns', columnsCodec, classicColumns());
  const all = availableColumns();
  const columns = all.filter((column) => chosen.includes(column.key));
  const byNumber = new Map(metrics?.rows.map((row) => [row.number, row.metrics]));
  const picker = (
    <details
      className="column-picker"
      onToggle={(event) => {
        // The panel is fixed so that the scrolling table does not clip it.
        const details = event.currentTarget;
        const summary = details.querySelector('summary')?.getBoundingClientRect();
        const panel = details.querySelector<HTMLElement>('.column-picker-panel');
        if (!summary || !panel) return;
        // On a wide screen, the footer stays at the end of the window and
        // covers what is behind it.
        const footer = document.querySelector('.status-footer')?.getBoundingClientRect();
        const end = Math.min(window.innerHeight, footer?.top ?? Infinity);
        const below = end - summary.bottom > 240;
        panel.style.right = `${Math.max(4, window.innerWidth - summary.right)}px`;
        panel.style.top = below ? `${summary.bottom + 4}px` : '';
        panel.style.bottom = below ? '' : `${window.innerHeight - summary.top + 4}px`;
        panel.style.maxHeight = `${Math.max(120, below ? end - summary.bottom - 12 : summary.top - 12)}px`;
      }}
    >
      <summary aria-label={t('shotTable.shotTableColumns')} title={t('shotTable.shotTableColumns')}>
        <Columns3 size={14} />
      </summary>
      <div className="column-picker-panel" role="group" aria-label={t('shotTable.visibleColumns')}>
        <button type="button" className="text-action" onClick={() => setChosen(classicColumns())}>
          {t('shotTable.classicColumns')}
        </button>
        {all.map((column) => (
          <label key={column.key} title={column.title}>
            <input
              type="checkbox"
              checked={chosen.includes(column.key)}
              onChange={(event) =>
                setChosen(
                  event.target.checked
                    ? all.map((item) => item.key).filter((key) => key === column.key || chosen.includes(key))
                    : chosen.filter((key) => key !== column.key),
                )
              }
            />
            {column.label === column.title ? column.label : `${column.label} · ${column.title}`}
          </label>
        ))}
      </div>
    </details>
  );
  if (!shots.length)
    return (
      <div className="empty-row">
        <span className="empty-icon">
          <Crosshair size={18} />
        </span>
        <span>{running ? t('shotTable.yourFirstShotWill') : t('shotTable.noShotsRecordedSession')}</span>
        {picker}
      </div>
    );
  const cell = (shot: Shot, key: string) => {
    if (key === 'no')
      return (
        <>
          <span className="shot-number">{shotLabel(shot)}</span>
          {shot.status === 'excluded' && (
            <span className="excluded-mark" title={t('shot.excludedTitle')}>
              {t('shot.excludedMark')}
            </span>
          )}
          {shot.out_of_window && (
            <span
              className="window-mark"
              title={t(countsAsZero(shot) ? 'shot.outsideZeroTitle' : 'shot.outsideTitle')}
            >
              {t('shot.outsideMark')}
            </span>
          )}
          {shot.pos_approx && (
            <span className="approx-mark" title={t('shot.approxTitle')}>
              {t('shot.approxMark')}
            </span>
          )}
        </>
      );
    if (key === 'd') return <span className="direction-cell">{shotDirection(shot)?.arrow ?? '·'}</span>;
    if (key === 'r')
      return (
        <>
          <span className="score-pill">{formatShotScore(shot, mode)}</span>
          {shot.inner_ten && <span className="x-mark">{t('shotTable.x')}</span>}
        </>
      );
    if (key === 't') return (shot.t_us / 1_000_000).toFixed(2);
    if (key === 'ten') return shot.inner_ten ? 'X' : '--';
    if (key === 'x') return fixed(shot.x_mm, 2);
    if (key === 'y') return fixed(shot.y_mm, 2);
    const column = all.find((item) => item.key === key);
    const value = byNumber.get(shot.number)?.[key];
    const unit = column?.unit ?? '';
    const plain = typeof value === 'number' && Number.isFinite(value) && shownUnit(unit) === unit;
    if (plain && column?.decimals !== undefined) return fixed(value, column.decimals);
    return formatMetricValue(value, unit);
  };
  return (
    <div className="table-scroll">
      <table aria-label={t('shotTable.shotList')}>
        <thead>
          <tr>
            {ticks && (
              <th key="tick" className="tick-column" title={t('overlay.tickHeader', { limit: ticks.limit })}>
                {t('overlay.compare')}
              </th>
            )}
            {columns.map((column) => (
              <th key={column.key} title={column.title} data-column={column.key}>
                {column.label}
                {shownUnit(column.unit) && <small className="column-unit">{shownUnit(column.unit)}</small>}
              </th>
            ))}
            <th key="actions" className="row-actions">
              {picker}
            </th>
          </tr>
        </thead>
        <tbody>
          {(newestFirst ? [...shots].reverse() : shots).map((shot) => {
            // The marker row sits between the shot and the next shot.
            const marker = endsElimination(shot, eliminationPoints) && (
              <tr className="elimination-row" data-after={shot.display_number}>
                <td colSpan={columns.length + (ticks ? 2 : 1)}>
                  {t('elimination.marker', { number: shot.display_number ?? 0 })}
                </td>
              </tr>
            );
            return (
              <Fragment key={shot.number}>
                {newestFirst && marker}
                <tr
                  className={
                    [
                      shot.status === 'deleted' && 'shot-deleted',
                      shot.status === 'excluded' && 'shot-excluded',
                      shot.number === selected && 'selected',
                    ]
                      .filter(Boolean)
                      .join(' ') || undefined
                  }
                  data-number={shot.number}
                  data-status={shot.status ?? 'valid'}
                  data-kind={shot.kind ?? 'practice'}
                  title={noteTitle(notes?.get(shot.number))}
                  {...(onSelect && selectable(shot.number, shot.number === selected, onSelect))}
                >
                  {ticks && (
                    <td className="tick-column">
                      <input
                        type="checkbox"
                        aria-label={t('overlay.tick', { shot: shotName(shot) })}
                        checked={ticks.ticked.includes(shot.number)}
                        disabled={
                          shot.status === 'deleted' ||
                          (!ticks.ticked.includes(shot.number) && ticks.ticked.length >= ticks.limit)
                        }
                        onChange={() => ticks.onTick(shot.number)}
                      />
                    </td>
                  )}
                  {columns.map((column) => (
                    <td key={column.key} data-column={column.key}>
                      {cell(shot, column.key)}
                    </td>
                  ))}
                  <td className="row-actions">
                    <button
                      className="button button-secondary icon-button"
                      aria-label={t('shot.replay', { shot: shotName(shot) })}
                      title={t('shot.replay', { shot: shotName(shot) })}
                      onClick={() => onReplay(shot.number)}
                    >
                      <Play size={13} />
                    </button>
                    {onExclude &&
                      shot.status !== 'deleted' &&
                      (shot.status === 'excluded' ? (
                        <button
                          className="button button-secondary icon-button"
                          aria-label={t('shot.include', { shot: shotName(shot) })}
                          title={t('shot.include', { shot: shotName(shot) })}
                          onClick={() => onExclude(shot, false)}
                        >
                          <CircleCheck size={13} />
                        </button>
                      ) : (
                        <button
                          className="button button-secondary icon-button"
                          aria-label={t('shot.exclude', { shot: shotName(shot) })}
                          title={t('shot.exclude', { shot: shotName(shot) })}
                          onClick={() => onExclude(shot, true)}
                        >
                          <Ban size={13} />
                        </button>
                      ))}
                    {onEdit &&
                      (shot.status === 'deleted' ? (
                        <button
                          className="button button-secondary icon-button"
                          aria-label={t('shot.restore', { shot: shotName(shot) })}
                          title={t('shotTable.restoreShot')}
                          onClick={() => onEdit('shot.restore', shot.id ?? shot.number - 1)}
                        >
                          <RotateCcw size={13} />
                        </button>
                      ) : (
                        <button
                          className="button button-secondary icon-button"
                          aria-label={t('shot.delete', { shot: shotName(shot) })}
                          title={t('shotTable.deleteShot')}
                          onClick={() => onEdit('shot.delete', shot.id ?? shot.number - 1)}
                        >
                          <Trash2 size={13} />
                        </button>
                      ))}
                  </td>
                </tr>
                {!newestFirst && marker}
              </Fragment>
            );
          })}
        </tbody>
      </table>
    </div>
  );
});

export default ShotTable;
