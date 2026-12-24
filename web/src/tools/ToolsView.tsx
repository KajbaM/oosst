import { Calculator, Camera, Crosshair, Printer, Ruler, Timer } from 'lucide-react';
import { type JSX, useEffect, useState } from 'react';
import { errorMessage, requestJson } from '../api';
import { t } from '../i18n';
import { AdvancedChangedNotice, HiddenSettingsGroup, UiModeSwitch } from '../uiMode';
import LatencyTool from './LatencyTool';
import LensTool from './LensTool';
import TargetPrintTool from './print/TargetPrintTool';
import ReducedDistanceTool from './ReducedDistanceTool';
import SightTool from './SightTool';
import { useToolDiscipline } from './toolFields';
import { toolFromHash, type ToolDiscipline, type ToolId, type ToolTarget } from './toolsModel';
import './Tools.css';

/** The time before the next try to read a target that did not load. */
const TARGET_RETRY_MS = 5000;

/** The equipment values that the lens calculator starts from. */
export interface EquipmentLens {
  pixel_pitch_mm: number | null;
  focal_mm: number | null;
  width_px: number | null;
  height_px?: number | null;
}

interface AppSettings {
  settings?: {
    lens?: { pixel_pitch_mm?: number | null; focal_mm?: number | null };
    camera?: { width?: number | null; height?: number | null };
  };
}

/**
 * The Tools view (FR-TOOL-002/003/004, docs/13 §9): a list of the tools and
 * the selected tool. The selected tool is in the URL hash (`#tools/<id>`).
 * The tools send no station command, so every role can use them.
 */
export default function ToolsView({
  e2eP50Ms = null,
  e2eP95Ms = null,
}: {
  /** The aim latency that this browser measures (docs/19 §7). */
  e2eP50Ms?: number | null;
  e2eP95Ms?: number | null;
} = {}) {
  const [tool, setTool] = useState<ToolId>(() => toolFromHash(window.location.hash) ?? 'reduced');
  const [disciplines, setDisciplines] = useState<ToolDiscipline[]>([]);
  const [targets, setTargets] = useState<Record<string, ToolTarget>>({});
  const [equipment, setEquipment] = useState<EquipmentLens | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [disciplineId, setDisciplineId] = useToolDiscipline();

  useEffect(() => {
    if (!toolFromHash(window.location.hash)) window.history.replaceState(null, '', `#tools/${tool}`);
    const update = () => {
      const next = toolFromHash(window.location.hash);
      if (next) setTool(next);
    };
    window.addEventListener('hashchange', update);
    return () => window.removeEventListener('hashchange', update);
    // The first hash only.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    requestJson<{ disciplines: ToolDiscipline[] }>('/api/v1/disciplines')
      .then((answer) => setDisciplines(answer.disciplines))
      .catch((reason: unknown) => setLoadError(errorMessage(reason)));
    requestJson<AppSettings>('/api/v1/settings/app')
      .then((answer) =>
        setEquipment({
          pixel_pitch_mm: answer.settings?.lens?.pixel_pitch_mm ?? null,
          focal_mm: answer.settings?.lens?.focal_mm ?? null,
          width_px: answer.settings?.camera?.width ?? null,
          height_px: answer.settings?.camera?.height ?? null,
        }),
      )
      .catch(() => setEquipment({ pixel_pitch_mm: null, focal_mm: null, width_px: null }));
  }, []);

  const discipline = disciplines.find((item) => item.id === disciplineId) ?? disciplines[0] ?? null;
  const targetId = discipline?.target_id ?? null;
  useEffect(() => {
    if (!targetId || targets[targetId]) return undefined;
    let retry: number | undefined;
    const load = () =>
      requestJson<ToolTarget>(`/api/v1/targets/${targetId}`)
        .then((target) => {
          setTargets((current) => ({ ...current, [targetId]: target }));
          setLoadError(null);
        })
        .catch((reason: unknown) => {
          setLoadError(errorMessage(reason));
          retry = window.setTimeout(() => void load(), TARGET_RETRY_MS);
        });
    void load();
    return () => window.clearTimeout(retry);
  }, [targetId, targets]);
  const target = targetId ? (targets[targetId] ?? null) : null;

  const links: { id: ToolId; label: string; icon: JSX.Element }[] = [
    { id: 'reduced', label: t('tools.reduced.title'), icon: <Ruler size={15} /> },
    { id: 'lens', label: t('tools.lens.title'), icon: <Camera size={15} /> },
    { id: 'sight', label: t('tools.sight.title'), icon: <Crosshair size={15} /> },
    { id: 'print', label: t('print.title'), icon: <Printer size={15} /> },
    { id: 'latency', label: t('tools.latency.title'), icon: <Timer size={15} /> },
  ];
  const setup = { disciplines, discipline, setDisciplineId, target };

  return (
    // FR-UI-008: the page counts the hidden tool settings that are not the default.
    <HiddenSettingsGroup>
      <main className="settings-page tools-page">
        <header className="settings-page-heading">
          <div>
            <h1>{t('tools.title')}</h1>
            <p>{t('tools.subtitle')}</p>
          </div>
          <div className="settings-page-actions">
            <UiModeSwitch />
            <Calculator size={22} aria-hidden="true" />
          </div>
        </header>
        <AdvancedChangedNotice />
        {loadError && (
          <p className="settings-warning" role="alert">
            {t('tools.loadError', { message: loadError })}
          </p>
        )}
        <div className="tools-layout">
          <nav className="tools-list" aria-label={t('tools.list')}>
            {links.map((link) => (
              <a
                key={link.id}
                href={`#tools/${link.id}`}
                className={tool === link.id ? 'tools-link active' : 'tools-link'}
                aria-current={tool === link.id ? 'page' : undefined}
              >
                {link.icon} {link.label}
              </a>
            ))}
          </nav>
          {tool === 'reduced' ? (
            <ReducedDistanceTool {...setup} />
          ) : tool === 'lens' ? (
            <LensTool {...setup} equipment={equipment} />
          ) : tool === 'sight' ? (
            <SightTool {...setup} />
          ) : tool === 'latency' ? (
            <LatencyTool e2eP50Ms={e2eP50Ms} e2eP95Ms={e2eP95Ms} />
          ) : (
            <TargetPrintTool {...setup} />
          )}
        </div>
      </main>
    </HiddenSettingsGroup>
  );
}
