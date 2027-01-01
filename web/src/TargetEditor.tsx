import { useCanvasRevision } from './canvasRestore';
import { useEffect, useMemo, useRef, useState } from 'react';
import { Plus, Save, Trash2, X } from 'lucide-react';
import { validate_target_json } from '../pkg/oosst_wasm';
import { errorProblems } from './api';
import { t } from './i18n';
import { tabListKeyDown } from './keyboard';
import { useDraft } from './useDraft';
import {
  addRing,
  applyForm,
  fieldNumber,
  formFields,
  type TargetDocument,
  type TargetFormFields,
} from './targetForm';
import { LOGICAL_SIZE, drawTargetFace, prepareCanvas } from './targetRenderer';
import type { Target } from './types';

const PREVIEW_PX = 220;
const GAUGING = ['outward', 'inward'];

/** The core verdict of a document (A2): the error message, or '' when valid. */
function verdict(document: TargetDocument): string {
  try {
    const answer = JSON.parse(validate_target_json(JSON.stringify(document))) as {
      ok: boolean;
      message?: string;
    };
    return answer.ok ? '' : (answer.message ?? t('targetEditor.invalid'));
  } catch (reason) {
    return reason instanceof Error ? reason.message : String(reason);
  }
}

function Preview({ target }: { target: TargetDocument }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const revision = useCanvasRevision();
  useEffect(() => {
    const element = canvas.current;
    if (!element) return;
    const context = prepareCanvas(element, Math.round(PREVIEW_PX * (window.devicePixelRatio || 1)));
    if (!context) return;
    const face = target as unknown as Target;
    const card = Math.min(face.card.width_mm, face.card.height_mm);
    const center = LOGICAL_SIZE / 2;
    drawTargetFace(
      context,
      face,
      { centerX: center, centerY: center, scale: (LOGICAL_SIZE - 60) / card },
      { paper: '#edece5', showRings: true, showInnerTen: true, showNumbers: true },
    );
  }, [target, revision]);
  return (
    <canvas
      ref={canvas}
      className="target-editor-preview"
      role="img"
      aria-label={t('targetEditor.preview')}
      style={{ width: PREVIEW_PX, height: PREVIEW_PX }}
    />
  );
}

/**
 * Custom target editor (FR-SCO-008, docs/13 §7.4). Form and JSON tabs edit
 * one document; the core validates each change; the preview draws the
 * last valid document. `onSave` sends it; a refusal stays in the editor.
 */
/**
 * A number field that keeps the typed text while the text gives the same
 * number, so "11." stays on the screen while the user types "11.5".
 */
export function NumberText({
  value,
  onChange,
  label,
}: {
  value: string;
  onChange: (text: string) => void;
  label?: string;
}) {
  const [draft, setDraft] = useState(value);
  const shown = String(fieldNumber(draft)) === value ? draft : value;
  return (
    <input
      className="numeric-control"
      inputMode="decimal"
      aria-label={label}
      value={shown}
      onChange={(event) => {
        setDraft(event.target.value);
        onChange(event.target.value);
      }}
    />
  );
}

/** The reason why `text` is not a JSON object, or an empty text. */
function jsonProblem(text: string): string {
  try {
    const value: unknown = JSON.parse(text);
    return typeof value === 'object' && value !== null && !Array.isArray(value)
      ? ''
      : t('targetEditor.notObject');
  } catch (reason) {
    return reason instanceof Error ? reason.message : String(reason);
  }
}

export default function TargetEditor({
  title,
  document: initial,
  onSave,
  onCancel,
}: {
  title: string;
  document: TargetDocument;
  onSave: (document: TargetDocument) => Promise<void>;
  onCancel: () => void;
}) {
  const [document, setDocument] = useDraft<TargetDocument>('targetEditor.document', initial);
  const [tab, setTab] = useState<'form' | 'json'>('form');
  const [json, setJson] = useDraft('targetEditor.json', JSON.stringify(initial, null, 2));
  const jsonError = useMemo(() => jsonProblem(json), [json]);
  const [saveError, setSaveError] = useState('');
  const [busy, setBusy] = useState(false);
  const problem = useMemo(() => verdict(document), [document]);
  const [valid, setValid] = useState<TargetDocument>(initial);
  if (!problem && valid !== document) setValid(document);
  const fields = formFields(document);

  function change(next: TargetDocument) {
    setDocument(next);
    setJson(JSON.stringify(next, null, 2));
  }
  const setField = (patch: Partial<TargetFormFields>) => change(applyForm(document, { ...fields, ...patch }));
  const setRing = (index: number, key: 'score' | 'diameter_mm', value: string) =>
    setField({ rings: fields.rings.map((ring, i) => (i === index ? { ...ring, [key]: value } : ring)) });

  async function save() {
    setBusy(true);
    setSaveError('');
    try {
      await onSave(document);
    } catch (reason) {
      setSaveError(errorProblems(reason));
    } finally {
      setBusy(false);
    }
  }

  const number = (label: string, key: keyof Omit<TargetFormFields, 'rings' | 'gauging' | 'name'>) => (
    <label>
      {label}
      <NumberText value={fields[key]} onChange={(text) => setField({ [key]: text })} />
    </label>
  );

  return (
    <section className="target-editor" aria-label={title}>
      <header className="target-editor-header">
        <h3>{title}</h3>
        <div role="tablist" aria-label={t('targetEditor.tabs')} onKeyDown={tabListKeyDown}>
          {(['form', 'json'] as const).map((item) => (
            <button
              key={item}
              type="button"
              role="tab"
              aria-selected={tab === item}
              className={`button ${tab === item ? 'button-primary' : 'button-secondary'}`}
              onClick={() => setTab(item)}
            >
              {t(item === 'form' ? 'targetEditor.tabForm' : 'targetEditor.tabJson')}
            </button>
          ))}
        </div>
      </header>
      {/* A change during the save would be lost: the editor closes after the answer. */}
      <div className="target-editor-body" inert={busy}>
        {tab === 'form' ? (
          <div className="target-editor-form">
            <label>
              {t('targetEditor.name')}
              <input
                value={fields.name}
                maxLength={80}
                onChange={(event) => setField({ name: event.target.value })}
              />
            </label>
            {number(t('targetEditor.cardWidth'), 'card_width_mm')}
            {number(t('targetEditor.cardHeight'), 'card_height_mm')}
            {number(t('targetEditor.black'), 'black_diameter_mm')}
            {number(t('targetEditor.innerTen'), 'inner_ten_mm')}
            {number(t('targetEditor.projectile'), 'projectile_mm')}
            <label>
              {t('targetEditor.gauging')}
              <select value={fields.gauging} onChange={(event) => setField({ gauging: event.target.value })}>
                {GAUGING.map((value) => (
                  <option key={value} value={value}>
                    {t(value === 'outward' ? 'targetEditor.gaugingOutward' : 'targetEditor.gaugingInward')}
                  </option>
                ))}
              </select>
            </label>
            <table className="target-editor-rings" aria-label={t('targetEditor.rings')}>
              <thead>
                <tr>
                  <th>{t('targetEditor.ringScore')}</th>
                  <th>{t('targetEditor.ringDiameter')}</th>
                  <th />
                </tr>
              </thead>
              <tbody>
                {fields.rings.map((ring, index) => (
                  <tr key={index}>
                    <td>
                      <NumberText
                        label={t('targetEditor.ringScoreOf', { index: index + 1 })}
                        value={ring.score}
                        onChange={(text) => setRing(index, 'score', text)}
                      />
                    </td>
                    <td>
                      <NumberText
                        label={t('targetEditor.ringDiameterOf', { index: index + 1 })}
                        value={ring.diameter_mm}
                        onChange={(text) => setRing(index, 'diameter_mm', text)}
                      />
                    </td>
                    <td>
                      <button
                        type="button"
                        className="button button-secondary"
                        aria-label={t('targetEditor.removeRing', { index: index + 1 })}
                        onClick={() => setField({ rings: fields.rings.filter((_, i) => i !== index) })}
                      >
                        <Trash2 size={14} />
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
            <button
              type="button"
              className="button button-secondary"
              onClick={() => setField({ rings: addRing(fields.rings) })}
            >
              <Plus size={14} /> {t('targetEditor.addRing')}
            </button>
          </div>
        ) : (
          <label className="target-editor-json">
            {t('targetEditor.json')}
            <textarea
              value={json}
              rows={18}
              spellCheck={false}
              onChange={(event) => {
                setJson(event.target.value);
                if (!jsonProblem(event.target.value))
                  setDocument(JSON.parse(event.target.value) as TargetDocument);
              }}
            />
          </label>
        )}
        <Preview target={valid} />
      </div>
      {(jsonError || problem) && (
        <p className="target-editor-problem" role="alert">
          {jsonError || problem}
        </p>
      )}
      {saveError && (
        <p className="target-editor-problem" role="alert">
          {saveError}
        </p>
      )}
      <div className="library-form-actions">
        <button type="button" className="button button-secondary" onClick={onCancel}>
          <X size={14} /> {t('targetEditor.cancel')}
        </button>
        <button
          type="button"
          className="button button-primary"
          disabled={busy || Boolean(problem) || Boolean(jsonError)}
          onClick={() => void save()}
        >
          <Save size={14} /> {t('targetEditor.save')}
        </button>
      </div>
    </section>
  );
}
