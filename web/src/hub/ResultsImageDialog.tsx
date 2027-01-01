import { useEffect, useRef, useState } from 'react';
import { t } from '../i18n';
import { useDialogFocus } from '../keyboard';
import { SHARE_HEIGHT, SHARE_WIDTH, type ShareFormat } from '../share/imageParts';
import ShareActions from '../share/ShareActions';
import '../share/ShareDialog.css';
import { useScoreMode } from '../scoreMode';
import { useLoad } from '../useLoad';
import { rankedTotal, type RankedGroup } from './ranking';
import { drawResultsImage } from './resultsImage';

/**
 * The share image of the results (FR-HUB-018): the preview, the event, the
 * name of the competition and the format. The hub sends the image nowhere.
 */
export default function ResultsImageDialog({
  groups,
  day,
  fileName,
  onClose,
}: {
  /** The ranked events of the view with a result. */
  groups: RankedGroup[];
  /** The day of the results, for the reader. */
  day: string;
  fileName: string;
  onClose: () => void;
}) {
  const [mode] = useScoreMode();
  const [format, setFormat] = useState<ShareFormat>('portrait');
  const [title, setTitle] = useState('');
  const [error, setError] = useState('');
  const about = useLoad<{ repository: string | null }>('/api/v1/about');
  const address = about.data?.repository?.replace(/^https?:\/\//, '') ?? null;
  const ready = about.data !== null || about.error !== null;
  const canvas = useRef<HTMLCanvasElement | null>(null);
  const dialog = useRef<HTMLDivElement | null>(null);
  useDialogFocus(dialog, { onEscape: onClose });

  const nameOf = (group: RankedGroup) => group.discipline ?? t('hub.ranking.noDiscipline');
  // The name and not the index: a lane can add an event while the dialog is open.
  const [event, setEvent] = useState(() => (groups.length > 0 ? nameOf(groups[0]) : ''));
  const group = groups.find((item) => nameOf(item) === event) ?? groups[0];
  const rows = (group?.rows ?? []).flatMap(({ row, place }) =>
    place && row.totals
      ? [{ place: place.rank, name: row.shooter ?? '–', total: rankedTotal(row.totals, mode) }]
      : [],
  );
  const heading = title.trim();
  // The rows are new objects at each render: draw only after a change.
  const content = JSON.stringify({
    heading: heading || (group ? nameOf(group) : ''),
    event: heading && group ? nameOf(group) : null,
    details: [day],
    rows,
    tagline: t('share.tagline'),
    address,
  });
  useEffect(() => {
    if (!ready || !canvas.current) return;
    const more = (count: number) => t('hub.image.more', { count });
    if (!drawResultsImage(canvas.current, format, { ...JSON.parse(content), more }))
      setError(t('share.failed'));
  }, [ready, content, format]);

  return (
    <div
      className="dialog-backdrop"
      role="presentation"
      onMouseDown={(down) => {
        if (down.target === down.currentTarget) onClose();
      }}
    >
      <div
        ref={dialog}
        className="session-dialog share-dialog"
        role="dialog"
        aria-modal="true"
        aria-label={t('share.dialog')}
      >
        <div className="dialog-heading">
          <h2>{t('share.dialog')}</h2>
        </div>
        <p className="dialog-hint">{t('hub.image.hint')}</p>
        <div className="share-layout">
          <div className="share-preview">
            <canvas
              ref={canvas}
              hidden={!ready}
              width={SHARE_WIDTH}
              height={SHARE_HEIGHT[format]}
              role="img"
              aria-label={t('share.preview')}
              aria-describedby="share-texts"
            />
            {/* The words of the image, for a screen reader. */}
            <ol id="share-texts" className="share-texts">
              {rows.map((row, index) => (
                <li key={index}>{`${row.place}. ${row.name} ${row.total}`}</li>
              ))}
            </ol>
          </div>
          <div className="share-choices">
            <label>
              {t('hub.image.title')}
              <input
                type="text"
                maxLength={80}
                value={title}
                placeholder={t('hub.image.titleHint')}
                onChange={(change) => setTitle(change.target.value)}
              />
            </label>
            {groups.length > 1 && (
              <label>
                {t('hub.results.event')}
                <select value={nameOf(group)} onChange={(change) => setEvent(change.target.value)}>
                  {groups.map((item) => (
                    <option key={nameOf(item)} value={nameOf(item)}>
                      {nameOf(item)}
                    </option>
                  ))}
                </select>
              </label>
            )}
            <label>
              {t('share.format')}
              <select
                value={format}
                onChange={(change) => setFormat(change.target.value === 'story' ? 'story' : 'portrait')}
              >
                <option value="portrait">{t('share.format.portrait')}</option>
                <option value="story">{t('share.format.story')}</option>
              </select>
            </label>
          </div>
        </div>
        {error && (
          <div className="dialog-error" role="alert">
            {error}
          </div>
        )}
        <ShareActions
          canvas={canvas}
          name={fileName}
          ready={ready && rows.length > 0}
          onError={setError}
          onClose={onClose}
        />
      </div>
    </div>
  );
}
