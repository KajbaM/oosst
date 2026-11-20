//! The 10a0 centre and the group MPI of each shot (FR-MET-002, docs/11
//! §2.2, §2.3).

use crate::session::ShotKind;
use crate::settings::TenACenter;

/// One shot as the centre computation sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CenterShot {
    pub x_mm: f64,
    pub y_mm: f64,
    pub kind: ShotKind,
    /// The same value for each shot of one series (for `mpi_series`).
    pub series: u32,
    /// The shot counts in the statistics.
    pub valid: bool,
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

/// The mean of the valid shots that `take` accepts; (0, 0) when there are
/// none.
fn mpi(shots: &[CenterShot], take: impl Fn(usize, &CenterShot) -> bool) -> (f64, f64) {
    let (mut x, mut y, mut n) = (0.0, 0.0, 0_usize);
    for (index, shot) in shots.iter().enumerate() {
        if shot.valid && take(index, shot) {
            x += shot.x_mm;
            y += shot.y_mm;
            n += 1;
        }
    }
    if n == 0 {
        (0.0, 0.0)
    } else {
        (x / n as f64, y / n as f64)
    }
}

/// The centres of each shot of `shots` (in shot order) for `mode`. A shot
/// that is not valid gets the centres of its group without itself.
pub fn shot_centers(shots: &[CenterShot], mode: TenACenter) -> Vec<ShotCenters> {
    shots
        .iter()
        .enumerate()
        .map(|(own, shot)| {
            let same_group = |_: usize, other: &CenterShot| group(other.kind) == group(shot.kind);
            let group_mpi = mpi(shots, same_group);
            let ten_a = match mode {
                TenACenter::MpiSession | TenACenter::Aap => group_mpi,
                TenACenter::MpiSeries => mpi(shots, |i, other| {
                    same_group(i, other) && other.series == shot.series
                }),
                TenACenter::MpiCausal => mpi(shots, |i, other| same_group(i, other) && i < own),
            };
            ShotCenters {
                ten_a,
                mpi: group_mpi,
            }
        })
        .collect()
}
