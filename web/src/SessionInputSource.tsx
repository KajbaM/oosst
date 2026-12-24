import { Camera, Radio, Settings } from 'lucide-react';
import { formatBytes } from './diagnostics';
import { t } from './i18n';
import { readinessLines, type Readiness, type ReadinessKey } from './readiness';
import { useReadiness } from './readinessPoll';
import { readinessGroup, type SettingsGroup } from './settingsGroups';

export type InputMode = 'camera' | 'simulator';

/** The readiness items that a camera session needs, in the order of the setup. */
export const CAMERA_SESSION_ITEMS = ['camera', 'microphone', 'calibration'] as const satisfies ReadinessKey[];

type CameraSessionItem = (typeof CAMERA_SESSION_ITEMS)[number];

/** The items of a camera session that are not ready (FR-SES-001). */
export function missingForCamera(readiness: Readiness): CameraSessionItem[] {
  return CAMERA_SESSION_ITEMS.filter((key) => readiness[key].status === 'fail');
}

/**
 * The input source of the New session dialog (FR-SES-001, docs/13 §4). The
 * camera is the first choice. When something of the camera setup is missing,
 * the dialog says it before the user creates the session, with the button
 * that opens the correct settings.
 */
export default function SessionInputSource({
  value,
  setValue,
  targetId,
  onOpenSettings,
}: {
  value: InputMode;
  setValue: (value: InputMode) => void;
  targetId: string;
  /** Opens the Settings group that fixes an item; absent without the Settings view. */
  onOpenSettings?: (group: SettingsGroup) => void;
}) {
  const { readiness } = useReadiness(value === 'camera' ? targetId : null);
  const missing = readiness ? missingForCamera(readiness) : [];
  const lines = readiness ? readinessLines(readiness, formatBytes) : null;
  const option = (mode: InputMode, Icon: typeof Camera, label: string) => (
    <button
      type="button"
      className={value === mode ? 'input-mode-option active' : 'input-mode-option'}
      aria-pressed={value === mode}
      onClick={() => setValue(mode)}
    >
      <Icon size={15} aria-hidden="true" /> {label}
    </button>
  );
  return (
    <>
      <label>{t('app.inputSource')}</label>
      <div className="input-mode-switch" role="group" aria-label={t('app.sessionInputSource')}>
        {option('camera', Camera, t('app.camera'))}
        {option('simulator', Radio, t('app.inputSimulator'))}
      </div>
      <p className="dialog-hint">
        {value === 'simulator'
          ? t('app.syntheticTraceShotsPractice')
          : t('app.cameraTrackingNativeThreshold')}
      </p>
      {lines && missing.length > 0 && (
        <ul className="camera-session-missing" role="status" aria-label={t('session.cameraMissing')}>
          {missing.map((key) => (
            <li key={key} data-readiness-item={key}>
              <span>{lines[key]}</span>
              {onOpenSettings && (
                <button
                  type="button"
                  className="button button-secondary"
                  onClick={() => onOpenSettings(readinessGroup(key))}
                >
                  <Settings size={14} aria-hidden="true" /> {t(`session.fix.${key}`)}
                </button>
              )}
            </li>
          ))}
        </ul>
      )}
    </>
  );
}
