//! Opens the camera of a session apart from the input loop (FR-CAP-008,
//! A4). An open can take some seconds, for example when a USB camera
//! answers slowly. The input loop also decides the shots, so it never waits
//! for the open.

use std::time::Duration;
use tokio::{task::JoinHandle, time::Instant};

/// The time between two tries to open a lost camera (docs/14 §10).
const RETRY: Duration = Duration::from_secs(1);

/// The open of the session camera that runs now, and the next try.
pub(crate) struct CameraOpener {
    camera: Option<String>,
    opening: Option<JoinHandle<Result<(), String>>>,
    retry_at: Instant,
}

impl CameraOpener {
    pub fn new() -> Self {
        Self {
            camera: None,
            opening: None,
            retry_at: Instant::now(),
        }
    }

    /// Keeps the capture of the camera `id` open. `running` tells that the
    /// capture runs now; then `open` only marks it as wanted by the session.
    /// Never waits. Gives the error of an open of this camera that ended
    /// since the last call. The next try is then [`RETRY`] later. A capture
    /// that stops at once after its open is also opened only one time in
    /// [`RETRY`].
    pub async fn keep_open(
        &mut self,
        id: &str,
        running: bool,
        open: impl FnOnce() -> Result<(), String> + Send + 'static,
    ) -> Result<(), String> {
        // An open of another camera ends by itself: the input loop stops
        // each capture that is not of the selected camera.
        if self.camera.as_deref() != Some(id) {
            self.release();
            self.camera = Some(id.to_owned());
        }
        if let Some(task) = self.opening.take_if(|task| task.is_finished()) {
            // The task ended, so this gives its result at once.
            let result = task.await.unwrap_or_else(|error| Err(error.to_string()));
            if result.is_err() {
                self.retry_at = Instant::now() + RETRY;
                return result;
            }
        }
        if self.opening.is_none() && (running || Instant::now() >= self.retry_at) {
            if !running {
                self.retry_at = Instant::now() + RETRY;
            }
            self.opening = Some(tokio::task::spawn_blocking(open));
        }
        Ok(())
    }

    /// No session wants a camera. The next session opens it at once.
    pub fn release(&mut self) {
        self.camera = None;
        self.opening = None;
        self.retry_at = Instant::now();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::Arc;

    /// FR-CAP-008 "Slow open", A4: the input loop does not wait for an open.
    /// Only one open runs at a time, the loop gets the error of the open,
    /// and the next try comes one second later.
    #[tokio::test]
    async fn fr_cap_008_the_input_loop_does_not_wait_for_a_slow_open() {
        let mut opener = CameraOpener::new();
        let opens = Arc::new(AtomicU32::new(0));
        let slow = || {
            let opens = Arc::clone(&opens);
            move || {
                opens.fetch_add(1, Ordering::Relaxed);
                std::thread::sleep(Duration::from_millis(300));
                Err("Camera cam is not connected".to_owned())
            }
        };
        let started = Instant::now();
        let mut longest = Duration::ZERO;
        let error = loop {
            let call = Instant::now();
            let result = opener.keep_open("cam", false, slow()).await;
            longest = longest.max(call.elapsed());
            if let Err(error) = result {
                break error;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        };
        assert_eq!(error, "Camera cam is not connected");
        assert!(started.elapsed() >= Duration::from_millis(300));
        assert!(longest < Duration::from_millis(150), "{longest:?}");
        assert_eq!(opens.load(Ordering::Relaxed), 1);

        // The next try is one second later.
        let lost = Instant::now();
        while opens.load(Ordering::Relaxed) == 1 {
            opener
                .keep_open("cam", false, slow())
                .await
                .expect("no result yet");
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert!(lost.elapsed() >= Duration::from_millis(990));
    }

    /// FR-CAP-008: another camera does not wait for the open of the former
    /// camera, and it does not get its error.
    #[tokio::test]
    async fn fr_cap_008_another_camera_does_not_get_the_error_of_the_former_one() {
        let mut opener = CameraOpener::new();
        let fail = || Err("former camera".to_owned());
        opener.keep_open("a", false, fail).await.expect("started");
        tokio::time::sleep(Duration::from_millis(50)).await;
        let opens = Arc::new(AtomicU32::new(0));
        let count = Arc::clone(&opens);
        let open = move || {
            count.fetch_add(1, Ordering::Relaxed);
            Ok(())
        };
        opener.keep_open("b", false, open).await.expect("started");
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(opens.load(Ordering::Relaxed), 1);
        opener.release();
        assert!(opener.opening.is_none());
    }

    /// FR-CAP-008 "Repeated fault": a capture that opens and then stops at
    /// once is opened one time each second. After a longer run, the first
    /// open comes at once.
    #[tokio::test]
    async fn fr_cap_008_a_capture_that_stops_at_once_is_opened_each_second() {
        let mut opener = CameraOpener::new();
        let opens = Arc::new(AtomicU32::new(0));
        let mut starts = Vec::new();
        let begin = Instant::now();
        while begin.elapsed() < Duration::from_millis(1_500) {
            let count = Arc::clone(&opens);
            let open = move || {
                count.fetch_add(1, Ordering::Relaxed);
                Ok(())
            };
            opener.keep_open("cam", false, open).await.expect("open");
            tokio::time::sleep(Duration::from_millis(5)).await;
            if opens.load(Ordering::Relaxed) as usize > starts.len() {
                starts.push(Instant::now());
            }
        }
        assert_eq!(starts.len(), 2);
        assert!(starts[1] - starts[0] >= Duration::from_millis(900));

        // The capture then ran for a longer time than the retry time.
        opener.retry_at = Instant::now();
        let count = Arc::clone(&opens);
        let open = move || {
            count.fetch_add(1, Ordering::Relaxed);
            Ok(())
        };
        opener.keep_open("cam", false, open).await.expect("open");
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(opens.load(Ordering::Relaxed), 3);
    }
}
