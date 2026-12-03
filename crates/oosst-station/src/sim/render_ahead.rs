//! Render-ahead workers of the simulated camera (FR-CAP-011,
//! `replay-determinism` design D8).
//!
//! One thread needs about 6.7 ms to render and encode a 640×480 frame, so
//! a sensor that renders each frame at its time cannot keep 250 fps, and
//! on a busy machine it skips frames also at 100 fps. A real camera does
//! not use the host CPU to make a frame. [`RenderAhead`] renders the frames
//! of the next indices on 2 to 4 worker threads into an ordered buffer.
//! The sensor thread keeps its clock, its faults and its skip rule; it only
//! takes the bytes of its index from the buffer.
//!
//! A frame is a pure function of the trajectory, the frame time and the
//! index (A15). The buffer belongs to one trajectory version and one index
//! step. A new version, a new step or an index outside the buffer clears
//! it, and a worker result for a cleared buffer is discarded.

use std::collections::BTreeMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

/// Renders and encodes the frame of one scenario index.
pub(super) type RenderFn = dyn Fn(u64) -> Result<Vec<u8>, String> + Send + Sync;

/// The worker count: half of the available threads, 2 to 4.
pub(super) fn worker_count() -> usize {
    std::thread::available_parallelism()
        .map_or(2, |threads| threads.get() / 2)
        .clamp(2, 4)
}

/// The frames that the workers render ahead of the sensor.
pub(super) fn depth_for(workers: usize) -> usize {
    2 * workers + 2
}

enum Slot {
    Pending,
    Rendering,
    Done(Result<Vec<u8>, String>),
}

#[derive(Default)]
struct State {
    /// The trajectory version and the index step of the buffer.
    key: Option<(u64, u64)>,
    /// Changes when the buffer is cleared.
    generation: u64,
    renderer: Option<Arc<RenderFn>>,
    /// The next index to put into the buffer.
    next_index: u64,
    slots: BTreeMap<u64, Slot>,
    stop: bool,
}

struct Shared {
    state: Mutex<State>,
    /// A slot is pending, or the workers must stop.
    work: Condvar,
    /// A slot is done.
    done: Condvar,
    depth: usize,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The render workers of one open simulated camera.
pub(super) struct RenderAhead {
    shared: Arc<Shared>,
    workers: Vec<std::thread::JoinHandle<()>>,
}

impl RenderAhead {
    /// Starts `workers` threads that keep `depth` frames ahead.
    pub(super) fn new(workers: usize, depth: usize) -> Result<Self, String> {
        let shared = Arc::new(Shared {
            state: Mutex::new(State::default()),
            work: Condvar::new(),
            done: Condvar::new(),
            depth: depth.max(1),
        });
        let mut ahead = Self {
            shared,
            workers: Vec::new(),
        };
        for worker in 0..workers.max(1) {
            let shared = Arc::clone(&ahead.shared);
            let handle = std::thread::Builder::new()
                .name(format!("sim-render-{worker}"))
                .spawn(move || run_worker(&shared))
                .map_err(|error| format!("Could not start a simulated camera worker: {error}"))?;
            ahead.workers.push(handle);
        }
        Ok(ahead)
    }

    /// The bytes of frame `index`. `version` is the trajectory version and
    /// `step` the index step of the sensor. When the buffer has another
    /// version or step, or does not hold `index`, it starts again at
    /// `index` with the renderer that `renderer` gives. Waits while a
    /// worker renders the frame.
    pub(super) fn take(
        &self,
        index: u64,
        step: u64,
        version: u64,
        renderer: impl FnOnce() -> Arc<RenderFn>,
    ) -> Result<Vec<u8>, String> {
        let step = step.max(1);
        let mut state = self.shared.lock();
        if state.key != Some((version, step)) || !state.slots.contains_key(&index) {
            state.generation = state.generation.wrapping_add(1);
            state.key = Some((version, step));
            state.renderer = Some(renderer());
            state.slots.clear();
            state.next_index = index;
        }
        // The sensor does not take the frames that it skipped or dropped.
        state.slots.retain(|&slot, _| slot >= index);
        self.fill(&mut state, step);
        loop {
            if matches!(state.slots.get(&index), Some(Slot::Done(_))) {
                let Some(Slot::Done(result)) = state.slots.remove(&index) else {
                    unreachable!("the slot was done under the same lock");
                };
                self.fill(&mut state, step);
                return result;
            }
            if state.stop {
                return Err("Simulated camera closed".to_owned());
            }
            state = self
                .shared
                .done
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Puts the next indices into the buffer up to its depth.
    fn fill(&self, state: &mut State, step: u64) {
        let mut added = false;
        while state.slots.len() < self.shared.depth {
            let next = state.next_index;
            state.slots.insert(next, Slot::Pending);
            state.next_index = next.saturating_add(step);
            added = true;
        }
        if added {
            self.shared.work.notify_all();
        }
    }
}

fn run_worker(shared: &Shared) {
    loop {
        let (index, generation, renderer) = {
            let mut state = shared.lock();
            loop {
                if state.stop {
                    return;
                }
                let fields = &mut *state;
                let pending = fields
                    .slots
                    .iter_mut()
                    .find(|(_, slot)| matches!(slot, Slot::Pending));
                if let (Some((&index, slot)), Some(renderer)) = (pending, fields.renderer.clone()) {
                    *slot = Slot::Rendering;
                    break (index, fields.generation, renderer);
                }
                state = shared
                    .work
                    .wait(state)
                    .unwrap_or_else(PoisonError::into_inner);
            }
        };
        let result = renderer(index);
        let mut state = shared.lock();
        if state.generation == generation {
            if let Some(slot) = state.slots.get_mut(&index) {
                *slot = Slot::Done(result);
            }
        }
        drop(state);
        shared.done.notify_all();
    }
}

impl Drop for RenderAhead {
    fn drop(&mut self) {
        self.shared.lock().stop = true;
        self.shared.work.notify_all();
        self.shared.done.notify_all();
        for worker in self.workers.drain(..) {
            if worker.join().is_err() {
                tracing::warn!("A simulated camera worker stopped with a panic");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    fn direct(version: u64) -> Arc<RenderFn> {
        Arc::new(move |index| Ok(vec![version as u8, index as u8, (index >> 8) as u8]))
    }

    #[test]
    fn fr_cap_011_render_ahead_gives_each_index_in_order_with_the_bytes_of_a_direct_render() {
        let ahead = RenderAhead::new(3, 8).expect("workers");
        for index in (0..200).step_by(2) {
            let bytes = ahead.take(index, 2, 1, || direct(1)).expect("frame");
            assert_eq!(bytes, direct(1)(index).expect("direct"), "index {index}");
        }
        // A skip to an index outside the buffer starts it again there.
        for index in [1000, 1002, 1004] {
            let bytes = ahead.take(index, 2, 1, || direct(1)).expect("frame");
            assert_eq!(bytes, direct(1)(index).expect("direct"));
        }
    }

    #[test]
    fn fr_cap_011_render_ahead_renders_on_more_than_one_worker_at_the_same_time() {
        let running = Arc::new(AtomicUsize::new(0));
        let most = Arc::new(AtomicUsize::new(0));
        let renderer: Arc<RenderFn> = {
            let (running, most) = (Arc::clone(&running), Arc::clone(&most));
            Arc::new(move |index| {
                let now = running.fetch_add(1, Ordering::SeqCst) + 1;
                most.fetch_max(now, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(20));
                running.fetch_sub(1, Ordering::SeqCst);
                Ok(vec![index as u8])
            })
        };
        let ahead = RenderAhead::new(4, 10).expect("workers");
        for index in 0..12 {
            let bytes = ahead
                .take(index, 1, 1, || Arc::clone(&renderer))
                .expect("frame");
            assert_eq!(bytes, vec![index as u8]);
        }
        assert!(
            most.load(Ordering::SeqCst) >= 2,
            "most at the same time: {most:?}"
        );
    }

    #[test]
    fn fr_cap_011_render_ahead_uses_the_new_version_and_step_only() {
        let ahead = RenderAhead::new(2, 6).expect("workers");
        assert_eq!(
            ahead.take(0, 1, 1, || direct(1)).expect("frame"),
            vec![1, 0, 0]
        );
        assert_eq!(
            ahead.take(1, 1, 1, || direct(1)).expect("frame"),
            vec![1, 1, 0]
        );
        // A new script origin: the frames rendered ahead with version 1 go.
        assert_eq!(
            ahead.take(2, 1, 2, || direct(2)).expect("frame"),
            vec![2, 2, 0]
        );
        assert_eq!(
            ahead.take(3, 1, 2, || direct(2)).expect("frame"),
            vec![2, 3, 0]
        );
        // Auto-exposure priority doubles the step.
        assert_eq!(
            ahead.take(4, 2, 2, || direct(2)).expect("frame"),
            vec![2, 4, 0]
        );
        assert_eq!(
            ahead.take(6, 2, 2, || direct(2)).expect("frame"),
            vec![2, 6, 0]
        );
    }

    #[test]
    fn fr_cap_011_render_ahead_gives_a_render_error_and_stops_on_drop() {
        let failing: Arc<RenderFn> = Arc::new(|index| {
            if index == 3 {
                Err("encode failed".to_owned())
            } else {
                Ok(vec![index as u8])
            }
        });
        let ahead = RenderAhead::new(2, 4).expect("workers");
        for index in 0..3 {
            assert!(ahead.take(index, 1, 1, || Arc::clone(&failing)).is_ok());
        }
        assert_eq!(
            ahead.take(3, 1, 1, || Arc::clone(&failing)),
            Err("encode failed".to_owned())
        );
        drop(ahead);
    }
}
