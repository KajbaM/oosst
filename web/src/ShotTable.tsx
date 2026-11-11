import { memo } from 'react';
import { Columns3, Crosshair, Play, RotateCcw, Trash2 } from 'lucide-react';
import { formatMetricValue, metricDefinitions, type MetricCollection } from './analysisPreferences';
import { formatShotScore, type ScoreMode } from './scoreMode';
import { t } from './i18n';
import { shotLabel, shotName } from './shotNumbers';
import { shotDirection } from './ShotSummary';
import type { Shot } from './types';
import { jsonCodec, useViewSetting } from './viewSettings';
import './ShotTable.css';

/** Built-in columns; metric columns use the metric registry keys. */
const BUILT_IN = [
  { key: 'no', label: 'No', unit: '', title: 'Shot number' },
  { key: 'd', label: 'D', unit: '', title: 'Direction (8-way arrow)' },
  { key: 'r', label: 'R', unit: '', title: 'Score' },
  { key: 'x', label: 'X', unit: 'mm', title: 'Horizontal position' },
  { key: 'y', label: 'Y', unit: 'mm', title: 'Vertical position' },
];
/** The SCATT column set (docs/13 §5.3): the default of every browser. */
export const SCATT_COLUMNS = [
  'no',
  'd',
  'r',
  'aiming_time_s',
  'p10_0',
  'p10a0',
  's1_mm_s',
  's2_mm_s',
  'da_mm',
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
  /** Delete or restore a shot by engine id (FR-SES-006). */
  onEdit?: (name: 'shot.delete' | 'shot.restore', shotId: number) => void;
}

/**
 * Session shot log with the per-client column choice (FR-LIVE-003,
 * docs/13 §5.3); memoised so live trace frames do not re-render it.
 */
const ShotTable = memo(function ShotTable({ shots, metrics, running, mode, onReplay, onEdit }: Props) {
  const [chosen, setChosen] = useViewSetting('live', 'columns', columnsCodec, SCATT_COLUMNS);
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
        const below = window.innerHeight - summary.bottom > 240;
        panel.style.right = `${Math.max(4, window.innerWidth - summary.right)}px`;
        panel.style.top = below ? `${summary.bottom + 4}px` : '';
        panel.style.bottom = below ? '' : `${window.innerHeight - summary.top + 4}px`;
        panel.style.maxHeight = `${Math.max(120, below ? window.innerHeight - summary.bottom - 12 : summary.top - 12)}px`;
      }}
    >
      <summary aria-label="Shot table columns" title="Shot table columns">
        <Columns3 size={14} />
      </summary>
      <div className="column-picker-panel" role="group" aria-label="Visible columns">
        <button type="button" className="text-action" onClick={() => setChosen(SCATT_COLUMNS)}>
          SCATT columns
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
        <span>{running ? 'Your first shot will appear here.' : 'No shots recorded in this session.'}</span>
        {picker}
      </div>
    );
  const cell = (shot: Shot, key: string) => {
    if (key === 'no') return <span className="shot-number">{shotLabel(shot)}</span>;
    if (key === 'd') return <span className="direction-cell">{shotDirection(shot)?.arrow ?? '·'}</span>;
    if (key === 'r')
      return (
        <>
          <span className="score-pill">{formatShotScore(shot, mode)}</span>
          {shot.inner_ten && <span className="x-mark">X</span>}
        </>
      );
    if (key === 'x') return shot.x_mm.toFixed(2);
    if (key === 'y') return shot.y_mm.toFixed(2);
    const column = all.find((item) => item.key === key);
    const value = byNumber.get(shot.number)?.[key];
    if (typeof value === 'number' && Number.isFinite(value) && column?.decimals !== undefined)
      return value.toFixed(column.decimals);
    return formatMetricValue(value, column?.unit ?? '');
  };
  return (
    <div className="table-scroll">
      <table aria-label="Shot list">
        <thead>
          <tr>
            {columns.map((column) => (
              <th key={column.key} title={column.title} data-column={column.key}>
                {column.label}
                {column.unit && <small>{column.unit}</small>}
              </th>
            ))}
            <th key="picker">{picker}</th>
            {onEdit && <th key="edit">EDIT</th>}
          </tr>
        </thead>
        <tbody>
          {[...shots].reverse().map((shot) => (
            <tr
              key={shot.number}
              className={shot.status === 'deleted' ? 'shot-deleted' : undefined}
              data-status={shot.status ?? 'valid'}
              data-kind={shot.kind ?? 'practice'}
            >
              {columns.map((column) => (
                <td key={column.key}>{cell(shot, column.key)}</td>
              ))}
              <td>
                <button
                  className="button button-secondary icon-button"
                  aria-label={t('shot.replay', { shot: shotName(shot) })}
                  title={t('shot.replay', { shot: shotName(shot) })}
                  onClick={() => onReplay(shot.number)}
                >
                  <Play size={13} />
                </button>
              </td>
              {onEdit && (
                <td>
                  {shot.status === 'deleted' ? (
                    <button
                      className="button button-secondary icon-button"
                      aria-label={t('shot.restore', { shot: shotName(shot) })}
                      title="Restore shot"
                      onClick={() => onEdit('shot.restore', shot.id ?? shot.number - 1)}
                    >
                      <RotateCcw size={13} />
                    </button>
                  ) : (
                    <button
                      className="button button-secondary icon-button"
                      aria-label={t('shot.delete', { shot: shotName(shot) })}
                      title="Delete shot"
                      onClick={() => onEdit('shot.delete', shot.id ?? shot.number - 1)}
                    >
                      <Trash2 size={13} />
                    </button>
                  )}
                </td>
              )}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
});

export default ShotTable;
