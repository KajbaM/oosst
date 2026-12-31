import { Camera } from 'lucide-react';
import { changedMode, rateOf, formatOf, sizeOf } from './cameraModes';
import { t } from './i18n';
import type { CameraFrameRate, CameraModes, CameraModeSetting } from './types';

function modeText(mode: CameraModeSetting): string {
  const fps = mode.interval_denominator / Math.max(mode.interval_numerator, 1);
  return t('camera.modeLabel', {
    fourcc: mode.fourcc.trim(),
    width: mode.width,
    height: mode.height,
    fps: fps.toFixed(fps % 1 === 0 ? 0 : 2),
  });
}

/** Bandwidth estimate of the chosen mode and a lower mode when it does not fit (FR-CAP-002). */
function BandwidthNote({
  rate,
  usb,
  onUse,
}: {
  rate: CameraFrameRate | null;
  usb: CameraModes['usb'];
  onUse: (mode: CameraModeSetting) => void;
}) {
  const bandwidth = rate?.bandwidth;
  if (!bandwidth || bandwidth.estimate_mb_s === null) return null;
  const link = usb?.speed_mbps
    ? t('camera.mbitSUsbLink', { speed_mbps: usb.speed_mbps })
    : t('camera.usbLinkSpeedUnknown');
  const budget =
    bandwidth.budget_mb_s !== null
      ? t('camera.budgetSuffix', { budget_mb_s: bandwidth.budget_mb_s.toFixed(1) })
      : '';
  const level =
    bandwidth.level === 'insufficient'
      ? t('camera.notEnoughUsbBandwidth')
      : bandwidth.level === 'tight'
        ? t('camera.usbBandwidthTightOther')
        : '';
  return (
    <div
      className={`bandwidth-note bandwidth-${bandwidth.level}`}
      role="status"
      aria-label={t('camera.usbBandwidth')}
    >
      {t('camera.bandwidthAbout')} {bandwidth.estimate_mb_s.toFixed(1)} {t('camera.mbPerS')}
      {budget} ({link}){level}
      {bandwidth.suggested && (
        <button
          type="button"
          className="button button-secondary"
          onClick={() => bandwidth.suggested && onUse(bandwidth.suggested)}
        >
          {t('camera.use', { modeText: modeText(bandwidth.suggested) })}
        </button>
      )}
    </div>
  );
}

const rateKey = (rate: CameraFrameRate) => `${rate.interval_numerator}/${rate.interval_denominator}`;

interface Props {
  /** `null` until the station gives the modes of the camera. */
  modes: CameraModes | null;
  choice: CameraModeSetting | null;
  /** The mode of the camera, `null` before the first capture. */
  active: CameraModeSetting | null;
  /** The station could not read the modes. */
  failed: boolean;
  onMode: (mode: CameraModeSetting) => void;
}

/** The format, the size and the frame rate of the camera (FR-CAP-002). */
export default function CameraModePicker({ modes, choice, active, failed, onMode }: Props) {
  const sizes = formatOf(modes, choice?.fourcc)?.sizes ?? [];
  const rates = sizeOf(modes, choice)?.frame_rates ?? [];
  const rate = rateOf(rates, choice);

  function change(patch: Partial<CameraModeSetting>) {
    const next = modes && choice && changedMode(modes, { ...choice, ...patch });
    if (next) onMode(next);
  }

  function chooseRate(key: string) {
    const next = rates.find((candidate) => rateKey(candidate) === key);
    if (!next || !choice) return;
    const { interval_numerator, interval_denominator } = next;
    onMode({ ...choice, interval_numerator, interval_denominator });
  }

  return (
    <section className="settings-band modes-band">
      <div className="settings-section-heading">
        <span className="settings-section-icon">
          <Camera size={17} />
        </span>
        <div>
          <h2>{t('camera.captureMode')}</h2>
        </div>
      </div>
      {!modes || !choice ? (
        <div className="settings-empty">
          {t(failed ? 'camera.couldNotReadModes' : 'camera.loadingCameraModes')}
        </div>
      ) : (
        <div className="mode-picker-grid">
          <label>
            {t('camera.pixelFormat')}
            <select value={choice.fourcc} onChange={(event) => change({ fourcc: event.target.value })}>
              {modes.formats.map((format) => (
                <option key={format.fourcc} value={format.fourcc}>
                  {format.description} · {format.fourcc}
                </option>
              ))}
            </select>
          </label>
          <label>
            {t('camera.resolution')}
            <select
              value={`${choice.width}x${choice.height}`}
              onChange={(event) => {
                const [width, height] = event.target.value.split('x').map(Number);
                change({ width, height });
              }}
            >
              {sizes.map((size) => (
                <option key={`${size.width}x${size.height}`} value={`${size.width}x${size.height}`}>
                  {size.width} × {size.height}
                </option>
              ))}
            </select>
          </label>
          <label>
            {t('camera.frameRate')}
            <select value={rate ? rateKey(rate) : ''} onChange={(event) => chooseRate(event.target.value)}>
              {rates.map((rate) => (
                <option key={rateKey(rate)} value={rateKey(rate)}>
                  {t('camera.rateOption', {
                    fps: rate.fps.toFixed(rate.fps % 1 === 0 ? 0 : 2),
                    range: rate.range ? ` · ${rate.range}` : '',
                  })}
                </option>
              ))}
            </select>
          </label>
          <BandwidthNote rate={rate ?? null} usb={modes.usb} onUse={onMode} />
          <div className="active-mode-note">
            {active
              ? t('camera.activeFps', {
                  fourcc: active.fourcc,
                  width: active.width,
                  height: active.height,
                  value: (active.interval_denominator / active.interval_numerator).toFixed(1),
                })
              : t('camera.modeNotYetApplied')}
          </div>
        </div>
      )}
    </section>
  );
}
