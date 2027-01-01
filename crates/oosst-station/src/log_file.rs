//! The log files of the station (FR-DATA-010, docs/14 §11, docs/16 §2):
//! `logs/oosst.log` beside the library, and the older files `oosst.1.log`
//! (the newest) to `oosst.4.log`.
//!
//! A station that starts from an icon has no terminal, so its log must be in
//! a file. The thread that logs puts the line in a bounded queue and never
//! waits for the disk (A4). The thread `log-writer` writes the lines. A line
//! that does not fit in the queue, or that the disk refuses, is counted: the
//! diagnostics show the count, and the log has a line with it (A10).
//!
//! The queue holds the lines from the start of the program. [`open`] starts
//! the writer when the station knows its library folder and holds the lock
//! of the library, so two stations never write the same file.

use serde_json::{json, Value};
use std::{
    fs::{File, OpenOptions},
    io::{self, Read as _, Seek as _, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::{sync_channel, Receiver, SyncSender},
        Mutex, OnceLock, PoisonError,
    },
    time::Duration,
};
use tracing_subscriber::fmt::{
    format::Writer,
    time::{FormatTime as _, SystemTime},
    MakeWriter,
};

/// The folder of the log files, beside the library.
pub const FOLDER: &str = "logs";
/// The largest size of one file. All files together use 25 MB at most.
const MAX_BYTES: u64 = 5 * 1024 * 1024;
/// The number of older files.
const OLDER_FILES: usize = 4;
/// The lines that can wait for the writer.
const QUEUE_LINES: usize = 4096;
/// The part of the log in the diagnostics bundle (FR-DATA-008).
pub const BUNDLE_BYTES: u64 = 512 * 1024;

enum Entry {
    Line(Vec<u8>),
    /// The writer answers when it has written all lines before this entry.
    Flush(SyncSender<()>),
}

/// The state that the diagnostics show.
#[derive(Default)]
struct State {
    folder: Option<PathBuf>,
    bytes: u64,
    /// The last write failed with this error.
    error: Option<String>,
}

/// The queue between the threads that log and the writer.
pub struct Queue {
    entries: SyncSender<Entry>,
    /// The other end of the queue, until the writer starts.
    waiting: Mutex<Option<Receiver<Entry>>>,
    lost: AtomicU64,
    state: Mutex<State>,
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Queue {
    fn new(lines: usize) -> Self {
        let (entries, waiting) = sync_channel(lines);
        Self {
            entries,
            waiting: Mutex::new(Some(waiting)),
            lost: AtomicU64::new(0),
            state: Mutex::default(),
        }
    }

    /// Adds a line. It never waits: a full queue counts the line as lost.
    fn push(&self, line: &[u8]) {
        if self.entries.try_send(Entry::Line(line.to_vec())).is_err() {
            self.lost.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Writes the entries until the queue closes.
    fn write_all(&self, entries: &Receiver<Entry>, mut file: RollingFile) {
        let mut reported = 0;
        for entry in entries {
            let line = match entry {
                Entry::Line(line) => line,
                Entry::Flush(done) => {
                    let _ = done.send(());
                    continue;
                }
            };
            let lost = self.lost.load(Ordering::Relaxed);
            if lost > reported {
                let text = format!("{} log lines were lost", lost - reported);
                if file.write(&own_line(module_path!(), &text)).is_ok() {
                    reported = lost;
                }
            }
            let result = file.write(&line);
            if result.is_err() {
                self.lost.fetch_add(1, Ordering::Relaxed);
            }
            let mut state = lock(&self.state);
            state.bytes = file.size;
            state.error = result.err().map(|error| error.to_string());
        }
    }

    /// Waits until the writer has written the lines of the queue.
    fn flush(&self, wait: Duration) {
        if lock(&self.state).folder.is_none() {
            return;
        }
        let (done, written) = sync_channel(1);
        if self.entries.try_send(Entry::Flush(done)).is_ok() {
            let _ = written.recv_timeout(wait);
        }
    }

    fn diagnostics(&self) -> Value {
        let state = lock(&self.state);
        json!({
            "file": state.folder.as_deref().map(|folder| folder.join(name(0)).display().to_string()),
            "bytes": state.bytes,
            "lost_lines": self.lost.load(Ordering::Relaxed),
            "error": state.error,
        })
    }
}

/// A warning line of a writer of the log, from `module`. The writer cannot
/// use `tracing`, because each line of `tracing` goes to its own queue.
pub(crate) fn own_line(module: &str, text: &str) -> Vec<u8> {
    let mut line = String::new();
    let _ = SystemTime.format_time(&mut Writer::new(&mut line));
    line.push_str("  WARN ");
    line.push_str(module);
    line.push_str(": ");
    line.push_str(text);
    line.push('\n');
    line.into_bytes()
}

/// `oosst.log` for 0, else `oosst.<age>.log`.
fn name(age: usize) -> String {
    if age == 0 {
        "oosst.log".to_owned()
    } else {
        format!("oosst.{age}.log")
    }
}

/// The current file, which becomes an older file at its size limit.
struct RollingFile {
    folder: PathBuf,
    max_bytes: u64,
    file: Option<File>,
    size: u64,
}

impl RollingFile {
    fn new(folder: PathBuf, max_bytes: u64) -> Self {
        Self {
            folder,
            max_bytes,
            file: None,
            size: 0,
        }
    }

    /// Writes a line. After an error, the next line opens the file again.
    fn write(&mut self, line: &[u8]) -> io::Result<()> {
        let mut file = match self.file.take() {
            Some(file) => file,
            None => self.open()?,
        };
        if self.size > 0 && self.size + line.len() as u64 > self.max_bytes {
            // Windows renames no open file of another program.
            drop(file);
            let rotated = self.rotate();
            file = self.open()?;
            if let Err(error) = rotated {
                // The file stays in use. The next try comes after the same
                // number of bytes.
                self.size = 0;
                let text = format!("log file not renamed: {error}");
                file.write_all(&own_line(module_path!(), &text))?;
            }
        }
        file.write_all(line)?;
        self.size += line.len() as u64;
        self.file = Some(file);
        Ok(())
    }

    fn open(&mut self) -> io::Result<File> {
        std::fs::create_dir_all(&self.folder)?;
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.folder.join(name(0)))?;
        self.size = file.metadata()?.len();
        Ok(file)
    }

    /// Gives each file the next age. The oldest file is replaced.
    fn rotate(&self) -> io::Result<()> {
        for age in (0..OLDER_FILES).rev() {
            let from = self.folder.join(name(age));
            match std::fs::rename(&from, self.folder.join(name(age + 1))) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
                _ => {}
            }
        }
        Ok(())
    }
}

/// The last `max_bytes` of the log in `folder`, as complete lines, the
/// oldest line first. The text can come from more than one file.
fn tail(folder: &Path, max_bytes: u64) -> Vec<String> {
    let mut parts = Vec::new();
    let mut left = max_bytes;
    for age in 0..=OLDER_FILES {
        if left == 0 {
            break;
        }
        // A file that does not exist, or that the disk does not give, has
        // no lines here.
        let Ok((bytes, cut)) = last_bytes(&folder.join(name(age)), left) else {
            break;
        };
        left -= (bytes.len() as u64).min(left);
        let text = String::from_utf8_lossy(&bytes);
        let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
        if cut && !lines.is_empty() {
            lines.remove(0);
        }
        parts.push(lines);
    }
    parts.into_iter().rev().flatten().collect()
}

/// The last `max_bytes` of a file, and `true` when the file has more bytes.
fn last_bytes(path: &Path, max_bytes: u64) -> io::Result<(Vec<u8>, bool)> {
    let mut file = File::open(path)?;
    let start = file.metadata()?.len().saturating_sub(max_bytes);
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::new();
    file.take(max_bytes).read_to_end(&mut bytes)?;
    Ok((bytes, start > 0))
}

static QUEUE: OnceLock<Queue> = OnceLock::new();

/// Gives the lines of the `tracing` layer to the queue of the program.
pub struct QueueWriter;

impl Write for QueueWriter {
    /// The layer writes one complete line for each call.
    fn write(&mut self, line: &[u8]) -> io::Result<usize> {
        if let Some(queue) = QUEUE.get() {
            queue.push(line);
        }
        Ok(line.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The `tracing` layer makes one writer for each line.
pub struct MakeQueueWriter;

impl MakeWriter<'_> for MakeQueueWriter {
    type Writer = QueueWriter;

    fn make_writer(&self) -> QueueWriter {
        QueueWriter
    }
}

/// Makes the queue. The lines wait in it until [`open`].
pub fn init() -> MakeQueueWriter {
    let _ = QUEUE.set(Queue::new(QUEUE_LINES));
    MakeQueueWriter
}

/// Starts the writer thread for the files in `folder`. A second call has no
/// effect. An error of the disk stops nothing: the diagnostics show it.
pub fn open(folder: PathBuf) {
    let Some(queue) = QUEUE.get() else { return };
    let Some(entries) = lock(&queue.waiting).take() else {
        return;
    };
    lock(&queue.state).folder = Some(folder.clone());
    let started = std::thread::Builder::new()
        .name("log-writer".to_owned())
        .spawn(move || queue.write_all(&entries, RollingFile::new(folder, MAX_BYTES)));
    if let Err(error) = started {
        lock(&queue.state).error = Some(error.to_string());
        tracing::warn!(%error, "no thread for the log file");
    }
}

/// True after [`open`].
pub fn is_open() -> bool {
    QUEUE
        .get()
        .is_some_and(|queue| lock(&queue.state).folder.is_some())
}

/// Waits up to `wait` until the files have all lines of the queue.
pub fn flush(wait: Duration) {
    if let Some(queue) = QUEUE.get() {
        queue.flush(wait);
    }
}

/// `station.log` of the diagnostics document; null without [`init`].
pub fn diagnostics() -> Value {
    QUEUE.get().map_or(Value::Null, Queue::diagnostics)
}

/// The last lines of the log for the diagnostics bundle. It reads files, so
/// call it on a blocking thread.
pub fn last_lines() -> Vec<String> {
    let folder = QUEUE
        .get()
        .and_then(|queue| lock(&queue.state).folder.clone());
    flush(Duration::from_secs(1));
    folder.map_or_else(Vec::new, |folder| tail(&folder, BUNDLE_BYTES))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("oosst-log-{name}-{}", uuid::Uuid::now_v7()))
    }

    fn text(folder: &Path, age: usize) -> String {
        std::fs::read_to_string(folder.join(name(age))).unwrap_or_default()
    }

    #[test]
    fn fr_data_010_a_full_file_becomes_an_older_file_and_the_oldest_goes_away() {
        let folder = folder("rotate");
        let mut file = RollingFile::new(folder.clone(), 20);
        // Two lines of 10 bytes fill a file.
        for number in 0..14 {
            file.write(format!("line {number:04}\n").as_bytes())
                .expect("line");
        }
        assert_eq!(text(&folder, 0), "line 0012\nline 0013\n");
        assert_eq!(text(&folder, 1), "line 0010\nline 0011\n");
        assert_eq!(text(&folder, 4), "line 0004\nline 0005\n");
        assert_eq!(std::fs::read_dir(&folder).expect("folder").count(), 5);
        // A new start of the station goes on in the current file.
        let mut file = RollingFile::new(folder.clone(), 40);
        file.write(b"line 0014\n").expect("line");
        assert_eq!(text(&folder, 0), "line 0012\nline 0013\nline 0014\n");
        std::fs::remove_dir_all(&folder).expect("delete");
    }

    #[test]
    fn fr_data_010_the_tail_has_complete_lines_of_more_than_one_file() {
        let folder = folder("tail");
        let mut file = RollingFile::new(folder.clone(), 20);
        for number in 0..5 {
            file.write(format!("line {number:04}\n").as_bytes())
                .expect("line");
        }
        assert_eq!(tail(&folder, 1000).len(), 5);
        // 10 bytes of the current file and 15 bytes of the older file: the
        // cut line is not in the result.
        assert_eq!(tail(&folder, 25), ["line 0003", "line 0004"]);
        assert!(tail(&folder.join("none"), 1000).is_empty());
        std::fs::remove_dir_all(&folder).expect("delete");
    }

    #[test]
    fn fr_data_010_a_line_never_waits_and_a_lost_line_is_counted() {
        let folder = folder("lost");
        let queue = Queue::new(3);
        // No writer runs, so the queue fills.
        for number in 0..5 {
            queue.push(format!("line {number}\n").as_bytes());
        }
        assert_eq!(queue.diagnostics()["lost_lines"], 2);
        assert!(queue.diagnostics()["file"].is_null());
        let entries = lock(&queue.waiting).take().expect("queue");
        std::thread::scope(|scope| {
            let queue = &queue;
            lock(&queue.state).folder = Some(folder.clone());
            let file = RollingFile::new(folder.clone(), 1000);
            scope.spawn(move || {
                // The writer ends with an error of the queue in this test:
                // it takes a limited number of entries.
                let (sender, limited) = sync_channel(3);
                for entry in entries.iter().take(3) {
                    sender.send(entry).expect("entry");
                }
                drop(sender);
                queue.write_all(&limited, file);
            });
        });
        let text = text(&folder, 0);
        let lines: Vec<&str> = text.lines().collect();
        assert!(
            lines[0].ends_with("log_file: 2 log lines were lost"),
            "{text}"
        );
        assert_eq!(&lines[1..], ["line 0", "line 1", "line 2"]);
        std::fs::remove_dir_all(&folder).expect("delete");
    }

    #[test]
    fn fr_data_010_a_write_error_shows_until_the_next_good_write() {
        let folder = folder("error");
        // A file is in the place of the folder.
        std::fs::write(&folder, "x").expect("file");
        let queue = Queue::new(8);
        let mut file = RollingFile::new(folder.clone(), 1000);
        assert!(file.write(b"line\n").is_err());
        let (sender, entries) = sync_channel(1);
        sender.send(Entry::Line(b"first\n".to_vec())).expect("line");
        drop(sender);
        queue.write_all(&entries, file);
        assert_eq!(queue.diagnostics()["lost_lines"], 1);
        assert!(queue.diagnostics()["error"].is_string());
        std::fs::remove_file(&folder).expect("delete");
        let (sender, entries) = sync_channel(1);
        sender
            .send(Entry::Line(b"second\n".to_vec()))
            .expect("line");
        drop(sender);
        queue.write_all(&entries, RollingFile::new(folder.clone(), 1000));
        assert!(queue.diagnostics()["error"].is_null());
        assert!(text(&folder, 0).ends_with("second\n"));
        std::fs::remove_dir_all(&folder).expect("delete");
    }
}
