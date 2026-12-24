import {
  card_distance_json,
  lens_json,
  lens_table_json,
  reduced_distance_json,
  sight_clicks_json,
  validate_setting_json,
} from '../../pkg/oosst_wasm';

/**
 * The model of the Tools view (FR-TOOL-002/003/004/006/007/008, docs/13 §9). The
 * formulas run in the core through WASM (A2); this module only maps the
 * library data and the inputs in metres to the core inputs in mm.
 */

/** The discipline fields that the tools use (`GET /api/v1/disciplines`). */
export interface ToolDiscipline {
  id: string;
  name: string;
  target_id: string;
  nominal_distance_m: number;
  center_height_m: number;
}

/** The target fields that the tools use (`GET /api/v1/targets/{id}`). */
export interface ToolTarget {
  id: string;
  name: string;
  card: { width_mm: number; height_mm: number };
  black: { diameter_mm: number };
  rings: { score: number; diameter_mm: number }[];
}

export interface ReducedResult {
  k: number;
  card_width_mm: number;
  card_height_mm: number;
  black_diameter_mm: number;
  ten_ring_diameter_mm: number;
  mounting_height_mm: number;
  elevation_deg: number;
  max_single_sheet_mm: { a4: number | null; a3: number | null };
}

export type BlackPxRange = 'recommended' | 'acceptable' | 'outside';

export interface LensResult {
  k: number;
  px_per_mm: number;
  focal_mm: number;
  black_px: number;
  fov_x_mm: number;
  black_px_range: BlackPxRange;
}

/** One lens of the comparison (FR-TOOL-006). */
export interface LensRow {
  focal_mm: number;
  black_px: number;
  black_px_range: BlackPxRange;
  fov_x_mm: number;
  fov_y_mm: number;
  travel_mm: number;
  best: boolean;
}

export interface CardDistance {
  k: number;
  practice_distance_mm: number;
}

export interface SightClicks {
  clicks_x: number;
  clicks_y: number;
  click_nominal_mm: number;
  rest_x_mm: number;
  rest_y_mm: number;
}

/** A core answer. `field` is the UI input name, or null. */
export type ToolAnswer<T> = { ok: true; result: T } | { ok: false; field: string | null; message: string };

export interface ReducedInputs {
  practice_distance_m: number;
  eye_offset_m: number;
  eye_height_m: number;
}

export interface LensInputs {
  practice_distance_m: number;
  eye_offset_m: number;
  pixel_pitch_um: number;
  width_px: number;
  given: { black_px: number } | { focal_mm: number };
}

/** Core field names in mm and the UI input names in m. */
const FIELD_NAMES: Record<string, string> = {
  practice_distance_mm: 'practice_distance_m',
  eye_offset_mm: 'eye_offset_m',
  eye_height_mm: 'eye_height_m',
};

function answer<T>(json: string): ToolAnswer<T> {
  const parsed = JSON.parse(json) as
    { ok: true; result: T } | { ok: false; field: string | null; message: string };
  if (parsed.ok) return parsed;
  return {
    ok: false,
    field: parsed.field && (FIELD_NAMES[parsed.field] ?? parsed.field),
    message: parsed.message,
  };
}

const mm = (metres: number) => metres * 1000;

/** The diameter of the 10 ring of the target. */
export function tenRingDiameter(target: ToolTarget): number {
  return target.rings.find((ring) => ring.score === 10)?.diameter_mm ?? Number.NaN;
}

/** The values of the Reduced distance tool (FR-TOOL-002, FR-TOOL-003). */
export function reducedDistance(
  discipline: ToolDiscipline,
  target: ToolTarget,
  inputs: ReducedInputs,
): ToolAnswer<ReducedResult> {
  return answer(
    reduced_distance_json(
      JSON.stringify({
        nominal_distance_mm: mm(discipline.nominal_distance_m),
        centre_height_mm: mm(discipline.center_height_m),
        practice_distance_mm: mm(inputs.practice_distance_m),
        eye_offset_mm: mm(inputs.eye_offset_m),
        eye_height_mm: mm(inputs.eye_height_m),
        card_width_mm: target.card.width_mm,
        card_height_mm: target.card.height_mm,
        black_diameter_mm: target.black.diameter_mm,
        ten_ring_diameter_mm: tenRingDiameter(target),
      }),
    ),
  );
}

/** The values of the lens calculator (FR-TOOL-004). */
export function lensValues(
  discipline: ToolDiscipline,
  target: ToolTarget,
  inputs: LensInputs,
): ToolAnswer<LensResult> {
  return answer(
    lens_json(
      JSON.stringify({
        nominal_distance_mm: mm(discipline.nominal_distance_m),
        practice_distance_mm: mm(inputs.practice_distance_m),
        eye_offset_mm: mm(inputs.eye_offset_m),
        pixel_pitch_um: inputs.pixel_pitch_um,
        width_px: inputs.width_px,
        black_diameter_mm: target.black.diameter_mm,
        given: inputs.given,
      }),
    ),
  );
}

/** The usual lenses for the discipline and the camera (FR-TOOL-006). */
export function lensTable(
  discipline: ToolDiscipline,
  target: ToolTarget,
  inputs: Omit<LensInputs, 'given'> & { height_px: number; wanted_black_px: number },
): ToolAnswer<LensRow[]> {
  return answer(
    lens_table_json(
      JSON.stringify({
        nominal_distance_mm: mm(discipline.nominal_distance_m),
        practice_distance_mm: mm(inputs.practice_distance_m),
        eye_offset_mm: mm(inputs.eye_offset_m),
        pixel_pitch_um: inputs.pixel_pitch_um,
        width_px: inputs.width_px,
        height_px: inputs.height_px,
        black_diameter_mm: target.black.diameter_mm,
        wanted_black_px: inputs.wanted_black_px,
      }),
    ),
  );
}

/** The practice distance of a card with a measured black diameter (FR-TOOL-007). */
export function cardDistance(
  discipline: ToolDiscipline,
  target: ToolTarget,
  inputs: { eye_offset_m: number; measured_black_mm: number },
): ToolAnswer<CardDistance> {
  return answer(
    card_distance_json(
      JSON.stringify({
        nominal_distance_mm: mm(discipline.nominal_distance_m),
        eye_offset_mm: mm(inputs.eye_offset_m),
        black_diameter_mm: target.black.diameter_mm,
        measured_black_mm: inputs.measured_black_mm,
      }),
    ),
  );
}

/** The clicks that move the group to the centre (FR-TOOL-008). */
export function sightClicks(
  discipline: ToolDiscipline,
  inputs: { mpi_x_mm: number; mpi_y_mm: number; click_mm: number; click_distance_m: number },
): ToolAnswer<SightClicks> {
  return answer(
    sight_clicks_json(
      JSON.stringify({
        mpi_x_mm: inputs.mpi_x_mm,
        mpi_y_mm: inputs.mpi_y_mm,
        click_mm: inputs.click_mm,
        click_distance_mm: mm(inputs.click_distance_m),
        nominal_distance_mm: mm(discipline.nominal_distance_m),
      }),
    ),
  );
}

/** The first schema error of a `tools.*` value, or null when it is valid. */
export function fieldError(key: string, value: number | string): string | null {
  if (typeof value === 'number' && !Number.isFinite(value)) return key;
  const errors = JSON.parse(validate_setting_json(key, JSON.stringify(value))) as string[];
  return errors[0] ?? null;
}

export const TOOL_IDS = ['reduced', 'lens', 'sight', 'print', 'latency'] as const;
export type ToolId = (typeof TOOL_IDS)[number];

/** The tool of a `#tools/<id>` hash, the first tool for an unknown id, or null. */
export function toolFromHash(hash: string): ToolId | null {
  if (hash !== '#tools' && !hash.startsWith('#tools/')) return null;
  const id = hash.slice('#tools/'.length);
  return (TOOL_IDS as readonly string[]).includes(id) ? (id as ToolId) : 'reduced';
}
