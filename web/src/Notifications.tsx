import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState } from 'react';
import type { ReactNode } from 'react';
import { AlertTriangle, CheckCircle2, Info, X, XOctagon } from 'lucide-react';
import './Notifications.css';
import { t } from './i18n';

/**
 * Banners and toasts (FR-UI-004, docs/13 §2). Toasts report command
 * results and transient events and dismiss themselves; banners report
 * conditions that persist (device lost, calibration, storage, version
 * mismatch) for as long as the condition holds, and can be hidden until
 * the condition changes.
 */
export type Tone = 'info' | 'success' | 'warn' | 'error';

export interface ToastInput {
  tone?: Tone;
  /** Accessible name of the toast (for example "Rejected shot trigger"). */
  label?: string;
  text: string;
  /** A toast with the same key replaces the previous one. */
  key?: string;
  /** 0 keeps the toast until dismissed. */
  timeoutMs?: number;
}

interface Toast extends Required<Omit<ToastInput, 'key'>> {
  id: number;
  key: string;
}

export interface Banner {
  /** Stable id; text changes re-show a dismissed banner. */
  id: string;
  tone: 'warn' | 'error';
  text: string;
  action?: { label: string; onClick: () => void };
}

type Notify = (toast: ToastInput) => void;
const NotifyContext = createContext<Notify>(() => {});

const DEFAULT_TIMEOUT_MS: Record<Tone, number> = { info: 4000, success: 4000, warn: 6000, error: 8000 };

function ToneIcon({ tone }: { tone: Tone }) {
  if (tone === 'success') return <CheckCircle2 size={15} />;
  if (tone === 'warn') return <AlertTriangle size={15} />;
  if (tone === 'error') return <XOctagon size={15} />;
  return <Info size={15} />;
}

function ToastItem({ toast, onDismiss }: { toast: Toast; onDismiss: (id: number) => void }) {
  useEffect(() => {
    if (!toast.timeoutMs) return;
    const timer = window.setTimeout(() => onDismiss(toast.id), toast.timeoutMs);
    return () => window.clearTimeout(timer);
  }, [toast.id, toast.timeoutMs, onDismiss]);
  return (
    <div
      className={`toast toast-${toast.tone}`}
      role={toast.tone === 'error' ? 'alert' : 'status'}
      aria-label={toast.label}
      data-toast-key={toast.key}
    >
      <ToneIcon tone={toast.tone} />
      <span className="toast-text">{toast.text}</span>
      <button type="button" onClick={() => onDismiss(toast.id)} aria-label={t('notify.dismissMessage')}>
        <X size={14} />
      </button>
    </div>
  );
}

/** Hosts the toast stack; place once around the app. */
export function NotificationProvider({ children }: { children: ReactNode }) {
  const [toasts, setToasts] = useState<Toast[]>([]);
  const nextId = useRef(1);
  const notify = useCallback<Notify>((input) => {
    const tone = input.tone ?? 'info';
    const id = nextId.current++;
    const toast: Toast = {
      id,
      tone,
      label: input.label ?? (tone === 'error' ? t('notify.error') : t('notify.notice')),
      text: input.text,
      key: input.key ?? `toast-${id}`,
      timeoutMs: input.timeoutMs ?? DEFAULT_TIMEOUT_MS[tone],
    };
    // At most four toasts; a keyed toast replaces its predecessor.
    setToasts((current) => [...current.filter((item) => item.key !== toast.key), toast].slice(-4));
  }, []);
  const dismiss = useCallback((id: number) => {
    setToasts((current) => current.filter((toast) => toast.id !== id));
  }, []);
  return (
    <NotifyContext.Provider value={notify}>
      {children}
      <div className="toast-stack" aria-live="polite">
        {toasts.map((toast) => (
          <ToastItem key={toast.id} toast={toast} onDismiss={dismiss} />
        ))}
      </div>
    </NotifyContext.Provider>
  );
}

export function useNotify(): Notify {
  return useContext(NotifyContext);
}

const NO_BANNERS: readonly string[] = [];
/** A condition that is away for this time and comes back is a new one. */
export const BANNER_RETURN_MS = 10_000;

/**
 * Persistent condition banners. A dismissed banner returns when its text
 * changes, or when its condition ended and comes again. A condition that
 * comes and goes in a short time stays dismissed.
 */
export function BannerStack({
  banners,
  unknown = NO_BANNERS,
}: {
  banners: Banner[];
  /** Banners that this view does not show: their condition can still exist. */
  unknown?: readonly string[];
}) {
  const [dismissed, setDismissed] = useState<Record<string, string>>({});
  const ended = Object.keys(dismissed)
    .filter((id) => !unknown.includes(id) && !banners.some((banner) => banner.id === id))
    .join('|');
  useEffect(() => {
    if (!ended) return;
    const ids = ended.split('|');
    const timer = window.setTimeout(
      () =>
        setDismissed((current) =>
          Object.fromEntries(Object.entries(current).filter(([id]) => !ids.includes(id))),
        ),
      BANNER_RETURN_MS,
    );
    return () => window.clearTimeout(timer);
  }, [ended]);
  const visible = useMemo(
    () => banners.filter((banner) => dismissed[banner.id] !== banner.text),
    [banners, dismissed],
  );
  if (!visible.length) return null;
  return (
    <div className="banner-stack">
      {visible.map((banner) => (
        <div
          key={banner.id}
          className={`banner banner-${banner.tone}`}
          role="alert"
          aria-label={t('notify.stationWarning')}
          data-banner={banner.id}
        >
          <ToneIcon tone={banner.tone} />
          <span className="banner-text">{banner.text}</span>
          {banner.action && (
            <button type="button" className="banner-action" onClick={banner.action.onClick}>
              {banner.action.label}
            </button>
          )}
          <button
            type="button"
            className="banner-close"
            aria-label={t('notify.hideWarning')}
            onClick={() => setDismissed((current) => ({ ...current, [banner.id]: banner.text }))}
          >
            <X size={14} />
          </button>
        </div>
      ))}
    </div>
  );
}
