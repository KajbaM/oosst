import { AlertTriangle, RefreshCw } from 'lucide-react';
import { Component, type ReactNode } from 'react';
import { t } from './i18n';

/**
 * Implements NFR-REL-007: an error of one part of the page stops only this
 * part. Without it, React removes the whole page. The part shows the error
 * and a button that draws the part again. Give a `key` for a part that shows
 * another content, so the new content does not keep the old error.
 */
export default class ViewBoundary extends Component<
  { children: ReactNode; /** The whole page: the button loads the page again. */ page?: boolean },
  { error: string | null }
> {
  state: { error: string | null } = { error: null };

  static getDerivedStateFromError(error: unknown) {
    return { error: error instanceof Error ? error.message : String(error) };
  }

  render() {
    if (this.state.error === null) return this.props.children;
    return (
      <div className="view-error" role="alert">
        <AlertTriangle size={18} />
        <div>
          <strong>{t(this.props.page ? 'viewError.page' : 'viewError.part')}</strong>
          <p>{t('viewError.station')}</p>
          <code>{this.state.error}</code>
        </div>
        <button
          type="button"
          className="button button-secondary"
          onClick={() => (this.props.page ? window.location.reload() : this.setState({ error: null }))}
        >
          <RefreshCw size={15} /> {t(this.props.page ? 'viewError.reload' : 'viewError.retry')}
        </button>
      </div>
    );
  }
}
