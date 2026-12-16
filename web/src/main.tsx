import React from 'react';
import ReactDOM from 'react-dom/client';
import initWasm, { core_version } from '../pkg/oosst_wasm';
import App from './App';
import { NotificationProvider } from './Notifications';
import PairPage from './PairPage';
import './theme.css';
import './controls.css';
import './styles.css';
import { t } from './i18n';

// The pairing page of a remote browser needs no core (FR-NET-003).
if (window.location.pathname === '/pair') {
  ReactDOM.createRoot(document.getElementById('root')!).render(
    <React.StrictMode>
      <PairPage />
    </React.StrictMode>,
  );
} else
  void initWasm()
    .then(() => {
      document.documentElement.dataset.coreVersion = core_version();
      ReactDOM.createRoot(document.getElementById('root')!).render(
        <React.StrictMode>
          <NotificationProvider>
            <App />
          </NotificationProvider>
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
