import { CircleHelp } from 'lucide-react';
import { t } from './i18n';

/** The page of the offline user guide for each view (NFR-USA-008). */
export const HELP_PAGES = {
  live: 'use/live-view',
  coach: 'use/coach-view',
  settings: 'use/settings',
  history: 'use/history-and-replay',
  tools: 'use/tools',
  diagnostics: 'use/diagnostics',
  calibration: 'setup/calibration',
  windows: 'install/windows',
} as const;

/**
 * A Help link that opens a page of the user guide in a new tab. The station
 * serves the guide from the binary at `/help/`, so it works offline (A14).
 */
export default function HelpLink({ page, label }: { page: keyof typeof HELP_PAGES; label?: string }) {
  return (
    <a className="help-link" href={`/help/${HELP_PAGES[page]}.html`} target="_blank" rel="noopener">
      <CircleHelp size={15} aria-hidden="true" /> {label ?? t('help.link')}
    </a>
  );
}
