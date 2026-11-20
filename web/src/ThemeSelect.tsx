import { t } from './i18n';
import { THEMES, useThemeRoot, useTheme } from './theme';

/** Theme select of the top bar (FR-UI-006, FR-SET-006); per client. */
export default function ThemeSelect() {
  useThemeRoot();
  const [theme, setTheme] = useTheme();
  return (
    <label className="theme-select" title={t('theme.title')}>
      <select
        aria-label={t('theme.label')}
        data-setting-key="display.theme"
        value={theme}
        onChange={(event) => {
          const next = THEMES.find((item) => item === event.target.value);
          if (next) setTheme(next);
        }}
      >
        {THEMES.map((item) => (
          <option key={item} value={item}>
            {t(`theme.${item}`)}
          </option>
        ))}
      </select>
    </label>
  );
}
