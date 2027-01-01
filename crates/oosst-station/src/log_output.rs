//! The log on the standard output (FR-DATA-010, docs/14 §11).
//!
//! The reader of the standard output can stop: a busy disk, a log service
//! that does not read its pipe, or a terminal that the user paused. A write
//! then waits, and the thread that logs can be a thread of the camera or of
//! the web server. So each line goes into a bounded queue, and the thread
//! `log-output` writes it (A4). A line that does not fit is counted, and the
//! log has a line with the count (A10). The log files have the lost lines:
//! they have their own queue (`log_file.rs`).

use crate::log_file::own_line;
use std::{
    io::{self, Write},
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::{sync_channel, Receiver, SyncSender, TrySendError},
        OnceLock,
    },
    time::{Duration, Instant},
};
use tracing_subscriber::fmt::MakeWriter;

/// The lines that can wait for the standard output.
const QUEUE_LINES: usize = 4096;

enum Entry {
    Line(Vec<u8>),
    /// The writer answers when it has written all lines before this entry.
    Flush(SyncSender<()>),
}

static QUEUE: OnceLock<SyncSender<Entry>> = OnceLock::new();
static LOST: AtomicU64 = AtomicU64::new(0);

/// Adds a line. It never waits: a full queue counts the line as lost.
fn push(queue: &SyncSender<Entry>, lost: &AtomicU64, line: &[u8]) {
    if queue.try_send(Entry::Line(line.to_vec())).is_err() {
        lost.fetch_add(1, Ordering::Relaxed);
    }
}

/// Writes the entries until the queue closes.
fn write_all(entries: &Receiver<Entry>, lost: &AtomicU64, mut output: impl Write) {
    let mut reported = 0;
    for entry in entries {
        let line = match entry {
            Entry::Line(line) => line,
            Entry::Flush(done) => {
                let _ = done.send(());
                continue;
            }
        };
        let now = lost.load(Ordering::Relaxed);
        if now > reported {
            let text = format!("{} log lines were lost", now - reported);
            let _ = output.write_all(&own_line(module_path!(), &text));
            reported = now;
        }
        // A closed output takes no line, and nobody reads it. The log files
        // have the line.
        let _ = output.write_all(&line).and_then(|()| output.flush());
    }
}

/// Gives the lines of the `tracing` layer to the queue.
pub struct OutputWriter;

impl Write for OutputWriter {
    /// The layer writes one complete line for each call.
    fn write(&mut self, line: &[u8]) -> io::Result<usize> {
        if let Some(queue) = QUEUE.get() {
            push(queue, &LOST, line);
        }
        Ok(line.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The `tracing` layer makes one writer for each line.
pub struct MakeOutputWriter;

impl MakeWriter<'_> for MakeOutputWriter {
    type Writer = OutputWriter;

    fn make_writer(&self) -> OutputWriter {
        OutputWriter
    }
}

/// Starts the writer thread.
pub fn init() -> MakeOutputWriter {
    let (queue, entries) = sync_channel(QUEUE_LINES);
    let started = std::thread::Builder::new()
        .name("log-output".to_owned())
        .spawn(move || write_all(&entries, &LOST, io::stdout()));
    // Without the thread, the log files still have the lines.
    if started.is_ok() {
        let _ = QUEUE.set(queue);
    }
    MakeOutputWriter
}

/// Waits up to `wait` until the standard output has all lines of the queue.
pub fn flush(wait: Duration) {
    let Some(queue) = QUEUE.get() else { return };
    let end = Instant::now() + wait;
    let (done, written) = sync_channel(1);
    let mut entry = Entry::Flush(done);
    // The queue can be full now and have room a moment later.
    while let Err(TrySendError::Full(back)) = queue.try_send(entry) {
        if Instant::now() > end {
            return;
        }
        entry = back;
        std::thread::sleep(Duration::from_millis(5));
    }
    let _ = written.recv_timeout(end.saturating_duration_since(Instant::now()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_data_010_a_line_for_a_slow_output_never_waits_and_a_lost_line_is_counted() {
        let (queue, entries) = sync_channel(3);
        let lost = AtomicU64::new(0);
        // No writer runs, as with an output that takes no data.
        for number in 0..5 {
            push(&queue, &lost, format!("line {number}\n").as_bytes());
        }
        assert_eq!(lost.load(Ordering::Relaxed), 2);
        drop(queue);
        let mut output = Vec::new();
        write_all(&entries, &lost, &mut output);
        let text = String::from_utf8(output).expect("text");
        let lines: Vec<&str> = text.lines().collect();
        assert!(
            lines[0].ends_with("log_output: 2 log lines were lost"),
            "{text}"
        );
        assert_eq!(&lines[1..], ["line 0", "line 1", "line 2"]);
    }
}
