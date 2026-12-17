//! Live or dry label of each sound candidate (FR-SHOT-015, docs/09 §5.1b).
//!
//! The core labels each candidate with a fire kind, `live` or `dry`, from
//! its features and the fingerprints of the current equipment profile:
//!
//! 1. No fingerprint: the label is `shot.untaught_fire_kind`.
//! 2. One fingerprint of fire kind K: K when its similarity is at least
//!    `audio.fingerprint_min`, else the other fire kind.
//! 3. Two fingerprints: the fire kind with the higher similarity. A tie
//!    gives `dry`.
//!
//! The similarity is the formula of docs/09 §5.1 ([`Fingerprint::similarity`]).
//! The rule has no state and no randomness (A1, A15), so the live decision
//! and the what-if replay give the same label for the same fingerprints.
//!
//! A dry shot has the fire mode `dry`. A live shot has the fire mode of
//! the gun type of the equipment profile ([`GunType::live_fire_mode`]), or
//! `air` without a profile (docs/21 Q-SHOT-10).

use super::features::Features;
use super::fingerprint::Fingerprint;
use super::gates::FireMode;
pub use crate::settings::FireKind;
use crate::settings::Settings;
use serde::{Deserialize, Serialize};

/// The fingerprints of the current equipment profile, one for each fire
/// kind (FR-SHOT-005).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TaughtFingerprints<'a> {
    pub dry: Option<&'a Fingerprint>,
    pub live: Option<&'a Fingerprint>,
}

impl<'a> TaughtFingerprints<'a> {
    /// The fingerprint of `kind`.
    pub fn get(&self, kind: FireKind) -> Option<&'a Fingerprint> {
        match kind {
            FireKind::Dry => self.dry,
            FireKind::Live => self.live,
        }
    }

    /// True when no fire kind has a fingerprint.
    pub fn is_empty(&self) -> bool {
        self.dry.is_none() && self.live.is_none()
    }
}

/// The result of [`classify`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Label {
    /// The fire kind of the candidate.
    pub kind: FireKind,
    /// Similarity to the dry fingerprint, when it exists.
    pub similarity_dry: Option<f64>,
    /// Similarity to the live fingerprint, when it exists.
    pub similarity_live: Option<f64>,
}

impl Label {
    /// The similarity to the fingerprint of `kind`, when it exists.
    pub fn similarity(&self, kind: FireKind) -> Option<f64> {
        match kind {
            FireKind::Dry => self.similarity_dry,
            FireKind::Live => self.similarity_live,
        }
    }

    /// The higher similarity of the taught fire kinds (G6), or `None`
    /// without a fingerprint.
    pub fn best_similarity(&self) -> Option<f64> {
        match (self.similarity_dry, self.similarity_live) {
            (Some(dry), Some(live)) => Some(if live > dry { live } else { dry }),
            (dry, live) => dry.or(live),
        }
    }

    /// The fire mode of the shot: `dry` for a dry label, else
    /// `live_fire_mode` (the fire mode of the equipment profile).
    pub fn fire_mode(&self, live_fire_mode: FireMode) -> FireMode {
        self.kind.fire_mode(live_fire_mode)
    }
}

/// Labels a candidate `live` or `dry` (FR-SHOT-015). `untaught` is
/// `shot.untaught_fire_kind`; `fingerprint_min` is `audio.fingerprint_min`.
pub fn classify(
    features: &Features,
    fingerprints: TaughtFingerprints<'_>,
    fingerprint_min: f64,
    untaught: FireKind,
) -> Label {
    let similarity_dry = fingerprints.dry.map(|print| print.similarity(features));
    let similarity_live = fingerprints.live.map(|print| print.similarity(features));
    let kind = match (similarity_dry, similarity_live) {
        (None, None) => untaught,
        (Some(dry), None) => {
            if dry >= fingerprint_min {
                FireKind::Dry
            } else {
                FireKind::Live
            }
        }
        (None, Some(live)) => {
            if live >= fingerprint_min {
                FireKind::Live
            } else {
                FireKind::Dry
            }
        }
        // A tie (and a NaN) gives dry.
        (Some(dry), Some(live)) => {
            if live > dry {
                FireKind::Live
            } else {
                FireKind::Dry
            }
        }
    };
    Label {
        kind,
        similarity_dry,
        similarity_live,
    }
}

/// [`classify`] with `audio.fingerprint_min` and `shot.untaught_fire_kind`
/// of `settings`. The live decision and the what-if replay use it.
pub fn classify_candidate(
    settings: &Settings,
    features: &Features,
    fingerprints: TaughtFingerprints<'_>,
) -> Label {
    classify(
        features,
        fingerprints,
        settings.audio.fingerprint_min,
        settings.shot.untaught_fire_kind,
    )
}

impl FireKind {
    /// The fire mode of a shot of this fire kind: `dry` for a dry shot,
    /// else `live_fire_mode` (the fire mode of the equipment profile).
    pub fn fire_mode(self, live_fire_mode: FireMode) -> FireMode {
        match self {
            FireKind::Dry => FireMode::Dry,
            FireKind::Live => live_fire_mode,
        }
    }
}

impl FireMode {
    /// The fire kind of a shot of this fire mode: `dry` for `dry`, else
    /// `live`.
    pub fn fire_kind(self) -> FireKind {
        match self {
            FireMode::Dry => FireKind::Dry,
            FireMode::Air | FireMode::Cartridge => FireKind::Live,
        }
    }
}

/// Fire mode of a session (docs/16 `session.fire_mode`, FR-SHOT-015): the
/// fire mode of its shots when all shots have the same one, else `mixed`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionFireMode {
    Dry,
    Air,
    Cartridge,
    Mixed,
}

impl SessionFireMode {
    pub fn as_str(self) -> &'static str {
        match self {
            SessionFireMode::Dry => "dry",
            SessionFireMode::Air => "air",
            SessionFireMode::Cartridge => "cartridge",
            SessionFireMode::Mixed => "mixed",
        }
    }

    /// The session fire mode of the fire modes of its accepted shots:
    /// one value when all shots have it, `mixed` when they differ, `None`
    /// without a shot.
    pub fn of_shots(modes: impl IntoIterator<Item = FireMode>) -> Option<Self> {
        let mut modes = modes.into_iter();
        let first = modes.next()?;
        Some(if modes.all(|mode| mode == first) {
            Self::from(first)
        } else {
            SessionFireMode::Mixed
        })
    }

    /// The fire mode of all shots, or `None` for `mixed`.
    pub fn single(self) -> Option<FireMode> {
        match self {
            SessionFireMode::Dry => Some(FireMode::Dry),
            SessionFireMode::Air => Some(FireMode::Air),
            SessionFireMode::Cartridge => Some(FireMode::Cartridge),
            SessionFireMode::Mixed => None,
        }
    }
}

impl From<FireMode> for SessionFireMode {
    fn from(mode: FireMode) -> Self {
        match mode {
            FireMode::Dry => SessionFireMode::Dry,
            FireMode::Air => SessionFireMode::Air,
            FireMode::Cartridge => SessionFireMode::Cartridge,
        }
    }
}

/// Gun type of an equipment profile (docs/16 §4.1 `gun_type`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum GunType {
    #[serde(rename = "air_pistol")]
    AirPistol,
    #[serde(rename = "air_rifle")]
    AirRifle,
    #[serde(rename = "pistol_22")]
    Pistol22,
    #[serde(rename = "rifle_22")]
    Rifle22,
    #[serde(rename = "pistol_cf")]
    PistolCf,
    #[serde(rename = "other")]
    Other,
}

impl GunType {
    /// Each gun type, in the order of docs/16 §4.1.
    pub const ALL: [GunType; 6] = [
        GunType::AirPistol,
        GunType::AirRifle,
        GunType::Pistol22,
        GunType::Rifle22,
        GunType::PistolCf,
        GunType::Other,
    ];

    /// The stored value of each gun type, in the order of [`Self::ALL`].
    pub const NAMES: [&'static str; 6] = [
        "air_pistol",
        "air_rifle",
        "pistol_22",
        "rifle_22",
        "pistol_cf",
        "other",
    ];

    pub fn as_str(self) -> &'static str {
        // The variants are in the order of `NAMES`.
        Self::NAMES[self as usize]
    }

    /// The gun type of a stored value, or `None` for an unknown value.
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|gun| gun.as_str() == value)
    }

    /// The fire mode of a live shot with this gun type (docs/21
    /// Q-SHOT-10): `air` for the air guns and `other`, `cartridge` for the
    /// .22 and centre-fire guns.
    pub fn live_fire_mode(self) -> FireMode {
        match self {
            GunType::AirPistol | GunType::AirRifle | GunType::Other => FireMode::Air,
            GunType::Pistol22 | GunType::Rifle22 | GunType::PistolCf => FireMode::Cartridge,
        }
    }

    /// The fire mode of a live shot with the gun type of the equipment
    /// profile, or `air` without a profile.
    pub fn live_fire_mode_of(gun_type: Option<GunType>) -> FireMode {
        gun_type.map_or(FireMode::Air, GunType::live_fire_mode)
    }
}
