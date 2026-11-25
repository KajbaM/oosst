import { CATALOGUES, currentLanguage, LANGUAGE_KEY, t } from './i18n';

/**
 * Language select of the top bar (NFR-I18N-003); per client, stored in the
 * view setting `oosst.v1.view.ui.language`. It shows only when a catalogue
 * file of another language exists, so it is never a control without an
 * effect (A11). The page loads again, so every text uses the new language.
 */
export default function LanguageSelect() {
  if (CATALOGUES.length === 0) return null;
  return (
    <label className="theme-select" title={t('language.label')}>
      <select
        aria-label={t('language.label')}
        value={currentLanguage()}
        onChange={(event) => {
          try {
            localStorage.setItem(LANGUAGE_KEY, event.target.value);
          } catch {
            // No storage: the choice lasts for this page only.
          }
          window.location.reload();
        }}
      >
        <option value="en">{t('language.en')}</option>
        {CATALOGUES.map((catalogue) => (
          <option key={catalogue.code} value={catalogue.code}>
            {catalogue.name}
          </option>
        ))}
      </select>
    </label>
  );
}
