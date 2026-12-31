import React from 'react';
import ReactDOM from 'react-dom/client';
import initWasm, { core_version } from '../pkg/oosst_wasm';
import App from './App';
import { NotificationProvider } from './Notifications';
import PairEntry from './ClaimPage';
import { acceptDecimalComma, keepValueOnWheel } from './numberFields';
import PreviewPage from './PreviewPage';
import { PREVIEW_PATH } from './previewWindow';
import HubView from './hub/HubView';
import { stationMode } from './hub/stationMode';
import './theme.css';
import './controls.css';
import './styles.css';
import './forcedColors.css';
import { t } from './i18n';
import ViewBoundary from './ViewBoundary';

acceptDecimalComma(document);
keepValueOnWheel(document);

// The pairing page of a remote browser needs no core (FR-NET-003). On a
// headless station with an open owner claim it is "Set up this station".
if (window.location.pathname === '/pair') {
  ReactDOM.createRoot(document.getElementById('root')!).render(
    <React.StrictMode>
      <PairEntry />
    </React.StrictMode>,
  );
} else
  void initWasm()
    .then(() => {
      document.documentElement.dataset.coreVersion = core_version();
      return stationMode(() => {
        const root = document.getElementById('root');
        if (root) root.textContent = t('station.waiting');
      });
    })
    .then((mode) => {
      // The camera preview in its own window (FR-SET-013).
      const page = window.location.pathname === PREVIEW_PATH ? <PreviewPage /> : <App />;
      // A hub (`--hub`, FR-HUB-001) shows the grid of the lanes (FR-HUB-004).
      ReactDOM.createRoot(document.getElementById('root')!).render(
        <React.StrictMode>
          <ViewBoundary page>
            <NotificationProvider>{mode === 'hub' ? <HubView /> : page}</NotificationProvider>
          </ViewBoundary>
        </React.StrictMode>,
      );
    })
    .catch((error: unknown) => {
      const root = document.getElementById('root');
      if (root) {
        root.setAttribute('role', 'alert');
        root.textContent = t('app.sharedCoreInitializationFailed', {
          value: error instanceof Error ? error.message : String(error),
        });
      }
    });
