import { AlertTriangle, Download } from 'lucide-react';
import { useMemo, useState } from 'react';
import { core_version } from '../../../pkg/oosst_wasm';
import { localDay } from '../../historyScope';
import { t } from '../../i18n';
import type { ToolSetup } from '../SetupFields';
import { showsSetting, useUiMode } from '../../uiMode';
import { NumberField, useToolChoice, useToolFlag, useToolNumber, useToolShown } from '../toolFields';
import { reducedDistance } from '../toolsModel';
import {
  layoutFor,
  printPages,
  type PrintOptions,
  type PrintPaperChoice,
  type PrintStyle,
  type PrintTarget,
} from './drawing';
import { pdfDocument } from './pdfWriter';
import { svgDocument } from './svgWriter';

type Paper = 'a4' | 'a3' | 'letter' | 'custom';
type Source = 'distance' | 'manual';

function download(name: string, blob: Blob) {
  const url = URL.createObjectURL(blob);
  const link = document.createElement('a');
  link.href = url;
  link.download = name;
  link.click();
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
}

/**
 * The Target print tool (FR-TOOL-001, FR-PAR-010, docs/13 §9). The scale
 * comes from the Reduced distance inputs of this client, or from an
 * entered k. The core computes the page layout; the drawing list goes to
 * the PDF and the SVG writer.
 */
export default function TargetPrintTool(setup: ToolSetup) {
  const { discipline } = setup;
  const target = setup.target as PrintTarget | null;
  const distance = useToolNumber('tools.practice_distance_m');
  const offset = useToolNumber('tools.eye_offset_m');
  const eye = useToolNumber('tools.eye_height_m');
  const manualK = useToolNumber('tools.print.manual_k');
  const measured = useToolNumber('tools.print.ruler_measured_mm');
  const customWidth = useToolNumber('tools.print.custom_width_mm');
  const customHeight = useToolNumber('tools.print.custom_height_mm');
  const [source, setSource] = useToolChoice<Source>('tools.print.scale_source');
  const [style, setStyle] = useToolChoice<PrintStyle>('tools.print.style');
  const [outerRings, setOuterRings] = useToolFlag('tools.print.outer_rings');
  const [paper, setPaper] = useToolChoice<Paper>('tools.print.paper');
  const [copies, setCopies] = useToolChoice<'one' | 'fill'>('tools.print.copies');
  const [sheetIndex, setSheetIndex] = useState(0);
  // FR-UI-008: the simple mode shows the basic settings only. A hidden
  // setting still applies, so the print uses its stored value.
  const [mode] = useUiMode();
  const sourceShown = useToolShown('tools.print.scale_source', source);
  const styleShown = useToolShown('tools.print.style', style);
  const outerRingsShown = useToolShown('tools.print.outer_rings', outerRings);
  // The custom page needs its size, an advanced setting: the simple mode
  // offers the custom page only while it is the stored choice.
  const customPaperShown = showsSetting(mode, customWidth.key) || paper === 'custom';

  const reduced =
    discipline && target
      ? reducedDistance(discipline, target, {
          practice_distance_m: distance.saved,
          eye_offset_m: offset.saved,
          eye_height_m: eye.saved,
        })
      : null;
  const k = source === 'manual' ? manualK.value : reduced?.ok ? reduced.result.k : null;
  const paperChoice: PrintPaperChoice =
    paper === 'custom' ? { custom: { width_mm: customWidth.saved, height_mm: customHeight.saved } } : paper;
  const correction = (100 / measured.saved - 1) * 100;

  const print = useMemo(() => {
    if (!discipline || !target || k === null) return null;
    const options: PrintOptions = {
      k,
      style,
      outerRings,
      paper: paperChoice,
      copies,
      rulerMeasuredMm: measured.saved,
      footer: {
        discipline: discipline.name,
        distanceM: source === 'distance' ? distance.saved : null,
        eyeOffsetM: source === 'distance' ? offset.saved : null,
        date: localDay(new Date().toISOString()),
        version: core_version(),
      },
    };
    const layout = layoutFor(target, options);
    if (!layout.ok) return { error: layout.field === 'paper' ? t('print.paperError') : layout.message };
    return { options, layout: layout.result, pages: printPages(target, options, layout.result) };
    // `paperChoice` is derived from the values below.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [
    discipline,
    target,
    k,
    style,
    outerRings,
    paper,
    customWidth.saved,
    customHeight.saved,
    copies,
    measured.saved,
    source,
    distance.saved,
    offset.saved,
  ]);

  const pages = print && 'pages' in print ? print.pages : null;
  const shown = pages ? Math.min(sheetIndex, pages.length - 1) : 0;
  const baseName = target && k !== null ? `oosst-target-${target.id}-k${k.toFixed(4)}` : 'oosst-target';
  const preview = pages
    ? `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svgDocument(pages[shown]))}`
    : null;

  return (
    <section className="tool-panel" aria-label={t('print.title')} data-tool="print">
      <h2>{t('print.title')}</h2>
      <p className="tool-help">{t('print.help')}</p>
      <p className="settings-warning" role="note" data-warning="actual-size">
        <AlertTriangle size={14} aria-hidden="true" /> {t('print.warnActualSize')}
      </p>
      <p className="settings-warning" role="note" data-warning="ink">
        <AlertTriangle size={14} aria-hidden="true" /> {t('print.warnInk')}
      </p>
      <div className="tool-inputs">
        <div className="tool-field">
          <label htmlFor="tool-discipline-print">{t('tools.discipline')}</label>
          <select
            id="tool-discipline-print"
            value={discipline?.id ?? ''}
            data-setting-key="tools.discipline"
            onChange={(event) => setup.setDisciplineId(event.target.value)}
          >
            {setup.disciplines.map((item) => (
              <option key={item.id} value={item.id}>
                {item.name}
              </option>
            ))}
          </select>
        </div>
        {sourceShown && (
          <fieldset className="tool-given" data-setting-key="tools.print.scale_source">
            <legend>{t('print.scaleSource')}</legend>
            <label>
              <input
                type="radio"
                name="scale-source"
                value="distance"
                checked={source === 'distance'}
                onChange={() => setSource('distance')}
              />{' '}
              {t('print.fromDistance', {
                distance: distance.saved.toFixed(2),
                offset: offset.saved.toFixed(2),
              })}{' '}
              <a href="#tools/reduced">{t('print.changeDistance')}</a>
            </label>
            <label>
              <input
                type="radio"
                name="scale-source"
                value="manual"
                checked={source === 'manual'}
                onChange={() => setSource('manual')}
              />{' '}
              {t('print.manual')}
            </label>
          </fieldset>
        )}
        {source === 'manual' && <NumberField field={manualK} label={t('print.manualK')} step="0.0001" />}
        {styleShown && (
          <div className="tool-field">
            <label htmlFor="tool-print-style">{t('print.style')}</label>
            <select
              id="tool-print-style"
              value={style}
              data-setting-key="tools.print.style"
              onChange={(event) => setStyle(event.target.value as PrintStyle)}
            >
              <option value="plain_black">{t('print.style.plain_black')}</option>
              <option value="full">{t('print.style.full')}</option>
            </select>
          </div>
        )}
        {outerRingsShown && (
          <label className="tool-check">
            <input
              type="checkbox"
              checked={outerRings}
              disabled={style !== 'plain_black'}
              data-setting-key="tools.print.outer_rings"
              onChange={(event) => setOuterRings(event.target.checked)}
            />{' '}
            {t('print.outerRings')}
          </label>
        )}
        <div className="tool-field">
          <label htmlFor="tool-print-paper">{t('print.paper')}</label>
          <select
            id="tool-print-paper"
            value={paper}
            data-setting-key="tools.print.paper"
            onChange={(event) => setPaper(event.target.value as Paper)}
          >
            <option value="a4">{t('print.paper.a4')}</option>
            <option value="a3">{t('print.paper.a3')}</option>
            <option value="letter">{t('print.paper.letter')}</option>
            {customPaperShown && <option value="custom">{t('print.paper.custom')}</option>}
          </select>
        </div>
        {paper === 'custom' && (
          <>
            <NumberField field={customWidth} label={t('print.customWidth')} step="1" />
            <NumberField field={customHeight} label={t('print.customHeight')} step="1" />
          </>
        )}
        <div className="tool-field">
          <label htmlFor="tool-print-copies">{t('print.copies')}</label>
          <select
            id="tool-print-copies"
            value={copies}
            data-setting-key="tools.print.copies"
            onChange={(event) => setCopies(event.target.value as 'one' | 'fill')}
          >
            <option value="one">{t('print.copies.one')}</option>
            <option value="fill">{t('print.copies.fill')}</option>
          </select>
        </div>
        <NumberField field={measured} label={t('print.rulerMeasured')} step="0.1" />
      </div>
      {source === 'distance' && reduced && !reduced.ok && (
        <p className="settings-warning" role="alert">
          {t('print.distanceError')}
        </p>
      )}
      {print && 'error' in print && (
        <p className="settings-warning" role="alert">
          {print.error}
        </p>
      )}
      {k !== null && (
        <dl className="tool-results">
          <dt>{t('tools.k')}</dt>
          <dd data-output="k">{k.toFixed(4)}</dd>
          <dt>{t('print.correction')}</dt>
          <dd data-output="correction">{`${correction >= 0 ? '+' : '−'}${Math.abs(correction).toFixed(2)} %`}</dd>
          {pages && (
            <>
              <dt>{t('print.sheets')}</dt>
              <dd data-output="sheets">{pages.length}</dd>
            </>
          )}
        </dl>
      )}
      {pages && preview && (
        <div className="print-preview">
          {pages.length > 1 && (
            <div className="tool-field">
              <label htmlFor="tool-print-sheet">{t('print.sheet')}</label>
              <select
                id="tool-print-sheet"
                value={shown}
                onChange={(event) => setSheetIndex(Number(event.target.value))}
              >
                {pages.map((_, index) => (
                  <option key={index} value={index}>
                    {index + 1}
                  </option>
                ))}
              </select>
            </div>
          )}
          <img src={preview} alt={t('print.preview', { sheet: shown + 1, sheets: pages.length })} />
          <div className="print-actions">
            <button
              type="button"
              className="button button-primary"
              onClick={() =>
                download(`${baseName}.pdf`, new Blob([pdfDocument(pages)], { type: 'application/pdf' }))
              }
            >
              <Download size={15} /> {t('print.downloadPdf')}
            </button>
            <button
              type="button"
              className="button button-secondary"
              onClick={() =>
                download(
                  pages.length > 1 ? `${baseName}-sheet-${shown + 1}.svg` : `${baseName}.svg`,
                  new Blob([svgDocument(pages[shown])], { type: 'image/svg+xml' }),
                )
              }
            >
              <Download size={15} /> {t('print.downloadSvg')}
            </button>
          </div>
        </div>
      )}
    </section>
  );
}
