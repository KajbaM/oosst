//! The operations of the writer thread.

use super::{
    annotations, archive, calibration, collected, correction, equipment, exclusion, kind, metadata,
    mode_presets, paired, recalibration, shooters, SaveRequest,
};
use serde_json::Value;
use std::time::Duration;
use tokio::sync::oneshot;

pub(super) enum Op {
    Save(Box<SaveRequest>),
    /// Checkpoint the WAL, close the connection and stop the writer thread
    /// (station shutdown, NFR-INST-002). The thread loop handles it.
    Close,
    /// Delete this session and everything stored for it (cancel, committed
    /// discard: docs/12 §2).
    Delete(String),
    /// Delete from History with an undo window (FR-REP-008).
    HistoryDelete {
        id: String,
        window: Duration,
    },
    /// Undo of a History delete in the window (FR-REP-008).
    HistoryRestore(String),
    /// Delete the sessions whose History undo window has expired.
    PurgeExpired,
    /// The recompute job of a stored session. Without a control time it is
    /// the automatic job for a session of another core version.
    Recompute {
        id: String,
        control_ms: Option<u32>,
    },
    /// The metrics of the shots `numbers` of a stored session, computed as
    /// the recompute job does, without a write (FR-MET-002, the live
    /// session after a correction, a promotion or a shot edit).
    ShotMetrics {
        id: String,
        numbers: Vec<usize>,
        control_ms: u32,
    },
    /// Shot correction of a stored session (FR-CAL-011).
    CorrectShot {
        id: String,
        correction: correction::ShotCorrection,
    },
    /// Change the shot delay of a stored session (FR-PAR-014).
    ShotDelay {
        id: String,
        delay_us: i64,
        fire_kind: Option<oosst_core::audio::FireKind>,
    },
    /// Exclude or include a shot of a stored session (FR-SES-005).
    ExcludeShot {
        id: String,
        request: exclusion::ShotExclusion,
    },
    /// Change the kind of a shot of a stored session (FR-SES-011).
    SetKind {
        id: String,
        request: kind::ShotKindChange,
    },
    /// Title, notes, tags, conditions and shooter of a stored session
    /// (FR-SES-008, FR-SES-013).
    Meta {
        id: String,
        update: metadata::MetaUpdate,
    },
    /// Add, edit or delete an annotation of a session (FR-COACH-005).
    Annotation {
        id: String,
        change: annotations::AnnotationChange,
    },
    /// Retroactive recalibration of a stored session (FR-CAL-014).
    Recalibrate {
        id: String,
        request: recalibration::Recalibration,
    },
    /// Store the shot fingerprints of an equipment profile (`None` = the
    /// default profile).
    Fingerprints(Option<String>, Value),
    /// Read the stored snapshot of a session.
    Snapshot(String),
    /// Create a shooter (`None`) or patch one (FR-PRO-001).
    Shooter(Option<String>, shooters::ShooterPatch),
    /// The shooter with this id. Create it with this name if there is none
    /// (FR-HUB-008).
    ShooterWithId {
        id: String,
        name: String,
    },
    /// The shooter with this name. Create it if there is none (FR-HUB-008).
    ShooterNamed(String),
    /// Create an equipment profile (`None`) or patch one (FR-PRO-002).
    Equipment(Option<String>, equipment::EquipmentPatch),
    /// Delete a shooter that nothing uses (FR-PRO-001).
    ShooterDelete(String),
    /// Delete an equipment profile that nothing uses (FR-PRO-002).
    EquipmentDelete(String),
    /// Get or create the calibration profile of an equipment and a target
    /// (FR-CAL-015).
    CalibrationProfile {
        equipment_id: String,
        target_id: String,
    },
    /// Append a calibration version (FR-CAL-015).
    CalibrationVersion(calibration::NewVersion),
    /// Store a new custom or imported preset (FR-MOD-005).
    PresetCreate(mode_presets::NewPreset),
    /// Replace a stored preset: id, name, document (FR-MOD-005).
    PresetUpdate(String, String, String),
    /// Delete a stored preset (FR-MOD-005).
    PresetDelete(String),
    /// Store a new custom target: id, name, document (FR-SCO-008).
    TargetCreate(String, String, String),
    /// Replace a custom target: id, name, document (FR-SCO-008).
    TargetUpdate(String, String, String),
    /// Delete a custom target (FR-SCO-008).
    TargetDelete(String),
    /// Import a checked session file: path, session id, conflict choice
    /// (FR-DATA-005).
    Import(std::path::PathBuf, String, archive::OnConflict),
    /// Restore a backup: library path, backup name (FR-SET-009).
    Restore(std::path::PathBuf, String),
    /// Delete every stored session: library path (FR-SET-009).
    DeleteSessions(std::path::PathBuf),
    /// Store a paired client (FR-NET-003).
    PairedClient(paired::NewClient),
    /// Set `last_seen_utc` of a paired client: id, time.
    PairedSeen(String, String),
    /// Delete a paired client (FR-NET-006).
    PairedDelete(String),
    /// Read the station id; store the candidate first if none exists
    /// (FR-NET-004).
    StationId(String),
    /// Store or delete (`None`) a row of the collection journal: station id,
    /// session id, entry (FR-HUB-007).
    Collected(String, String, Option<collected::Entry>),
    /// Store or delete (`None`) a selected sensor: device id, selection
    /// (FR-SEN-002).
    SelectSensor(String, Option<crate::sensors::Selection>),
    /// Store or delete (`None`) the imported comparison results (FR-REP-012).
    Comparisons(Option<oosst_core::comparison::ReferenceResults>),
    /// Panics in the writer thread (NFR-REL-017).
    #[cfg(test)]
    Panic,
}

pub(super) struct WriteRequest {
    pub(super) op: Op,
    pub(super) reply: oneshot::Sender<Result<Value, String>>,
}

/// The source of a History result for the counters.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Work {
    Save,
    Backup,
    /// Its caller gets the error, for example the refusal of a restore. It
    /// is counted, but it is not a problem of the storage.
    Other,
}

/// The op kinds of [`HistoryStats::write`], by the index of [`Op::kind`].
pub(super) const OP_KINDS: [&str; 8] = [
    "save",
    "save_light",
    "delete",
    "recompute",
    "restore",
    "import",
    "close",
    "other",
];

impl Op {
    pub(super) fn work(&self) -> Work {
        match self {
            Op::Save(_) => Work::Save,
            _ => Work::Other,
        }
    }

    /// True when an open History page of another client is old after this op
    /// (FR-HIST-001). The page reads the live session itself. The recompute
    /// job follows a read of the page, so it does not count.
    pub(super) fn changes_sessions(&self) -> bool {
        matches!(
            self,
            Op::Delete(_)
                | Op::HistoryDelete { .. }
                | Op::HistoryRestore(_)
                | Op::DeleteSessions(_)
                | Op::Import(..)
                | Op::CorrectShot { .. }
                | Op::ShotDelay { .. }
                | Op::ExcludeShot { .. }
                | Op::SetKind { .. }
                | Op::Recalibrate { .. }
                | Op::Meta { .. }
                | Op::Shooter(Some(_), _)
        )
    }

    /// The index of the kind of this op in [`OP_KINDS`] (diagnostics).
    pub(super) fn kind(&self) -> u8 {
        match self {
            Op::Save(request) if request.light.is_some() => 1,
            Op::Save(_) => 0,
            Op::Delete(_) | Op::HistoryDelete { .. } | Op::DeleteSessions(_) => 2,
            Op::Recompute { .. } => 3,
            Op::Restore(..) => 4,
            Op::Import(..) => 5,
            Op::Close => 6,
            _ => 7,
        }
    }
}
