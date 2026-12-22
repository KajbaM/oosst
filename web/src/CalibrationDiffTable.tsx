import { calibrationDiff } from './calibrationDiff';
import { t } from './i18n';

/** The changed values between two calibrations (FR-SET-005, docs/13 §7.5). */
export default function CalibrationDiffTable({
  label,
  before,
  after,
}: {
  label: string;
  before: unknown;
  after: unknown;
}) {
  const rows = calibrationDiff(before, after);
  return (
    <table className="calibration-diff" aria-label={label}>
      <thead>
        <tr>
          <th>{t('calibration.diff.field')}</th>
          <th>{t('calibration.diff.before')}</th>
          <th>{t('calibration.diff.after')}</th>
        </tr>
      </thead>
      <tbody>
        {rows.length === 0 && (
          <tr>
            <td colSpan={3}>{t('calibration.diff.none')}</td>
          </tr>
        )}
        {rows.map((row) => (
          <tr key={row.path} data-path={row.path}>
            <td>{row.path}</td>
            <td>{row.before}</td>
            <td>{row.after}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}
