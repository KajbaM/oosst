import React from 'react';
import ReactDOM from 'react-dom/client';
import initWasm, { core_version } from '../pkg/oosst_wasm';
import App from './App';
import { NotificationProvider } from './Notifications';
import './styles.css';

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
      root.textContent = `Shared core initialization failed: ${error instanceof Error ? error.message : String(error)}`;
    }
  });
