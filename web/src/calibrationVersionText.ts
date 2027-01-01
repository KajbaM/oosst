import { t } from './i18n';

/** The part of a calibration version that its summary line shows. */
interface VersionSummary {
  created_utc: string;
  reason: string;
  /** A version without a value has the value 0. */
  params: { orientation?: { rotate?: number }; roll_deg?: number; zero_mm?: [number, number] };
}

/** At most two decimals: 5 stays "5". */
const short = (value: number) => Number(value.toFixed(2));

/** The summary line of a calibration version. */
export function calibrationVersionText({ created_utc, reason, params }: VersionSummary): string {
  return t('calibration.versionSummary', {
    time: new Date(created_utc).toLocaleString(),
    reason,
    rotate: params.orientation?.rotate ?? 0,
    roll: short(params.roll_deg ?? 0),
    x: short(params.zero_mm?.[0] ?? 0),
    y: short(params.zero_mm?.[1] ?? 0),
  });
}
