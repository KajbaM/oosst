import { t } from './i18n';
import { THEMES, useForcedTheme, useTheme, useThemeRoot } from './theme';

/**
 * Theme select of the top bar (FR-UI-006, FR-SET-006); per client. The
 * high-contrast mode of the operating system sets the colours, so the select
 * is then not available (FR-UI-012). The browser keeps the stored theme.
 */
export default function ThemeSelect() {
  const shown = useThemeRoot();
  const forced = useForcedTheme() !== null;
  const [, setTheme] = useTheme();
  return (
    <label className="theme-select" title={t(forced ? 'theme.forced' : 'theme.title')}>
      <select
        aria-label={t('theme.label')}
        data-setting-key="display.theme"
        value={shown}
        disabled={forced}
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
