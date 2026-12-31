import { Download, FileJson, Upload } from 'lucide-react';
import { useRef, useState } from 'react';
import { errorMessage, requestJson } from './api';
import { reloadAppSettings } from './appSettings';
import './Library.css';
import { downloadFromStation } from './download';
import { settingsReplaced } from './equipment';
import { t } from './i18n';
import { documentText } from './importFile';
import { DialogFocus } from './keyboard';
import { importProblems, isImportPlan, planLines, type ImportPlan } from './importPlan';

/**
 * Settings file export and import (FR-SET-011, docs/13 §7, docs/16 §7). The
 * import checks the file with a dry run and applies it after a confirmation.
 */
export default function SettingsTransfer() {
  const [equipment, setEquipment] = useState(false);
  const [pending, setPending] = useState<{ text: string; plan: ImportPlan } | null>(null);
  const planRef = useRef<HTMLDivElement | null>(null);
  const [problems, setProblems] = useState<string[]>([]);
  const [status, setStatus] = useState('');
  const [busy, setBusy] = useState(false);

  async function exportFile() {
    setProblems([]);
    setStatus('');
    try {
      await downloadFromStation(`/api/v1/settings/export${equipment ? '?equipment=true' : ''}`, {
        name: 'oosst-settings.json',
      });
    } catch (reason) {
      setProblems([errorMessage(reason)]);
    }
  }

  async function check(input: HTMLInputElement) {
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    setProblems([]);
    setStatus('');
    setPending(null);
    let text: string;
    try {
      text = await documentText(file);
    } catch (reason) {
      setProblems([errorMessage(reason)]);
      return;
    }
    try {
      JSON.parse(text);
    } catch {
      setProblems([t('settingsFile.notJson')]);
      return;
    }
    setBusy(true);
    try {
      const plan = await requestJson<unknown>('/api/v1/settings/import?dry_run=true', {
        method: 'POST',
        body: text,
      });
      if (!isImportPlan(plan)) throw new Error(t('settingsFile.badAnswer'));
      setPending({ text, plan });
    } catch (reason) {
      setProblems(importProblems(reason));
    } finally {
      setBusy(false);
    }
  }

  async function confirm() {
    if (!pending) return;
    setBusy(true);
    try {
      await requestJson<unknown>('/api/v1/settings/import', { method: 'POST', body: pending.text });
      setPending(null);
      setStatus(t('settingsFile.imported'));
      // The open forms and the views show the values of the file.
      settingsReplaced();
      void reloadAppSettings();
    } catch (reason) {
      setProblems(importProblems(reason));
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="settings-band settings-file" aria-label={t('settingsFile.title')}>
      <div className="settings-section-heading">
        <span className="settings-section-icon">
          <FileJson size={17} />
        </span>
        <div>
          <h2>{t('settingsFile.title')}</h2>
        </div>
      </div>
      <div className="settings-file-actions">
        <label>
          <input
            type="checkbox"
            checked={equipment}
            onChange={(event) => setEquipment(event.target.checked)}
          />
          {t('settingsFile.includeEquipment')}
        </label>
        <button className="button button-secondary" onClick={() => void exportFile()}>
          <Download size={15} /> {t('settingsFile.export')}
        </button>
        <label className={`button button-secondary library-import${busy ? ' disabled' : ''}`}>
          <Upload size={15} /> {t('settingsFile.import')}
          <input
            type="file"
            accept="application/json,.json"
            aria-label={t('settingsFile.import')}
            disabled={busy}
            onChange={(event) => void check(event.currentTarget)}
          />
        </label>
      </div>
      {pending && <DialogFocus target={planRef} trap={false} onEscape={() => setPending(null)} />}
      {pending && (
        <div
          ref={planRef}
          className="settings-file-plan"
          role="dialog"
          aria-label={t('settingsFile.confirmTitle')}
        >
          <p>{t('settingsFile.confirmText')}</p>
          <ul>
            {planLines(pending.plan).map((line) => (
              <li key={line}>{line}</li>
            ))}
          </ul>
          <div className="library-form-actions">
            <button className="button button-secondary" onClick={() => setPending(null)}>
              {t('settingsFile.cancel')}
            </button>
            <button className="button button-primary" disabled={busy} onClick={() => void confirm()}>
              {t('settingsFile.confirm')}
            </button>
          </div>
        </div>
      )}
      {problems.length > 0 && (
        <ul className="settings-file-problems" role="alert">
          {problems.map((problem) => (
            <li key={problem}>{problem}</li>
          ))}
        </ul>
      )}
      {status && (
        <p className="settings-file-status" role="status">
          {status}
        </p>
      )}
    </section>
  );
}
