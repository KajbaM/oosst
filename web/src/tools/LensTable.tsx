import { t } from '../i18n';
import { lensTable, type LensInputs, type LensRow, type ToolDiscipline, type ToolTarget } from './toolsModel';

/** The verdict of a lens: a word, so that the colour is not the only sign. */
function verdict(row: LensRow): string {
  if (row.best) return t('tools.lensTable.best');
  return t(`tools.lensTable.${row.black_px_range}`);
}

/**
 * The comparison of the usual lenses (FR-TOOL-006, docs/06 §3): what the
 * camera sees with each lens, and the first choice. A click on a lens uses
 * its focal length in the calculator above.
 */
export default function LensTable({
  discipline,
  target,
  inputs,
  focal,
  onSelect,
}: {
  discipline: ToolDiscipline;
  target: ToolTarget;
  inputs: Omit<LensInputs, 'given'> & { height_px: number; wanted_black_px: number };
  /** The focal length in the calculator, or null. */
  focal: number | null;
  onSelect: (focal_mm: number) => void;
}) {
  const answer = lensTable(discipline, target, inputs);
  if (!answer.ok) return null;
  return (
    <div className="tool-table">
      <h3>{t('tools.lensTable.title')}</h3>
      <p className="tool-help">{t('tools.lensTable.help')}</p>
      <div className="tool-table-scroll">
        <table aria-label={t('tools.lensTable.title')}>
          <thead>
            <tr>
              <th scope="col">{t('tools.focal')}</th>
              <th scope="col">{t('tools.blackPx')}</th>
              <th scope="col">{t('tools.lensTable.fov')}</th>
              <th scope="col">{t('tools.lensTable.travel')}</th>
              <th scope="col">{t('tools.lensTable.verdict')}</th>
            </tr>
          </thead>
          <tbody>
            {answer.result.map((row) => (
              <tr
                key={row.focal_mm}
                data-focal={row.focal_mm}
                data-verdict={row.best ? 'best' : row.black_px_range}
              >
                <th scope="row">
                  <button
                    type="button"
                    className="button button-secondary"
                    aria-pressed={focal === row.focal_mm}
                    aria-label={t('tools.lensTable.use', { focal: row.focal_mm })}
                    onClick={() => onSelect(row.focal_mm)}
                  >
                    {row.focal_mm}
                  </button>
                </th>
                <td>{row.black_px.toFixed(0)}</td>
                <td>
                  {t('tools.unit.cardMm', {
                    width: row.fov_x_mm.toFixed(0),
                    height: row.fov_y_mm.toFixed(0),
                  })}
                </td>
                <td>
                  {row.travel_mm > 0
                    ? t('tools.lensTable.travelMm', { value: row.travel_mm.toFixed(0) })
                    : '–'}
                </td>
                <td>{verdict(row)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}
