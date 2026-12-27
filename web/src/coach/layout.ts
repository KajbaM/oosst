import type { MessageKey } from '../i18n';
import { readView, writeView, type ViewCodec } from '../viewSettings';

/**
 * The panel grid of the Coach view (FR-COACH-001, docs/13 §5.2).
 *
 * The layout is data: the grid preset and an ordered list of panel slots.
 * A slot has the panel id, the visibility and the column span. The user
 * can show, hide and move a panel. The user cannot resize a panel, so a
 * span always comes from a preset. The layout of this browser is the view
 * setting `oosst.v1.view.coach.layout` (docs/13 §1.1).
 */

/**
 * The panel registry. `minSpan` is the minimum number of grid columns of
 * the panel. To add a panel, add an entry here, add it to each preset and
 * add its component in `panels.tsx`.
 */
export const COACH_PANELS = [
  { id: 'session', title: 'coach.panel.session', minSpan: 1 },
  { id: 'target', title: 'coach.panel.target', minSpan: 1 },
  { id: 'composite', title: 'coach.panel.composite', minSpan: 1 },
  { id: 'shots', title: 'coach.panel.shots', minSpan: 1 },
  { id: 'stats', title: 'coach.panel.stats', minSpan: 1 },
  { id: 'camera', title: 'coach.panel.camera', minSpan: 1 },
  { id: 'graphs', title: 'coach.panel.graphs', minSpan: 1 },
  { id: 'notes', title: 'coach.panel.notes', minSpan: 1 },
  { id: 'sound', title: 'coach.panel.sound', minSpan: 1 },
  { id: 'whatif', title: 'coach.panel.whatif', minSpan: 1 },
  { id: 'calibration', title: 'coach.panel.calibration', minSpan: 1 },
  { id: 'sensors', title: 'coach.panel.sensors', minSpan: 1 },
] as const satisfies readonly { id: string; title: MessageKey; minSpan: number }[];

export type PanelId = (typeof COACH_PANELS)[number]['id'];

export interface PanelSlot {
  id: PanelId;
  visible: boolean;
  span: number;
}

export const PRESET_IDS = ['tablet', 'wide'] as const;
export type PresetId = (typeof PRESET_IDS)[number];

export interface CoachLayout {
  preset: PresetId;
  panels: PanelSlot[];
}

interface Preset {
  title: MessageKey;
  columns: number;
  panels: readonly PanelSlot[];
}

/** The layout presets. Each preset has each registry panel once. */
export const COACH_PRESETS: Record<PresetId, Preset> = {
  tablet: {
    title: 'coach.preset.tablet',
    columns: 2,
    panels: [
      { id: 'session', visible: true, span: 2 },
      { id: 'target', visible: true, span: 1 },
      { id: 'shots', visible: true, span: 1 },
      { id: 'stats', visible: true, span: 2 },
      // The notes panel is for a coach: hidden until the user shows it (FR-COACH-005).
      { id: 'notes', visible: false, span: 2 },
      { id: 'composite', visible: false, span: 1 },
      // The camera preview and the live graphs use CPU on a tablet: they
      // are hidden until the user shows them (FR-COACH-002, FR-COACH-004).
      { id: 'graphs', visible: false, span: 2 },
      { id: 'camera', visible: false, span: 2 },
      // The sound event log is for a coach: hidden until the user shows it (FR-COACH-006).
      { id: 'sound', visible: false, span: 2 },
      // The what-if is for the tuning of the gates: hidden until the user shows it (FR-SHOT-012).
      { id: 'whatif', visible: false, span: 2 },
      // The calibration panel changes the zero: hidden until the user shows it (FR-COACH-008).
      { id: 'calibration', visible: false, span: 2 },
      // The sensor values: hidden until the user shows them (FR-SEN-009).
      { id: 'sensors', visible: false, span: 2 },
    ],
  },
  wide: {
    title: 'coach.preset.wide',
    columns: 3,
    panels: [
      { id: 'session', visible: true, span: 3 },
      // Shown, the camera and the graphs come below the session controls.
      { id: 'camera', visible: false, span: 1 },
      { id: 'graphs', visible: false, span: 2 },
      // Shown, the notes come in a full row above the target (FR-COACH-005).
      { id: 'notes', visible: false, span: 3 },
      // Shown, the sound event log comes in a full row above the target (FR-COACH-006).
      { id: 'sound', visible: false, span: 3 },
      { id: 'whatif', visible: false, span: 3 },
      // Shown, the calibration panel comes in a full row above the target (FR-COACH-008).
      { id: 'calibration', visible: false, span: 3 },
      // Shown, the sensor values come in a full row above the target (FR-SEN-009).
      { id: 'sensors', visible: false, span: 3 },
      { id: 'target', visible: true, span: 1 },
      { id: 'composite', visible: true, span: 1 },
      { id: 'stats', visible: true, span: 1 },
      { id: 'shots', visible: true, span: 3 },
    ],
  },
};

/** The preset of a browser with no stored layout. */
export const DEFAULT_PRESET: PresetId = 'tablet';

export function presetLayout(preset: PresetId): CoachLayout {
  return { preset, panels: COACH_PRESETS[preset].panels.map((panel) => ({ ...panel })) };
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function isPreset(value: unknown): value is PresetId {
  return (PRESET_IDS as readonly unknown[]).includes(value);
}

/** The stored slots, or null when one slot is not valid for the preset grid. */
function parseSlots(value: unknown, preset: PresetId): PanelSlot[] | null {
  if (!Array.isArray(value)) return null;
  const { columns } = COACH_PRESETS[preset];
  const slots: PanelSlot[] = [];
  for (const item of value) {
    if (!isRecord(item)) return null;
    const entry = COACH_PANELS.find((panel) => panel.id === item.id);
    const { span, visible } = item;
    if (!entry || slots.some((slot) => slot.id === entry.id)) return null;
    if (typeof visible !== 'boolean' || typeof span !== 'number' || !Number.isInteger(span)) return null;
    if (span < entry.minSpan || span > columns) return null;
    slots.push({ id: entry.id, visible, span });
  }
  // A panel that this version adds is not in an older layout: add it hidden.
  for (const panel of COACH_PRESETS[preset].panels)
    if (!slots.some((slot) => slot.id === panel.id)) slots.push({ ...panel, visible: false });
  return slots;
}

/**
 * The stored layout. A value that is not valid gives its preset. When the
 * preset is not valid too, it gives `undefined`, thus the default preset.
 */
export function parseLayout(value: unknown): CoachLayout | undefined {
  if (!isRecord(value) || !isPreset(value.preset)) return undefined;
  const panels = parseSlots(value.panels, value.preset);
  return panels ? { preset: value.preset, panels } : presetLayout(value.preset);
}

const layoutCodec: ViewCodec<CoachLayout> = {
  parse: (raw) => {
    try {
      return parseLayout(JSON.parse(raw));
    } catch {
      return undefined;
    }
  },
  serialize: (layout) => JSON.stringify(layout),
};

export const LAYOUT_SETTING = ['coach', 'layout', layoutCodec] as const;

export function readCoachLayout(): CoachLayout {
  return readView(...LAYOUT_SETTING, presetLayout(DEFAULT_PRESET));
}

export function writeCoachLayout(layout: CoachLayout): void {
  writeView(...LAYOUT_SETTING, layout);
}

/**
 * Moves the panel one place up (`-1`) or down (`1`) in the list of the
 * layout editor. `hidden` panels are not in that list: the panel moves past
 * them too. A move past an end does nothing.
 */
export function movePanel(
  layout: CoachLayout,
  id: PanelId,
  step: -1 | 1,
  hidden: readonly PanelId[] = [],
): CoachLayout {
  const from = layout.panels.findIndex((panel) => panel.id === id);
  if (from < 0) return layout;
  let to = from + step;
  while (hidden.includes(layout.panels[to]?.id)) to += step;
  if (to < 0 || to >= layout.panels.length) return layout;
  const panels = [...layout.panels];
  panels.splice(to, 0, ...panels.splice(from, 1));
  return { ...layout, panels };
}

export function setPanelVisible(layout: CoachLayout, id: PanelId, visible: boolean): CoachLayout {
  return {
    ...layout,
    panels: layout.panels.map((panel) => (panel.id === id ? { ...panel, visible } : panel)),
  };
}
