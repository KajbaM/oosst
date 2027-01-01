import { useMemo, useState } from 'react';
import { Plus, Save, Trash2 } from 'lucide-react';
import { preset_timeline_json, validate_preset_json } from '../pkg/oosst_wasm';
import { errorProblems } from './api';
import { t } from './i18n';
import { tabListKeyDown } from './keyboard';
import { useDraft } from './useDraft';
import {
  PHASE_FIELDS,
  PRESET_FIELDS,
  SIGNAL_FIELDS,
  SIGNAL_VALUES,
  STAGE_FIELDS,
  WINDOW_TYPES,
  choiceLabel,
  fieldText,
  fieldValue,
  formatRange,
  getAt,
  groupProblems,
  newPhase,
  newSignal,
  newStage,
  setAt,
  signalValueLabel,
  toggleFlag,
  windowFields,
  windowsOfType,
  type Field,
  type Json,
  type JsonObject,
  type PresetProblem,
  type PresetTimeline,
} from './presetForm';

type Change = (path: string, value: Json | undefined) => void;

function Problems({ messages }: { messages?: string[] }) {
  if (!messages?.length) return null;
  return (
    <ul className="preset-problems">
      {messages.map((message, index) => (
        <li key={index}>{message}</li>
      ))}
    </ul>
  );
}

/**
 * A text control that keeps the typed text while it gives the same value,
 * so "1." stays on the screen while the user types "1.5".
 */
function TextControl({
  field,
  value,
  onChange,
}: {
  field: Field;
  value: Json | undefined;
  onChange: (v: Json | undefined) => void;
}) {
  const [draft, setDraft] = useState(() => fieldText(field, value));
  const [shown, setShown] = useState(value);
  if (shown !== value) {
    setShown(value);
    if (JSON.stringify(fieldValue(field, draft, value)) !== JSON.stringify(value))
      setDraft(fieldText(field, value));
  }
  // A decimal keypad has no "-" for a random time and no separator for a list.
  const kind = field.kind === 'number' || field.kind === 'integer' ? 'decimal' : 'text';
  return (
    <input
      value={draft}
      inputMode={kind}
      title={field.kind === 'duration' ? t('presetEditor.durationHint') : undefined}
      list={field.suggest ? 'preset-signal-values' : undefined}
      onChange={(event) => {
        setDraft(event.target.value);
        onChange(fieldValue(field, event.target.value, value));
      }}
    />
  );
}

/** One field: its label, its control and the core problems at the field. */
function FieldView(props: {
  doc: JsonObject;
  path: string;
  field: Field;
  problems: Map<string, string[]>;
  onChange: Change;
}) {
  const { doc, path, field, problems, onChange } = props;
  const value = getAt(doc, path);
  const set = (next: Json | undefined) => onChange(path, next);
  const label = (choice: string) => {
    const key = choiceLabel(field.key, choice);
    return key ? t(key) : choice;
  };
  let control: React.ReactNode;
  if (field.kind === 'boolean') {
    control = (
      <input type="checkbox" checked={value === true} onChange={(event) => set(event.target.checked)} />
    );
  } else if (field.kind === 'flags') {
    control = (
      <span className="preset-flags">
        {(field.choices ?? []).map((flag) => (
          <label key={flag}>
            <input
              type="checkbox"
              checked={Array.isArray(value) && value.includes(flag)}
              onChange={() => set(toggleFlag(value, flag))}
            />
            {label(flag)}
          </label>
        ))}
      </span>
    );
  } else if (field.kind === 'choice' || field.kind === 'toggle') {
    const choices = field.kind === 'toggle' ? ['', 'true', 'false'] : (field.choices ?? []);
    const name = (choice: string) => {
      if (choice === 'true') return t('presetEditor.yes');
      if (choice === 'false') return t('presetEditor.no');
      if (choice === '') return t(field.empty === 'null' ? 'presetEditor.none' : 'presetEditor.default');
      return label(choice);
    };
    control = (
      <select
        value={fieldText(field, value)}
        onChange={(event) => set(fieldValue(field, event.target.value, value))}
      >
        {choices.map((choice) => (
          <option key={choice} value={choice}>
            {name(choice)}
          </option>
        ))}
      </select>
    );
  } else {
    control = <TextControl field={field} value={value} onChange={set} />;
  }
  const flags = field.kind === 'flags';
  return (
    <div className={`preset-field${field.kind === 'boolean' ? ' preset-check' : ''}`} data-field={path}>
      {flags ? (
        <div role="group" aria-label={t(field.label)}>
          <span>{t(field.label)}</span>
          {control}
        </div>
      ) : (
        <label>
          <span>{t(field.label)}</span>
          {control}
        </label>
      )}
      <Problems messages={problems.get(path)} />
    </div>
  );
}

function PhaseView(props: {
  doc: JsonObject;
  index: number;
  problems: Map<string, string[]>;
  onChange: Change;
}) {
  const { doc, index, problems, onChange } = props;
  const base = `phases[${index}]`;
  // The JSON tab can hold a phase that is not an object: the core parser reports it.
  const raw = getAt(doc, base);
  const phase: JsonObject = raw && typeof raw === 'object' && !Array.isArray(raw) ? raw : {};
  const windows = phase.windows;
  const windowType =
    windows && typeof windows === 'object' && !Array.isArray(windows) ? String(windows.type) : '';
  const stages = getAt(doc, `${base}.windows.stages`);
  const signals = Array.isArray(phase.signals) ? phase.signals : [];
  const field = (path: string, spec: Field) => (
    <FieldView key={path} doc={doc} path={path} field={spec} problems={problems} onChange={onChange} />
  );
  const name = t('presetEditor.phase', { number: index + 1, label: String(phase.label ?? '') });
  return (
    <fieldset className="preset-phase" aria-label={name} data-field={base}>
      <legend>{name}</legend>
      <button
        type="button"
        className="button button-secondary preset-remove"
        aria-label={t('presetEditor.removePhase', { number: index + 1 })}
        onClick={() => onChange(base, undefined)}
      >
        <Trash2 size={14} />
      </button>
      <Problems messages={problems.get(base)} />
      <div className="preset-grid">{PHASE_FIELDS.map((spec) => field(`${base}.${spec.key}`, spec))}</div>
      <div className="preset-grid" data-field={`${base}.windows`}>
        <div className="preset-field">
          <label>
            <span>{t('presetEditor.windows')}</span>
            <select
              value={windowType}
              onChange={(event) => onChange(`${base}.windows`, windowsOfType(event.target.value))}
            >
              <option value="">{t('presetEditor.none')}</option>
              {WINDOW_TYPES.map((type) => {
                const key = choiceLabel('windows', type);
                return (
                  <option key={type} value={type}>
                    {key ? t(key) : type}
                  </option>
                );
              })}
            </select>
          </label>
        </div>
        {windowFields(windows).map((spec) => field(`${base}.windows.${spec.key}`, spec))}
        <Problems messages={problems.get(`${base}.windows`)} />
      </div>
      {windowType === 'final_series' && (
        <div className="preset-list" data-field={`${base}.windows.stages`}>
          <span className="preset-list-title">{t('presetEditor.stages')}</span>
          {(Array.isArray(stages) ? stages : []).map((_, stage) => (
            <div key={stage} className="preset-row">
              {STAGE_FIELDS.map((spec) => field(`${base}.windows.stages[${stage}].${spec.key}`, spec))}
              <button
                type="button"
                className="button button-secondary preset-remove"
                aria-label={t('presetEditor.removeStage', { number: stage + 1 })}
                onClick={() => onChange(`${base}.windows.stages[${stage}]`, undefined)}
              >
                <Trash2 size={14} />
              </button>
            </div>
          ))}
          <Problems messages={problems.get(`${base}.windows.stages`)} />
          <button
            type="button"
            className="button button-secondary"
            onClick={() =>
              onChange(`${base}.windows.stages[${Array.isArray(stages) ? stages.length : 0}]`, newStage())
            }
          >
            <Plus size={14} /> {t('presetEditor.addStage')}
          </button>
        </div>
      )}
      <div className="preset-list" data-field={`${base}.signals`}>
        <span className="preset-list-title">{t('presetEditor.signals')}</span>
        <span className="preset-hint">{t('presetEditor.signalsHint')}</span>
        {signals.map((_, signal) => (
          <div key={signal} className="preset-row">
            {SIGNAL_FIELDS.map((spec) => field(`${base}.signals[${signal}].${spec.key}`, spec))}
            <button
              type="button"
              className="button button-secondary preset-remove"
              aria-label={t('presetEditor.removeSignal', { number: signal + 1 })}
              onClick={() => onChange(`${base}.signals[${signal}]`, undefined)}
            >
              <Trash2 size={14} />
            </button>
          </div>
        ))}
        <Problems messages={problems.get(`${base}.signals`)} />
        <button
          type="button"
          className="button button-secondary"
          onClick={() => onChange(`${base}.signals[${signals.length}]`, newSignal())}
        >
          <Plus size={14} /> {t('presetEditor.addSignal')}
        </button>
      </div>
    </fieldset>
  );
}

/** The timeline preview that the core calculates (docs/12 §6). */
function TimelineView({ text }: { text: string }) {
  const timeline = useMemo(
    () => (JSON.parse(preset_timeline_json(text, '')) as { timeline: PresetTimeline | null }).timeline,
    [text],
  );
  if (!timeline) return <p className="preset-hint">{t('presetEditor.timelineInvalid')}</p>;
  const stepName = (step: number) => {
    const item = timeline.steps[step];
    return item ? item.label || item.kind : String(step);
  };
  return (
    <div className="preset-timeline">
      <p className="preset-total">{t('presetEditor.total', { time: formatRange(timeline.total) })}</p>
      {timeline.open_ended && <p className="preset-hint">{t('presetEditor.openEnded')}</p>}
      <table aria-label={t('presetEditor.steps')}>
        <thead>
          <tr>
            <th>{t('presetEditor.col.step')}</th>
            <th>{t('presetEditor.col.start')}</th>
            <th>{t('presetEditor.col.duration')}</th>
          </tr>
        </thead>
        <tbody>
          {timeline.steps.map((step) => (
            <tr key={step.step}>
              <td>{stepName(step.step)}</td>
              <td>{formatRange(step.start)}</td>
              <td>{formatRange(step.duration)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <table aria-label={t('presetEditor.signalTimes')}>
        <thead>
          <tr>
            <th>{t('presetEditor.col.time')}</th>
            <th>{t('presetEditor.col.step')}</th>
            <th>{t('presetEditor.col.signal')}</th>
          </tr>
        </thead>
        <tbody>
          {timeline.signals.map((signal, index) => (
            <tr key={index} data-signal="">
              <td>{formatRange(signal.at)}</td>
              <td>{stepName(signal.step)}</td>
              <td>
                {signal.type} {signal.value}
                {signal.implicit && <span className="preset-hint"> ({t('presetEditor.implicit')})</span>}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

type Tab = 'form' | 'json' | 'timeline';
const TABS: {
  id: Tab;
  label: 'presetEditor.tab.form' | 'presetEditor.tab.json' | 'presetEditor.tab.timeline';
}[] = [
  { id: 'form', label: 'presetEditor.tab.form' },
  { id: 'json', label: 'presetEditor.tab.json' },
  { id: 'timeline', label: 'presetEditor.tab.timeline' },
];

function parseObject(text: string): JsonObject | null {
  try {
    const value: unknown = JSON.parse(text);
    return typeof value === 'object' && value !== null && !Array.isArray(value)
      ? (value as JsonObject)
      : null;
  } catch {
    return null;
  }
}

/**
 * The preset editor (docs/13 §7.4, docs/12 §6; FR-MOD-005): a form for
 * the preset, its phases, windows and signals, a JSON tab and the timeline
 * preview. The core validator in WASM gives the problems, and each problem
 * shows at the field of its path (A2). `onSave` sends the document to the
 * station, which validates it again; a refusal shows here.
 */
export default function PresetEditor(props: {
  preset: JsonObject;
  onSave: (doc: JsonObject) => Promise<void>;
  onCancel: () => void;
}) {
  const [doc, setDoc] = useDraft('presetEditor.doc', props.preset);
  const [jsonDraft, setJsonDraft] = useDraft<string | null>('presetEditor.json', null);
  const [tab, setTab] = useState<Tab>('form');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const text = jsonDraft ?? JSON.stringify(doc, null, 2);
  const problems = useMemo(
    () => (JSON.parse(validate_preset_json(text)) as { problems: PresetProblem[] }).problems,
    [text],
  );
  const grouped = useMemo(() => groupProblems(problems, doc), [problems, doc]);
  const parsed = jsonDraft === null || parseObject(jsonDraft) !== null;

  const change: Change = (path, value) => {
    setDoc((current) => setAt(current, path, value));
    setJsonDraft(null);
  };

  async function save(event: React.FormEvent) {
    event.preventDefault();
    setBusy(true);
    setError('');
    try {
      await props.onSave(doc);
    } catch (reason) {
      setError(t('presetEditor.saveError', { message: errorProblems(reason) }));
    } finally {
      setBusy(false);
    }
  }

  const phases = Array.isArray(doc.phases) ? doc.phases : [];
  return (
    <form
      className="preset-editor"
      aria-label={t('presetEditor.form')}
      onSubmit={(event) => void save(event)}
    >
      <div
        className="preset-tabs"
        role="tablist"
        aria-label={t('presetEditor.tabs')}
        onKeyDown={tabListKeyDown}
      >
        {TABS.map((item) => (
          <button
            key={item.id}
            type="button"
            role="tab"
            aria-selected={tab === item.id}
            className={tab === item.id ? 'active' : ''}
            onClick={() => setTab(item.id)}
          >
            {t(item.label)}
          </button>
        ))}
      </div>
      <Problems messages={grouped.get('')} />
      {/* A change during the save would be lost: the editor closes after the answer. */}
      <div
        role="tabpanel"
        inert={busy}
        aria-label={t(TABS.find((item) => item.id === tab)?.label ?? 'presetEditor.tab.form')}
      >
        {tab === 'form' && (
          <>
            <fieldset className="preset-phase" aria-label={t('presetEditor.general')}>
              <legend>{t('presetEditor.general')}</legend>
              <div className="preset-grid">
                {PRESET_FIELDS.map((spec) => (
                  <FieldView
                    key={spec.key}
                    doc={doc}
                    path={spec.key}
                    field={spec}
                    problems={grouped}
                    onChange={change}
                  />
                ))}
              </div>
            </fieldset>
            {phases.map((_, index) => (
              <PhaseView key={index} doc={doc} index={index} problems={grouped} onChange={change} />
            ))}
            <div data-field="phases">
              <Problems messages={grouped.get('phases')} />
              <button
                type="button"
                className="button button-secondary"
                onClick={() => change(`phases[${phases.length}]`, newPhase(phases.length))}
              >
                <Plus size={14} /> {t('presetEditor.addPhase')}
              </button>
            </div>
            <datalist id="preset-signal-values">
              {Object.entries(SIGNAL_VALUES).flatMap(([type, values]) =>
                values.map((value) => {
                  const key = signalValueLabel(type, value);
                  return <option key={value} value={value} label={key ? t(key) : value} />;
                }),
              )}
            </datalist>
          </>
        )}
        {tab === 'json' && (
          <textarea
            className="preset-json"
            aria-label={t('presetEditor.jsonLabel')}
            spellCheck={false}
            value={text}
            onChange={(event) => {
              setJsonDraft(event.target.value);
              const next = parseObject(event.target.value);
              if (next) setDoc(next);
            }}
          />
        )}
        {tab === 'timeline' && <TimelineView text={text} />}
      </div>
      {error && (
        <div className="settings-warning" role="alert">
          {error}
        </div>
      )}
      <div className="library-form-actions">
        <button type="button" className="button button-secondary" onClick={props.onCancel}>
          {t('presets.cancel')}
        </button>
        <button type="submit" className="button button-primary" disabled={busy || !parsed}>
          <Save size={15} /> {t('presetEditor.save')}
        </button>
      </div>
    </form>
  );
}
