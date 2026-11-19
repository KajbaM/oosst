import { useState } from 'react';
import { errorMessage, requestJson } from './api';
import type { StationDiagnostics } from './diagnostics';
import { t } from './i18n';
import { SIMULATOR_EVENTS, simulatorEvent, type SimulatorEventType } from './simulatorEvents';

interface Injected {
  event: { type: SimulatorEventType; t_s: number };
}

type Result = { tone: 'ok'; text: string } | { tone: 'error'; text: string };

function Value({ name, value, text }: { name: string; value: number | string; text?: string }) {
  return (
    <dd data-sim-value={name} data-value={value}>
      {text ?? value}
    </dd>
  );
}

/**
 * Dev-mode simulator controls (FR-SIM-003, docs/19 §4.4). The station
 * shows them only with simulated devices (`--simulate`), and only to a
 * client that can send the `sim.*` commands. Each control posts one fault
 * or noise event. The state list shows what the station reports for it.
 */
export default function SimulatorControls({ doc }: { doc: StationDiagnostics }) {
  const [values, setValues] = useState<Record<SimulatorEventType, string>>(
    () =>
      Object.fromEntries(SIMULATOR_EVENTS.map((event) => [event.type, String(event.initial)])) as Record<
        SimulatorEventType,
        string
      >,
  );
  const [busy, setBusy] = useState<SimulatorEventType | null>(null);
  const [result, setResult] = useState<Result | null>(null);
  const simulator = doc.simulator;
  if (!simulator?.active) return null;

  async function inject(type: SimulatorEventType, label: string) {
    setBusy(type);
    setResult(null);
    try {
      const body = await requestJson<Injected>('/api/v1/simulator/events', {
        method: 'POST',
        body: JSON.stringify(simulatorEvent(type, Number(values[type]))),
      });
      setResult({ tone: 'ok', text: t('sim.injected', { event: label, time: body.event.t_s.toFixed(1) }) });
    } catch (reason) {
      setResult({ tone: 'error', text: t('sim.failed', { message: errorMessage(reason) }) });
    } finally {
      setBusy(null);
    }
  }

  const microphone = simulator.microphone;
  const microphoneState =
    microphone.connected === false
      ? t('sim.state.lost')
      : microphone.dropout
        ? t('sim.state.dropout')
        : t('sim.state.connected');
  return (
    <section className="diag-section sim-controls" aria-label={t('sim.title')}>
      <header>
        <h2>{t('sim.title')}</h2>
        <span className="eyebrow">{t('sim.eyebrow')}</span>
      </header>
      <p className="diag-note">{t('sim.help')}</p>
      <div className="sim-events">
        {SIMULATOR_EVENTS.map((event) => {
          const label = t(event.label);
          return (
            <div className="sim-event" key={event.type} data-sim-event={event.type}>
              <label>
                <span>{label}</span>
                <input
                  type="number"
                  step={event.step}
                  aria-label={`${label} ${t(event.parameter)}`}
                  value={values[event.type]}
                  onChange={(change) => setValues({ ...values, [event.type]: change.target.value })}
                />
                <small>{t(event.parameter)}</small>
              </label>
              <button
                type="button"
                className="button button-secondary"
                aria-label={t('sim.injectLabel', { event: label.toLowerCase() })}
                disabled={busy !== null}
                onClick={() => void inject(event.type, label)}
              >
                {t('sim.inject')}
              </button>
            </div>
          );
        })}
      </div>
      {result && (
        <p className={result.tone === 'ok' ? 'sim-result' : 'sim-result sim-error'} role="status">
          {result.text}
        </p>
      )}
      <dl aria-label={t('sim.state.label')}>
        <dt>{t('sim.state.camera')}</dt>
        <Value
          name="camera"
          value={simulator.camera.connected ? 'connected' : 'lost'}
          text={simulator.camera.connected ? t('sim.state.connected') : t('sim.state.lost')}
        />
        <dt>{t('sim.state.cameraDisconnects')}</dt>
        <Value name="camera_disconnects" value={simulator.camera.disconnects ?? 0} />
        <dt>{t('sim.state.microphone')}</dt>
        <Value
          name="microphone"
          value={microphone.connected === false ? 'lost' : microphone.dropout ? 'dropout' : 'connected'}
          text={microphoneState}
        />
        <dt>{t('sim.state.microphoneDisconnects')}</dt>
        <Value name="microphone_disconnects" value={microphone.disconnects ?? 0} />
        <dt>{t('sim.state.samplesLost')}</dt>
        <Value name="samples_lost" value={microphone.samples_lost} />
        <dt>{t('sim.state.clockResyncs')}</dt>
        <Value name="clock_resyncs" value={doc.audio.clock?.resyncs ?? 0} />
        <dt>{t('sim.state.events')}</dt>
        <Value name="events" value={simulator.events ?? 0} />
      </dl>
    </section>
  );
}
