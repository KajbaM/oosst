//! Tools view settings (FR-TOOL-002/003/004/008, docs/13 §9, appendix A). They
//! are the inputs of the tools, kept per client.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The inputs of the Reduced distance and Lens tools.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(extend("x-scope" = "client", "x-apply" = "live"))]
pub struct ToolsSettings {
    /// A discipline id of `data/disciplines.json`.
    #[schemars(length(min = 1, max = 64), extend("x-oosst-level" = "basic", "x-format" = "id"))]
    pub discipline: String,
    /// Practice distance from the muzzle to the target face, m. It must
    /// also be at most the nominal distance of the discipline.
    #[schemars(range(min = 1.0, max = 50.0), extend("x-oosst-level" = "basic"))]
    pub practice_distance_m: f64,
    /// Horizontal distance from the eye to the muzzle, m (docs/10 §7).
    #[schemars(range(min = 0.0, max = 2.0))]
    pub eye_offset_m: f64,
    /// Eye height of the shooter in the shooting position, m.
    #[schemars(range(min = 0.2, max = 2.2), extend("x-oosst-level" = "basic"))]
    pub eye_height_m: f64,
    pub lens: ToolsLensSettings,
    pub sight: ToolsSightSettings,
    pub print: ToolsPrintSettings,
}

impl Default for ToolsSettings {
    fn default() -> Self {
        Self {
            discipline: "10m_air_pistol".into(),
            practice_distance_m: 5.0,
            eye_offset_m: 0.7,
            eye_height_m: 1.6,
            lens: ToolsLensSettings::default(),
            sight: ToolsSightSettings::default(),
            print: ToolsPrintSettings::default(),
        }
    }
}

/// The camera inputs of the lens calculator (FR-TOOL-004).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct ToolsLensSettings {
    /// Pixel pitch, µm. The start value is `lens.pixel_pitch_mm` when the
    /// equipment profile has it.
    #[schemars(range(min = 0.5, max = 20.0))]
    pub pixel_pitch_um: f64,
    /// Wanted black diameter in the image, px.
    #[schemars(range(min = 20, max = 600))]
    pub black_px: u32,
}

impl Default for ToolsLensSettings {
    fn default() -> Self {
        Self {
            pixel_pitch_um: 3.0,
            black_px: 100,
        }
    }
}

/// The sight of the gun for the sight adjustment (FR-TOOL-008).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct ToolsSightSettings {
    /// How far one click moves the impact at `click_distance_m`, mm. The
    /// manual of the gun gives it.
    #[schemars(range(min = 0.01, max = 100.0), extend("x-oosst-level" = "basic"))]
    pub click_mm: f64,
    /// The distance of `click_mm`, m.
    #[schemars(range(min = 1.0, max = 300.0), extend("x-oosst-level" = "basic"))]
    pub click_distance_m: f64,
}

impl Default for ToolsSightSettings {
    fn default() -> Self {
        Self {
            click_mm: 1.0,
            click_distance_m: 10.0,
        }
    }
}

/// The target print style (FR-PAR-010).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PrintStyleSetting {
    // One solid black disc, nothing inside it.
    #[default]
    PlainBlack,
    // The full official target.
    Full,
}

/// The paper of the target print tool.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PrintPaperSetting {
    #[default]
    A4,
    A3,
    Letter,
    Custom,
}

/// One card, or as many copies as fit one sheet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PrintCopiesSetting {
    #[default]
    One,
    Fill,
}

/// Where the print scale k comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PrintScaleSource {
    // The discipline, D and e of the Reduced distance tool.
    #[default]
    Distance,
    // `manual_k`.
    Manual,
}

/// The inputs of the target print tool (FR-TOOL-001, docs/13 §9).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct ToolsPrintSettings {
    pub style: PrintStyleSetting,
    /// Ring lines outside the black in the plain style.
    pub outer_rings: bool,
    #[schemars(extend("x-oosst-level" = "basic"))]
    pub paper: PrintPaperSetting,
    #[schemars(range(min = 100.0, max = 1000.0))]
    pub custom_width_mm: f64,
    #[schemars(range(min = 100.0, max = 1500.0))]
    pub custom_height_mm: f64,
    #[schemars(extend("x-oosst-level" = "basic"))]
    pub copies: PrintCopiesSetting,
    /// The measured length of the true 100 mm ruler; the printer
    /// correction is 100 / value.
    #[schemars(range(min = 90.0, max = 110.0))]
    pub ruler_measured_mm: f64,
    pub scale_source: PrintScaleSource,
    #[schemars(range(min = 0.02, max = 1.0))]
    pub manual_k: f64,
}

impl Default for ToolsPrintSettings {
    fn default() -> Self {
        Self {
            style: PrintStyleSetting::PlainBlack,
            outer_rings: true,
            paper: PrintPaperSetting::A4,
            custom_width_mm: 210.0,
            custom_height_mm: 297.0,
            copies: PrintCopiesSetting::One,
            ruler_measured_mm: 100.0,
            scale_source: PrintScaleSource::Distance,
            manual_k: 0.5,
        }
    }
}
