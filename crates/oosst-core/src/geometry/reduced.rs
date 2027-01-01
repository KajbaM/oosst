//! Reduced-distance practice: print scale, scaled sizes, mounting height,
//! elevation angle, single-sheet fit and lens values (FR-TOOL-002/003/004,
//! docs/10 §5, §7, docs/06 §3).
//!
//! D is the practice distance from the muzzle (and the camera) to the
//! target face. e is the eye offset, the horizontal distance from the eye
//! to the muzzle. The print scale is `k = (D + e) / (D_nom + e)`.
//!
//! Pure functions only (A1); transcendental functions come from `libm`
//! (A15).

use serde::{Deserialize, Serialize};
use std::fmt;

/// Printer margin on each side of a sheet (docs/10 §7).
pub const PRINT_MARGIN_MM: f64 = 6.0;
/// Band at the bottom of a sheet for the rulers and the footer (docs/10 §7).
pub const PRINT_BAND_MM: f64 = 30.0;
/// Room for the label to the right of a ruler.
const PRINT_RULER_LABEL_MM: f64 = 25.0;

/// Smallest recommended black diameter in the image (docs/06 §3).
pub const BLACK_PX_RECOMMENDED: f64 = 80.0;
/// Smallest acceptable black diameter in the image (NFR-ACC-003, docs/10 §5).
pub const BLACK_PX_ACCEPTABLE: f64 = crate::vision::quality::MIN_DIAMETER_PX;

/// An input that is not valid. `field` is the name of the input field, so
/// the UI can show the message on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct ToolInputError {
    pub field: &'static str,
}

impl fmt::Display for ToolInputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "`{}` is out of range", self.field)
    }
}

impl std::error::Error for ToolInputError {}

pub(super) fn positive(field: &'static str, value: f64) -> Result<f64, ToolInputError> {
    if value.is_finite() && value > 0.0 {
        Ok(value)
    } else {
        Err(ToolInputError { field })
    }
}

fn non_negative(field: &'static str, value: f64) -> Result<f64, ToolInputError> {
    if value.is_finite() && value >= 0.0 {
        Ok(value)
    } else {
        Err(ToolInputError { field })
    }
}

fn finite(field: &'static str, value: f64) -> Result<f64, ToolInputError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(ToolInputError { field })
    }
}

/// Print scale `k = (D + e) / (D_nom + e)` (FR-TOOL-003, docs/10 §7).
/// D must be positive and not longer than D_nom.
pub fn print_scale(
    practice_distance_mm: f64,
    nominal_distance_mm: f64,
    eye_offset_mm: f64,
) -> Result<f64, ToolInputError> {
    let nominal = positive("nominal_distance_mm", nominal_distance_mm)?;
    let practice = positive("practice_distance_mm", practice_distance_mm)?;
    if practice > nominal {
        return Err(ToolInputError {
            field: "practice_distance_mm",
        });
    }
    let offset = non_negative("eye_offset_mm", eye_offset_mm)?;
    Ok((practice + offset) / (nominal + offset))
}

/// Mounting height of the scaled target centre, `h = h_eye + (H − h_eye)·k`
/// (FR-TOOL-002, docs/10 §7).
pub fn mounting_height_mm(
    eye_height_mm: f64,
    centre_height_mm: f64,
    practice_distance_mm: f64,
    nominal_distance_mm: f64,
    eye_offset_mm: f64,
) -> Result<f64, ToolInputError> {
    let eye = positive("eye_height_mm", eye_height_mm)?;
    let centre = finite("centre_height_mm", centre_height_mm)?;
    let k = print_scale(practice_distance_mm, nominal_distance_mm, eye_offset_mm)?;
    Ok(eye + (centre - eye) * k)
}

/// Elevation angle of the line of sight in degrees, positive up,
/// `atan((H − h_eye) / (D_nom + e))` (FR-TOOL-002, docs/10 §7). It is the
/// same at the practice distance with the mounting height.
pub fn elevation_angle_deg(
    eye_height_mm: f64,
    centre_height_mm: f64,
    nominal_distance_mm: f64,
    eye_offset_mm: f64,
) -> Result<f64, ToolInputError> {
    let eye = positive("eye_height_mm", eye_height_mm)?;
    let centre = finite("centre_height_mm", centre_height_mm)?;
    let nominal = positive("nominal_distance_mm", nominal_distance_mm)?;
    let offset = non_negative("eye_offset_mm", eye_offset_mm)?;
    Ok(libm::atan2(centre - eye, nominal + offset).to_degrees())
}

/// The paper sizes of the single-sheet fit (docs/10 §7, docs/13 §9).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Paper {
    A4,
    A3,
    Letter,
}

impl Paper {
    /// Portrait width and height in mm.
    pub fn size_mm(self) -> (f64, f64) {
        match self {
            Self::A4 => (210.0, 297.0),
            Self::A3 => (297.0, 420.0),
            Self::Letter => (215.9, 279.4),
        }
    }

    /// Portrait width and height of the area for the card: the sheet less
    /// the margins and the bottom band.
    pub fn usable_mm(self) -> (f64, f64) {
        usable_area_mm(self.size_mm())
    }
}

/// The area for the card on a sheet of `width × height` mm.
pub fn usable_area_mm((width, height): (f64, f64)) -> (f64, f64) {
    (
        width - 2.0 * PRINT_MARGIN_MM,
        height - 2.0 * PRINT_MARGIN_MM - PRINT_BAND_MM,
    )
}

/// The largest scale at which a card of `card_width × card_height` mm fits
/// one sheet, in the best page orientation. The card does not turn, as in
/// the print layout (the rapid-fire aiming lines are horizontal).
pub fn max_single_sheet_scale(
    card_width_mm: f64,
    card_height_mm: f64,
    paper: Paper,
) -> Result<f64, ToolInputError> {
    let card_width = positive("card_width_mm", card_width_mm)?;
    let card_height = positive("card_height_mm", card_height_mm)?;
    let (width, height) = paper.size_mm();
    let pages = [
        usable_area_mm((width, height)),
        usable_area_mm((height, width)),
    ];
    let mut best: f64 = 0.0;
    for (usable_width, usable_height) in pages {
        best = best.max((usable_width / card_width).min(usable_height / card_height));
    }
    Ok(best)
}

/// The longest practice distance at which the scaled card fits one sheet,
/// at most D_nom. `None` when the card does not fit at any distance.
pub fn max_single_sheet_distance_mm(
    card_width_mm: f64,
    card_height_mm: f64,
    paper: Paper,
    nominal_distance_mm: f64,
    eye_offset_mm: f64,
) -> Result<Option<f64>, ToolInputError> {
    let nominal = positive("nominal_distance_mm", nominal_distance_mm)?;
    let offset = non_negative("eye_offset_mm", eye_offset_mm)?;
    let k = max_single_sheet_scale(card_width_mm, card_height_mm, paper)?;
    if k >= 1.0 {
        return Ok(Some(nominal));
    }
    let distance = k * (nominal + offset) - offset;
    Ok((distance > 0.0).then_some(distance))
}

/// The inputs of the Reduced distance tool (FR-TOOL-002, FR-TOOL-003).
/// The UI fills the target and discipline values from the library.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReducedDistanceInput {
    pub nominal_distance_mm: f64,
    pub centre_height_mm: f64,
    pub practice_distance_mm: f64,
    pub eye_offset_mm: f64,
    pub eye_height_mm: f64,
    pub card_width_mm: f64,
    pub card_height_mm: f64,
    pub black_diameter_mm: f64,
    pub ten_ring_diameter_mm: f64,
}

/// The longest single-sheet practice distance for A4 and A3.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SheetFit {
    pub a4: Option<f64>,
    pub a3: Option<f64>,
}

/// The values of the Reduced distance tool.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReducedDistance {
    pub k: f64,
    pub card_width_mm: f64,
    pub card_height_mm: f64,
    pub black_diameter_mm: f64,
    pub ten_ring_diameter_mm: f64,
    pub mounting_height_mm: f64,
    pub elevation_deg: f64,
    pub max_single_sheet_mm: SheetFit,
}

/// All values of the Reduced distance tool (FR-TOOL-002, FR-TOOL-003).
pub fn reduced_distance(input: &ReducedDistanceInput) -> Result<ReducedDistance, ToolInputError> {
    let k = print_scale(
        input.practice_distance_mm,
        input.nominal_distance_mm,
        input.eye_offset_mm,
    )?;
    let mounting_height_mm = mounting_height_mm(
        input.eye_height_mm,
        input.centre_height_mm,
        input.practice_distance_mm,
        input.nominal_distance_mm,
        input.eye_offset_mm,
    )?;
    let elevation_deg = elevation_angle_deg(
        input.eye_height_mm,
        input.centre_height_mm,
        input.nominal_distance_mm,
        input.eye_offset_mm,
    )?;
    let card_width = positive("card_width_mm", input.card_width_mm)?;
    let card_height = positive("card_height_mm", input.card_height_mm)?;
    let black = positive("black_diameter_mm", input.black_diameter_mm)?;
    let ten = positive("ten_ring_diameter_mm", input.ten_ring_diameter_mm)?;
    let fit = |paper| {
        max_single_sheet_distance_mm(
            card_width,
            card_height,
            paper,
            input.nominal_distance_mm,
            input.eye_offset_mm,
        )
    };
    Ok(ReducedDistance {
        k,
        card_width_mm: card_width * k,
        card_height_mm: card_height * k,
        black_diameter_mm: black * k,
        ten_ring_diameter_mm: ten * k,
        mounting_height_mm,
        elevation_deg,
        max_single_sheet_mm: SheetFit {
            a4: fit(Paper::A4)?,
            a3: fit(Paper::A3)?,
        },
    })
}

/// The value that the user gives to the lens calculator.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LensGiven {
    /// The wanted black diameter in the image.
    BlackPx(f64),
    /// The focal length of the lens.
    FocalMm(f64),
}

/// The inputs of the lens calculator (FR-TOOL-004).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LensInput {
    pub nominal_distance_mm: f64,
    pub practice_distance_mm: f64,
    pub eye_offset_mm: f64,
    pub pixel_pitch_um: f64,
    pub width_px: u32,
    pub black_diameter_mm: f64,
    pub given: LensGiven,
}

/// Where a black diameter in px is relative to the limits of docs/06 §3.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlackPxRange {
    /// At least 80 px, and the disk fits in the image width.
    Recommended,
    /// 60 px to 80 px.
    Acceptable,
    /// Less than 60 px, or wider than the image.
    Outside,
}

/// The range class of a black diameter in px in an image `width_px` wide.
pub fn black_px_range(black_px: f64, width_px: u32) -> BlackPxRange {
    if black_px.is_nan() || black_px < BLACK_PX_ACCEPTABLE || black_px > f64::from(width_px) {
        BlackPxRange::Outside
    } else if black_px < BLACK_PX_RECOMMENDED {
        BlackPxRange::Acceptable
    } else {
        BlackPxRange::Recommended
    }
}

/// The values of the lens calculator.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LensResult {
    pub k: f64,
    /// Scale s in px per nominal mm.
    pub px_per_mm: f64,
    pub focal_mm: f64,
    pub black_px: f64,
    /// Horizontal field of view in nominal mm.
    pub fov_x_mm: f64,
    pub black_px_range: BlackPxRange,
}

/// The focal length that gives `black_px` (FR-TOOL-004, docs/06 §3):
/// `f = s · D · p / k` with `s = black_px / black_diameter_mm`.
pub fn focal_for_black_px(
    black_px: f64,
    black_diameter_mm: f64,
    practice_distance_mm: f64,
    pixel_pitch_mm: f64,
    print_scale: f64,
) -> Result<f64, ToolInputError> {
    let s = positive("black_px", black_px)? / positive("black_diameter_mm", black_diameter_mm)?;
    Ok(s * positive("practice_distance_mm", practice_distance_mm)?
        * positive("pixel_pitch_um", pixel_pitch_mm)?
        / positive("k", print_scale)?)
}

/// The black diameter in px that a focal length gives (FR-TOOL-004,
/// docs/10 §5): `2 · R_black · f · k / (D · p)`.
pub fn black_px_for_focal(
    focal_mm: f64,
    black_diameter_mm: f64,
    practice_distance_mm: f64,
    pixel_pitch_mm: f64,
    print_scale: f64,
) -> Result<f64, ToolInputError> {
    let s = positive("focal_mm", focal_mm)? * positive("k", print_scale)?
        / (positive("practice_distance_mm", practice_distance_mm)?
            * positive("pixel_pitch_um", pixel_pitch_mm)?);
    Ok(positive("black_diameter_mm", black_diameter_mm)? * s)
}

/// All values of the lens calculator (FR-TOOL-004).
pub fn lens(input: &LensInput) -> Result<LensResult, ToolInputError> {
    let k = print_scale(
        input.practice_distance_mm,
        input.nominal_distance_mm,
        input.eye_offset_mm,
    )?;
    let pitch_mm = positive("pixel_pitch_um", input.pixel_pitch_um)? / 1_000.0;
    if input.width_px == 0 {
        return Err(ToolInputError { field: "width_px" });
    }
    let black_mm = positive("black_diameter_mm", input.black_diameter_mm)?;
    let (focal_mm, black_px) = match input.given {
        LensGiven::BlackPx(px) => (
            focal_for_black_px(px, black_mm, input.practice_distance_mm, pitch_mm, k)?,
            px,
        ),
        LensGiven::FocalMm(focal) => (
            focal,
            black_px_for_focal(focal, black_mm, input.practice_distance_mm, pitch_mm, k)?,
        ),
    };
    let px_per_mm = black_px / black_mm;
    Ok(LensResult {
        k,
        px_per_mm,
        focal_mm,
        black_px,
        fov_x_mm: f64::from(input.width_px) / px_per_mm,
        black_px_range: black_px_range(black_px, input.width_px),
    })
}

/// Overlap of two neighbour tiles (FR-TOOL-001, docs/13 §9).
pub const PRINT_OVERLAP_MM: f64 = 10.0;
/// Gap between two copies on one sheet (FR-TOOL-001, docs/13 §9).
pub const PRINT_COPY_GAP_MM: f64 = 4.0;
/// The most sheets of one print.
pub const PRINT_MAX_SHEETS: usize = 64;
/// Rounding tolerance of the fit checks.
const FIT_EPS_MM: f64 = 1e-6;

/// The paper of the target print tool.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrintPaper {
    A4,
    A3,
    Letter,
    Custom { width_mm: f64, height_mm: f64 },
}

impl PrintPaper {
    /// Portrait width and height in mm.
    pub fn size_mm(self) -> (f64, f64) {
        match self {
            Self::A4 => Paper::A4.size_mm(),
            Self::A3 => Paper::A3.size_mm(),
            Self::Letter => Paper::Letter.size_mm(),
            Self::Custom {
                width_mm,
                height_mm,
            } => (width_mm, height_mm),
        }
    }
}

/// One card, or as many copies as fit one sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Copies {
    One,
    Fill,
}

/// A point on the page or the card, in mm, y down.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x_mm: f64,
    pub y_mm: f64,
}

impl Point {
    pub fn new(x_mm: f64, y_mm: f64) -> Self {
        Self { x_mm, y_mm }
    }
}

/// A rectangle in mm: the top-left corner, the width and the height.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x_mm: f64,
    pub y_mm: f64,
    pub width_mm: f64,
    pub height_mm: f64,
}

impl Rect {
    pub fn new(x_mm: f64, y_mm: f64, width_mm: f64, height_mm: f64) -> Self {
        Self {
            x_mm,
            y_mm,
            width_mm,
            height_mm,
        }
    }

    fn intersect(self, other: Rect) -> Rect {
        let left = self.x_mm.max(other.x_mm);
        let top = self.y_mm.max(other.y_mm);
        let right = (self.x_mm + self.width_mm).min(other.x_mm + other.width_mm);
        let bottom = (self.y_mm + self.height_mm).min(other.y_mm + other.height_mm);
        Rect::new(left, top, (right - left).max(0.0), (bottom - top).max(0.0))
    }
}

/// The inputs of the print layout (FR-TOOL-001).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PrintLayoutInput {
    /// The nominal card size.
    pub card_width_mm: f64,
    pub card_height_mm: f64,
    /// Print scale, in (0, 1].
    pub k: f64,
    /// The measured length of the true 100 mm ruler of an earlier print.
    pub ruler_measured_mm: f64,
    pub paper: PrintPaper,
    pub copies: Copies,
}

/// One sheet of a print.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PrintSheet {
    /// Tile row and column, from 1.
    pub row: u32,
    pub column: u32,
    /// The page position of the top-left corner of each card.
    pub cards: Vec<Point>,
    /// The page area in which the cards are drawn.
    pub clip: Rect,
    /// The rulers are on this sheet.
    pub rulers: bool,
}

/// The page layout of a print (FR-TOOL-001, docs/13 §9). Page and card
/// coordinates are in printed mm, y down, after the printer correction.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PrintLayout {
    pub page_width_mm: f64,
    pub page_height_mm: f64,
    pub landscape: bool,
    /// Printer correction `100 / ruler_measured_mm`.
    pub factor: f64,
    /// Printed card size: nominal size · k · factor.
    pub card_width_mm: f64,
    pub card_height_mm: f64,
    /// The area for the cards and the band for the rulers and the footer.
    pub area: Rect,
    pub band: Rect,
    /// Tiles (one card) or copies (fill) across and down.
    pub columns: u32,
    pub rows: u32,
    pub overlap_mm: f64,
    /// Alignment mark centres in card coordinates, in the tile overlaps.
    pub alignment_marks: Vec<Point>,
    pub true_ruler_mm: f64,
    pub nominal_ruler_mm: f64,
    pub sheets: Vec<PrintSheet>,
}

/// The number of tiles of `length` mm in `available` mm with the overlap.
fn tile_count(length: f64, available: f64) -> usize {
    if length <= available + FIT_EPS_MM {
        return 1;
    }
    let step = available - PRINT_OVERLAP_MM;
    libm::ceil((length - PRINT_OVERLAP_MM - FIT_EPS_MM) / step) as usize
}

/// The number of copies of `length` mm in `available` mm with the gap.
fn copy_count(length: f64, available: f64) -> usize {
    libm::floor((available + PRINT_COPY_GAP_MM + FIT_EPS_MM) / (length + PRINT_COPY_GAP_MM))
        as usize
}

/// The centre of the window of tile `index` along a card of `length` mm.
fn window_centre(index: usize, step: f64, available: f64, length: f64) -> f64 {
    let start = index as f64 * step;
    (start + (start + available).min(length)) / 2.0
}

/// The page layout of a print (FR-TOOL-001): orientation, tiles or copies,
/// clip areas, alignment marks and rulers.
pub fn print_layout(input: &PrintLayoutInput) -> Result<PrintLayout, ToolInputError> {
    let k = positive("k", input.k)?;
    if k > 1.0 {
        return Err(ToolInputError { field: "k" });
    }
    let factor = 100.0 / positive("ruler_measured_mm", input.ruler_measured_mm)?;
    let card_width = positive("card_width_mm", input.card_width_mm)? * k * factor;
    let card_height = positive("card_height_mm", input.card_height_mm)? * k * factor;
    let (paper_width, paper_height) = input.paper.size_mm();
    let paper_width = positive("paper", paper_width)?;
    let paper_height = positive("paper", paper_height)?;

    // (landscape, page width, page height, columns, rows), portrait first.
    let mut options = Vec::new();
    for landscape in [false, true] {
        let (width, height) = if landscape {
            (paper_height, paper_width)
        } else {
            (paper_width, paper_height)
        };
        let (area_width, area_height) = usable_area_mm((width, height));
        if area_width <= PRINT_OVERLAP_MM || area_height <= PRINT_OVERLAP_MM {
            continue;
        }
        let (columns, rows) = match input.copies {
            Copies::One => (
                tile_count(card_width, area_width),
                tile_count(card_height, area_height),
            ),
            Copies::Fill => (
                copy_count(card_width, area_width),
                copy_count(card_height, area_height),
            ),
        };
        options.push((landscape, width, height, columns, rows));
    }
    let ruler_width = 100.0 * factor + PRINT_RULER_LABEL_MM;
    let better = |a: &(bool, f64, f64, usize, usize), b: &(bool, f64, f64, usize, usize)| {
        let order = match input.copies {
            // Fewer sheets.
            Copies::One => (b.3 * b.4).cmp(&(a.3 * a.4)),
            // More copies.
            Copies::Fill => (a.3 * a.4).cmp(&(b.3 * b.4)),
        };
        // On a tie, the page with room for the true ruler wins, then portrait.
        let has_ruler = |width: f64| usable_area_mm((width, width)).0 >= ruler_width;
        order.then(has_ruler(a.1).cmp(&has_ruler(b.1))).is_gt()
    };
    let mut chosen = *options.first().ok_or(ToolInputError { field: "paper" })?;
    for option in &options[1..] {
        if better(option, &chosen) {
            chosen = *option;
        }
    }
    let (landscape, page_width, page_height, columns, rows) = chosen;
    if columns == 0
        || rows == 0
        || (input.copies == Copies::One && columns * rows > PRINT_MAX_SHEETS)
    {
        return Err(ToolInputError { field: "paper" });
    }

    let area = {
        let (width, height) = usable_area_mm((page_width, page_height));
        Rect::new(PRINT_MARGIN_MM, PRINT_MARGIN_MM, width, height)
    };
    let band = Rect::new(
        PRINT_MARGIN_MM,
        page_height - PRINT_MARGIN_MM - PRINT_BAND_MM,
        area.width_mm,
        PRINT_BAND_MM,
    );

    let mut sheets = Vec::new();
    let mut alignment_marks = Vec::new();
    match input.copies {
        Copies::Fill => {
            let grid_width = columns as f64 * (card_width + PRINT_COPY_GAP_MM) - PRINT_COPY_GAP_MM;
            let grid_height = rows as f64 * (card_height + PRINT_COPY_GAP_MM) - PRINT_COPY_GAP_MM;
            let left = area.x_mm + (area.width_mm - grid_width) / 2.0;
            let top = area.y_mm + (area.height_mm - grid_height) / 2.0;
            let mut cards = Vec::new();
            for row in 0..rows {
                for column in 0..columns {
                    cards.push(Point::new(
                        left + column as f64 * (card_width + PRINT_COPY_GAP_MM),
                        top + row as f64 * (card_height + PRINT_COPY_GAP_MM),
                    ));
                }
            }
            sheets.push(PrintSheet {
                row: 1,
                column: 1,
                cards,
                clip: area,
                rulers: true,
            });
        }
        Copies::One if columns == 1 && rows == 1 => {
            let origin = Point::new(
                area.x_mm + (area.width_mm - card_width) / 2.0,
                area.y_mm + (area.height_mm - card_height) / 2.0,
            );
            sheets.push(PrintSheet {
                row: 1,
                column: 1,
                cards: vec![origin],
                clip: Rect::new(origin.x_mm, origin.y_mm, card_width, card_height),
                rulers: true,
            });
        }
        Copies::One => {
            let step_x = area.width_mm - PRINT_OVERLAP_MM;
            let step_y = area.height_mm - PRINT_OVERLAP_MM;
            for row in 0..rows {
                for column in 0..columns {
                    let origin = Point::new(
                        area.x_mm - column as f64 * step_x,
                        area.y_mm - row as f64 * step_y,
                    );
                    let card = Rect::new(origin.x_mm, origin.y_mm, card_width, card_height);
                    sheets.push(PrintSheet {
                        row: row as u32 + 1,
                        column: column as u32 + 1,
                        cards: vec![origin],
                        clip: area.intersect(card),
                        rulers: row == 0 && column == 0,
                    });
                }
            }
            let half = PRINT_OVERLAP_MM / 2.0;
            for column in 1..columns {
                for row in 0..rows {
                    alignment_marks.push(Point::new(
                        column as f64 * step_x + half,
                        window_centre(row, step_y, area.height_mm, card_height),
                    ));
                }
            }
            for row in 1..rows {
                for column in 0..columns {
                    alignment_marks.push(Point::new(
                        window_centre(column, step_x, area.width_mm, card_width),
                        row as f64 * step_y + half,
                    ));
                }
            }
        }
    }

    Ok(PrintLayout {
        page_width_mm: page_width,
        page_height_mm: page_height,
        landscape,
        factor,
        card_width_mm: card_width,
        card_height_mm: card_height,
        area,
        band,
        columns: columns as u32,
        rows: rows as u32,
        overlap_mm: PRINT_OVERLAP_MM,
        alignment_marks,
        true_ruler_mm: 100.0 * factor,
        nominal_ruler_mm: 100.0 * k * factor,
        sheets,
    })
}
