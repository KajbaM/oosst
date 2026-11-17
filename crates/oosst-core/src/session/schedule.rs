//! Window schedules and cue timelines for one phase run (docs/12 §3.2, §3.3).
//!
//! Implements FR-MOD-003 (window types), FR-MOD-004 (cue scheduling as
//! emitted events, no audio) and FR-MOD-009 (implicit cues). All times are
//! phase-elapsed microseconds: the phase clock stops while the session is
//! paused with `pause_stops_timer` (docs/12 §2), so absolute times are only
//! known once the session runs.

use super::preset::{
    secs_to_us, DurationSpec, Phase, Signal, SignalAnchor, SignalType, Windows,
    DEFAULT_LOAD_TO_START_S,
};
use rand_chacha::ChaCha8Rng;
use rand_core::{RngCore, SeedableRng};
use serde::{Deserialize, Serialize};

/// One shooting window. For `series` and `final_series` a window is one
/// series; for `duel` each visible period is a window of capacity 1 and
/// `cycle` numbers it within its series (docs/12 §3.2, §4).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowSlot {
    /// 1-based series (= window) index; used as the shot's `series_index`.
    pub series_index: u32,
    /// 1-based visible cycle within a duel series; 1 for other window types.
    pub cycle: u32,
    pub series_start_us: i64,
    pub open_us: i64,
    pub close_us: i64,
    /// Shots admitted in this window; extra shots are out of window.
    pub capacity: u32,
}

/// The resolved window schedule of one phase run, with every random
/// duration drawn (docs/12 §3.2: "records it in the session").
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Schedule {
    pub slots: Vec<WindowSlot>,
    /// Phase-elapsed time at which the schedule completes (last window close).
    pub end_us: i64,
}

impl Schedule {
    /// Index of the window open at phase-elapsed `elapsed_us` (`[open, close)`).
    pub fn open_slot_at(&self, elapsed_us: i64) -> Option<usize> {
        self.slots
            .iter()
            .position(|s| s.open_us <= elapsed_us && elapsed_us < s.close_us)
    }

    /// Series that has started at `elapsed_us` (1 before the first series).
    pub fn series_at(&self, elapsed_us: i64) -> u32 {
        self.slots
            .iter()
            .filter(|s| s.series_start_us <= elapsed_us)
            .map(|s| s.series_index)
            .max()
            .unwrap_or(1)
    }

    /// Start of the next series after `elapsed_us`, if `elapsed_us` lies in a
    /// between-series gap (after the previous series' last window closed).
    pub fn next_series_start_in_gap(&self, elapsed_us: i64) -> Option<i64> {
        let next = self
            .slots
            .iter()
            .filter(|s| s.cycle == 1 && s.series_start_us > elapsed_us)
            .map(|s| s.series_start_us)
            .min()?;
        let previous_close = self
            .slots
            .iter()
            .filter(|s| s.series_start_us < next)
            .map(|s| s.close_us)
            .max()?;
        (elapsed_us >= previous_close).then_some(next)
    }
}

/// When a timeline item is due, in phase-elapsed time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Anchor {
    At(i64),
    /// Offset (≤ 0) from the phase end; resolved against the current limit
    /// so `timer.extend` moves countdown cues.
    BeforeEnd(i64),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TimelineEvent {
    Cue {
        signal_type: SignalType,
        value: String,
        implicit: bool,
    },
    SeriesStart {
        series_index: u32,
    },
    WindowOpen {
        slot: usize,
    },
    WindowClose {
        slot: usize,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TimelineItem {
    pub anchor: Anchor,
    pub event: TimelineEvent,
    pub done: bool,
}

impl TimelineItem {
    /// Due time for a phase whose end (if known) is `end_us`.
    pub fn due(&self, end_us: Option<i64>) -> Option<i64> {
        match self.anchor {
            Anchor::At(t) => Some(t),
            Anchor::BeforeEnd(offset) => end_us.map(|end| (end + offset).max(0)),
        }
    }
}

/// Deterministic draws for random durations: ChaCha8 seeded with the session
/// seed, one stream per plan step (A15, docs/14 §1). The timeline preview
/// (FR-MOD-005) uses the bounds instead: every random duration at its
/// minimum, or every random duration at its maximum.
pub(crate) struct Draws(Source);

enum Source {
    Seeded(Box<ChaCha8Rng>),
    Min,
    Max,
}

impl Draws {
    pub fn new(seed: u64, step: usize) -> Self {
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        rng.set_stream(step as u64);
        Self(Source::Seeded(Box::new(rng)))
    }

    /// Each random duration takes its minimum.
    pub fn min() -> Self {
        Self(Source::Min)
    }

    /// Each random duration takes its maximum.
    pub fn max() -> Self {
        Self(Source::Max)
    }

    /// Duration in µs; a missing duration is 0. Random ranges are uniform over
    /// whole microseconds, inclusive.
    fn draw(&mut self, spec: Option<&DurationSpec>) -> i64 {
        match spec {
            None => 0,
            Some(DurationSpec::Fixed(s)) => secs_to_us(*s),
            Some(DurationSpec::Random { random }) => {
                let lo = secs_to_us(random[0]);
                let hi = secs_to_us(random[1]).max(lo);
                match &mut self.0 {
                    Source::Seeded(rng) => {
                        let span = u128::from((hi - lo) as u64) + 1;
                        let pick = (u128::from(rng.next_u64()) * span) >> 64;
                        lo + pick as i64
                    }
                    Source::Min => lo,
                    Source::Max => hi,
                }
            }
        }
    }
}

/// The timeline of a target-swap step: voice `change_target` at the step
/// start (docs/12 §3.4).
pub(crate) fn target_swap_timeline() -> Vec<TimelineItem> {
    vec![TimelineItem {
        anchor: Anchor::At(0),
        event: TimelineEvent::Cue {
            signal_type: SignalType::Voice,
            value: "change_target".into(),
            implicit: true,
        },
        done: false,
    }]
}

struct Builder {
    slots: Vec<WindowSlot>,
    items: Vec<TimelineItem>,
}

impl Builder {
    fn cue(&mut self, at: i64, signal_type: SignalType, value: &str) {
        self.items.push(TimelineItem {
            anchor: Anchor::At(at),
            event: TimelineEvent::Cue {
                signal_type,
                value: value.to_owned(),
                implicit: true,
            },
            done: false,
        });
    }

    fn event(&mut self, at: i64, event: TimelineEvent) {
        self.items.push(TimelineItem {
            anchor: Anchor::At(at),
            event,
            done: false,
        });
    }

    fn series_start(&mut self, at: i64, series_index: u32) {
        self.event(at, TimelineEvent::SeriesStart { series_index });
    }

    fn window(&mut self, slot: WindowSlot) -> usize {
        let index = self.slots.len();
        self.event(slot.open_us, TimelineEvent::WindowOpen { slot: index });
        self.slots.push(slot);
        index
    }

    fn close(&mut self, index: usize) {
        let at = self.slots[index].close_us;
        self.event(at, TimelineEvent::WindowClose { slot: index });
    }
}

/// Builds the schedule (for windowed phases) and the cue/window timeline.
pub(crate) fn build(phase: &Phase, draws: &mut Draws) -> (Option<Schedule>, Vec<TimelineItem>) {
    let mut b = Builder {
        slots: Vec::new(),
        items: Vec::new(),
    };
    let mut t = 0_i64;
    match &phase.windows {
        None => {}
        Some(Windows::Series(w)) => {
            for k in 1..=w.count {
                let start = t;
                let ready = draws.draw(w.ready_s.as_ref());
                let attention = draws.draw(w.attention_delay_s.as_ref());
                let open_len = draws.draw(Some(&w.open_s));
                b.series_start(start, k);
                b.cue(start, SignalType::Voice, "ready");
                b.cue(start + ready, SignalType::Voice, "attention");
                let open = start + ready + attention;
                let slot = b.window(WindowSlot {
                    series_index: k,
                    cycle: 1,
                    series_start_us: start,
                    open_us: open,
                    close_us: open + open_len,
                    capacity: w.shots,
                });
                b.cue(open, SignalType::Light, "green");
                b.cue(open, SignalType::Beep, "short");
                b.close(slot);
                b.cue(open + open_len, SignalType::Light, "red");
                t = open + open_len;
                if k < w.count {
                    t += draws.draw(w.between_s.as_ref());
                }
            }
        }
        Some(Windows::Duel(w)) => {
            let hidden = secs_to_us(w.hidden_s);
            let visible = secs_to_us(w.visible_s);
            for k in 1..=w.series {
                let start = t;
                let ready = draws.draw(w.ready_s.as_ref());
                let attention = draws.draw(w.attention_delay_s.as_ref());
                b.series_start(start, k);
                b.cue(start, SignalType::Voice, "ready");
                b.cue(start + ready, SignalType::Voice, "attention");
                let mut c = start + ready + attention;
                for cycle in 1..=w.shots_per_series {
                    b.cue(c, SignalType::Light, "red");
                    let open = c + hidden;
                    let slot = b.window(WindowSlot {
                        series_index: k,
                        cycle,
                        series_start_us: start,
                        open_us: open,
                        close_us: open + visible,
                        capacity: 1,
                    });
                    b.cue(open, SignalType::Light, "green");
                    b.close(slot);
                    c = open + visible;
                }
                // The target turns away after the last visible period.
                b.cue(c, SignalType::Light, "red");
                t = c;
                if k < w.series {
                    t += draws.draw(w.between_series_s.as_ref());
                }
            }
        }
        Some(Windows::FinalSeries(w)) => {
            let load = secs_to_us(w.load_to_start_s.unwrap_or(DEFAULT_LOAD_TO_START_S));
            let between = secs_to_us(w.between_s.unwrap_or(0.0));
            let last = w.stages.len();
            for (i, stage) in w.stages.iter().enumerate() {
                let k = i as u32 + 1;
                let start = t;
                b.series_start(start, k);
                b.cue(start, SignalType::Voice, "load");
                let open = start + load;
                let close = open + secs_to_us(stage.time_s);
                let slot = b.window(WindowSlot {
                    series_index: k,
                    cycle: 1,
                    series_start_us: start,
                    open_us: open,
                    close_us: close,
                    capacity: stage.shots,
                });
                b.cue(open, SignalType::Voice, "start");
                b.close(slot);
                b.cue(close, SignalType::Voice, "stop");
                t = close;
                if i + 1 < last {
                    t += between;
                }
            }
        }
    }
    let schedule = phase.windows.as_ref().map(|_| Schedule {
        slots: b.slots.clone(),
        end_us: t,
    });
    let fixed_end = schedule.as_ref().map(|s| s.end_us);
    for signal in &phase.signals {
        add_preset_signal(&mut b, signal, fixed_end);
    }
    (schedule, b.items)
}

fn add_preset_signal(b: &mut Builder, signal: &Signal, fixed_end: Option<i64>) {
    let offset = secs_to_us(signal.offset_s);
    let anchors: Vec<Anchor> = match signal.at {
        SignalAnchor::PhaseStart => vec![Anchor::At(offset.max(0))],
        SignalAnchor::PhaseEnd => match fixed_end {
            Some(end) => vec![Anchor::At((end + offset).max(0))],
            None => vec![Anchor::BeforeEnd(offset)],
        },
        SignalAnchor::WindowOpen | SignalAnchor::WindowClose | SignalAnchor::SeriesStart => b
            .slots
            .iter()
            .filter(|s| signal.at != SignalAnchor::SeriesStart || s.cycle == 1)
            .map(|s| {
                let at = match signal.at {
                    SignalAnchor::WindowOpen => s.open_us,
                    SignalAnchor::WindowClose => s.close_us,
                    _ => s.series_start_us,
                };
                Anchor::At((at + offset).max(0))
            })
            .collect(),
    };
    for anchor in anchors {
        b.items.push(TimelineItem {
            anchor,
            event: TimelineEvent::Cue {
                signal_type: signal.signal_type,
                value: signal.value.clone(),
                implicit: false,
            },
            done: false,
        });
    }
}
