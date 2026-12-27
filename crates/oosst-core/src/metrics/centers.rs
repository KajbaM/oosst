//! The 10a0 centre and the group MPI of each shot (FR-MET-002, docs/11
//! §2.2, §2.3).

use super::MetricParams;
use crate::session::ShotKind;
use crate::settings::{DaMode, TenACenter};
use serde::Deserialize;
use std::collections::BTreeMap;

/// One shot as the centre computation sees it.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct CenterShot {
    pub x_mm: f64,
    pub y_mm: f64,
    #[serde(default = "practice")]
    pub kind: ShotKind,
    /// The same value for each shot of one series (for `mpi_series`).
    #[serde(default)]
    pub series: u32,
    /// The shot counts in the statistics.
    #[serde(default = "counts")]
    pub valid: bool,
}

/// A shot without a kind is a practice shot.
fn practice() -> ShotKind {
    ShotKind::Practice
}

/// A list of shots has the shots that count, if it does not say more.
fn counts() -> bool {
    true
}

/// The centres that the analyzers of one shot read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShotCenters {
    /// The absolute-ten centre for 10a0 and 10a5. With `ten_a_center` =
    /// `aap`, the analyzers use the shot's AAP instead.
    pub ten_a: (f64, f64),
    /// The MPI of the shot's kind group (for `da_mode` = `mpi_to_shot`).
    pub mpi: (f64, f64),
}

impl ShotCenters {
    /// The part of the centres that the centre analyzers read with
    /// `params`; the other part is 0. `ten_a` is not read with
    /// `ten_a_center` = `aap` (the analyzers use the AAP), and `mpi` is read
    /// only with `da_mode` = `mpi_to_shot` (docs/11 §2.2, §2.3). Two equal
    /// results give equal centre metrics, so the live patch can skip a shot
    /// (NFR-REL-002, OpenSpec change `shot-work-flat` design D2).
    pub fn read_by(self, params: &MetricParams) -> Self {
        Self {
            ten_a: if params.ten_a_center == TenACenter::Aap {
                (0.0, 0.0)
            } else {
                self.ten_a
            },
            mpi: if params.da_mode == DaMode::MpiToShot {
                self.mpi
            } else {
                (0.0, 0.0)
            },
        }
    }
}

/// Both centres are the same point.
impl From<(f64, f64)> for ShotCenters {
    fn from(center: (f64, f64)) -> Self {
        Self {
            ten_a: center,
            mpi: center,
        }
    }
}

/// The kind groups of docs/11 §2.2.
fn group(kind: ShotKind) -> u8 {
    match kind {
        ShotKind::Match | ShotKind::Practice => 0,
        ShotKind::Sighter => 1,
        ShotKind::Calibration => 2,
    }
}

/// The running sum of the valid shots of one set.
#[derive(Clone, Copy, Default)]
struct Sum {
    x: f64,
    y: f64,
    n: usize,
}

impl Sum {
    fn add(&mut self, shot: &CenterShot) {
        if shot.valid {
            self.x += shot.x_mm;
            self.y += shot.y_mm;
            self.n += 1;
        }
    }

    /// The mean; (0, 0) when the set has no valid shot.
    fn mean(self) -> (f64, f64) {
        if self.n == 0 {
            (0.0, 0.0)
        } else {
            (self.x / self.n as f64, self.y / self.n as f64)
        }
    }
}

/// The session MPI of the kind group of `kind` (docs/11 §2.2); (0, 0) when
/// the group has no valid shot. The live 10a0 of a hold uses it: a hold has
/// the kind of the next shot, but it is not a shot yet.
pub fn kind_center(shots: &[CenterShot], kind: ShotKind) -> (f64, f64) {
    let mut sum = Sum::default();
    for shot in shots.iter().filter(|shot| group(shot.kind) == group(kind)) {
        sum.add(shot);
    }
    sum.mean()
}

/// The centres of each shot of `shots` (in shot order) for `mode`. A shot
/// that is not valid gets the centres of its group without itself.
///
/// The work is linear in the shot count: the live session computes the
/// centres again after each shot (NFR-REL-002). Each sum adds its shots in
/// shot order, so the result is the same, bit for bit, as a mean over the
/// shot list for each shot.
pub fn shot_centers(shots: &[CenterShot], mode: TenACenter) -> Vec<ShotCenters> {
    let mut groups = [Sum::default(); 3];
    let mut series: BTreeMap<(u8, u32), Sum> = BTreeMap::new();
    for shot in shots {
        let key = group(shot.kind);
        groups[usize::from(key)].add(shot);
        if mode == TenACenter::MpiSeries {
            series.entry((key, shot.series)).or_default().add(shot);
        }
    }
    // MpiCausal: the shots of the group before this shot.
    let mut before = [Sum::default(); 3];
    shots
        .iter()
        .map(|shot| {
            let key = group(shot.kind);
            let group_mpi = groups[usize::from(key)].mean();
            let ten_a = match mode {
                TenACenter::MpiSession | TenACenter::Aap => group_mpi,
                TenACenter::MpiSeries => series
                    .get(&(key, shot.series))
                    .copied()
                    .unwrap_or_default()
                    .mean(),
                TenACenter::MpiCausal => before[usize::from(key)].mean(),
            };
            before[usize::from(key)].add(shot);
            ShotCenters {
                ten_a,
                mpi: group_mpi,
            }
        })
        .collect()
}
