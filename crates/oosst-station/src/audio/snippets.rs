//! The sound snippets of the candidates (FR-SHOT-009, docs/09 §8).

use super::AudioService;
use oosst_core::settings::SaveSnippets;
use std::sync::atomic::Ordering;
use std::sync::Arc;

/// A finished snippet from the worker (docs/09 §8).
pub(super) struct SnippetData {
    pub(super) id: u64,
    pub(super) rate: u32,
    pub(super) pcm: Vec<i16>,
}

/// In-memory snippet ring entry, kept until persistence exists (FR-SHOT-009).
pub(super) struct StoredSnippet {
    pub(super) id: u64,
    pub(super) rate: u32,
    pub(super) pcm: Arc<Vec<i16>>,
    pub(super) accepted: Option<bool>,
}

/// Snippets kept in memory (≈ 1.8 MB at 48 kHz).
pub(super) const SNIPPET_RING: usize = 32;

/// Snippets waiting for the session actor to store them (FR-SHOT-009).
pub(super) const SNIPPET_OUTBOX: usize = 64;

/// A kept snippet: candidate id, sample rate, PCM16 samples.
pub type SnippetPcm = (u64, u32, Arc<Vec<i16>>);

/// Decided events remembered for snippets that complete later.
pub(super) const DECIDED_MEMORY: usize = 64;

/// 16-bit PCM mono WAV (RIFF) bytes.
pub fn wav_pcm16(rate: u32, pcm: &[i16]) -> Vec<u8> {
    let data_len = (pcm.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + pcm.len() * 2);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16_u32.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 2).to_le_bytes());
    out.extend_from_slice(&2_u16.to_le_bytes());
    out.extend_from_slice(&16_u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for sample in pcm {
        out.extend_from_slice(&sample.to_le_bytes());
    }
    out
}

impl AudioService {
    pub(super) fn mark_decided(&self, id: u64, accepted: bool) {
        self.collect_snippets();
        let policy = self.settings().audio.save_snippets;
        {
            let mut snippets = self
                .snippets
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if !accepted && policy == SaveSnippets::Accepted {
                snippets.retain(|snippet| snippet.id != id);
            } else if let Some(snippet) = snippets.iter_mut().find(|snippet| snippet.id == id) {
                snippet.accepted = Some(accepted);
            }
        }
        let mut decided = self
            .decided
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        decided.push_back((id, accepted));
        while decided.len() > DECIDED_MEMORY {
            decided.pop_front();
        }
    }

    /// Moves finished snippets from the worker into the bounded ring.
    pub fn collect_snippets(&self) {
        let policy = self.settings().audio.save_snippets;
        while let Some(data) = self.snippets_in.pop() {
            let accepted = self
                .decided
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .iter()
                .rev()
                .find(|(id, _)| *id == data.id)
                .map(|(_, accepted)| *accepted);
            let keep = match policy {
                SaveSnippets::Off => false,
                SaveSnippets::Accepted => accepted != Some(false),
                SaveSnippets::AcceptedAndRejected => true,
            };
            if !keep {
                continue;
            }
            let mut snippets = self
                .snippets
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if snippets.len() == SNIPPET_RING {
                snippets.pop_front();
                self.snippets_evicted.fetch_add(1, Ordering::Relaxed);
            }
            let pcm = Arc::new(data.pcm);
            snippets.push_back(StoredSnippet {
                id: data.id,
                rate: data.rate,
                pcm: Arc::clone(&pcm),
                accepted,
            });
            let mut outbox = self
                .snippet_outbox
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if outbox.len() == SNIPPET_OUTBOX {
                outbox.pop_front();
                self.snippet_outbox_dropped.fetch_add(1, Ordering::Relaxed);
            }
            outbox.push_back((data.id, data.rate, pcm));
        }
    }

    /// Snippets kept since the last call, for the session store
    /// (id, sample rate, PCM16).
    pub fn take_snippets(&self) -> Vec<SnippetPcm> {
        self.collect_snippets();
        self.snippet_outbox
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .drain(..)
            .collect()
    }

    #[cfg(test)]
    pub fn has_snippet(&self, id: u64) -> bool {
        self.collect_snippets();
        self.snippets
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .any(|snippet| snippet.id == id)
    }

    /// The candidate's snippet as a 16-bit mono WAV file.
    pub fn snippet_wav(&self, id: u64) -> Option<Vec<u8>> {
        self.collect_snippets();
        let snippets = self
            .snippets
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let snippet = snippets.iter().find(|snippet| snippet.id == id)?;
        Some(wav_pcm16(snippet.rate, &snippet.pcm))
    }

    #[cfg(test)]
    pub(super) fn push_snippet(&self, id: u64, pcm: Vec<i16>) {
        assert!(self
            .snippets_in
            .push(SnippetData {
                id,
                rate: 48_000,
                pcm
            })
            .is_ok());
    }
}
