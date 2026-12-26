//! The page for a station that did not start (NFR-INST-011, docs/14 §10).
//!
//! A user who starts OOSST from an icon has no terminal: the start menu of
//! Linux gives none, and on Windows the console window closes with the
//! program. So the text of the error was only in the log file. When the
//! station would open the browser, it opens this page instead. For a damaged
//! library with a good backup, the page has a button that restores the
//! backup and starts the station again (NFR-REL-010).
//!
//! The page comes from a small server on a free loopback port. A file is no
//! solution: a browser of a Snap package cannot read the hidden folders of
//! the user. The server uses no part of the station, because each part of it
//! can be the reason of the error.

use crate::history::repair::{restore_damaged, Damaged};
use crate::pairing::{OsRandom, Random as _};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use std::io::{Error, ErrorKind, IsTerminal, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// The browser gets this time to ask for the page.
const WAIT: Duration = Duration::from_secs(120);
/// The program ends this time after a page without a button: the browser can
/// ask one more time, for example after a preview.
const AFTER_PAGE: Duration = Duration::from_secs(5);
/// The user gets this time to read the page and to click the button.
const DECISION: Duration = Duration::from_secs(1800);
/// The time limit of a complete request, and of the answer.
const TRANSFER: Duration = Duration::from_secs(2);
/// The largest request, bytes.
const MAX_REQUEST: usize = 32 * 1024;

static WANTED: AtomicBool = AtomicBool::new(false);

/// Selects whether [`show`] opens the page. True from the time that the
/// station knows that it opens the browser until it opened it.
pub fn want(wanted: bool) {
    WANTED.store(wanted, Ordering::Relaxed);
}

/// Opens the page with `error` in the browser and waits until the browser
/// has it, or until the user restored the library. A user of a Linux
/// terminal sees the error there and gets no page.
pub fn show(error: &anyhow::Error) {
    let in_terminal = !cfg!(windows) && std::io::stderr().is_terminal();
    if !WANTED.load(Ordering::Relaxed) || in_terminal {
        return;
    }
    let shown = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).and_then(|listener| {
        let address = listener.local_addr()?;
        let damaged = error.downcast_ref::<Damaged>();
        let mut token = [0u8; 16];
        OsRandom.fill(&mut token).map_err(std::io::Error::other)?;
        let mut server = Server {
            address,
            token: URL_SAFE_NO_PAD.encode(token),
            text: damaged.map_or_else(|| format!("{error:#}"), |damaged| damaged.problem.clone()),
            utc: damaged.map(|damaged| damaged.utc.clone()),
        };
        crate::cli::open_browser(&format!("http://{address}/"))?;
        let after = damaged.map_or(AFTER_PAGE, |_| DECISION);
        server.serve(&listener, WAIT, after, || {
            let library = damaged.map_or(Path::new(""), |damaged| &damaged.library);
            let restored = restore_damaged(library)?;
            tracing::info!(backup = restored.backup, "library restored from the page");
            let started = start_again();
            if let Err(problem) = &started {
                tracing::error!(%problem, "could not start OOSST again");
            }
            Ok(Restored {
                paired: restored.paired,
                started: started.is_ok(),
            })
        })
    });
    if let Err(problem) = shown {
        tracing::warn!(%problem, "could not show the start error in the browser");
    }
}

/// Starts the station again with the same options. The new process opens the
/// browser.
fn start_again() -> std::io::Result<()> {
    let program = crate::locations::program_file()?;
    #[cfg(windows)]
    return new_window::start(&program, new_window::own_command_line());
    #[cfg(not(windows))]
    std::process::Command::new(program)
        .args(std::env::args_os().skip(1))
        .spawn()
        .map(drop)
}

/// A program in its own console window. The window of this process can close
/// at its end, and Windows then stops each program of this window.
/// `std::process::Command` gives the new program the output handles of the
/// old window, so a message after its end would be an error.
#[cfg(windows)]
mod new_window {
    use std::os::windows::ffi::OsStrExt as _;
    use std::path::Path;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::{
        Environment::GetCommandLineW,
        Threading::{CreateProcessW, CREATE_NEW_CONSOLE, PROCESS_INFORMATION, STARTUPINFOW},
    };

    /// The command line of this process, with its final zero.
    pub fn own_command_line() -> Vec<u16> {
        // SAFETY: Windows keeps this text, which ends with a zero, for the
        // life of the process.
        unsafe {
            let text = GetCommandLineW();
            let length = (0..).take_while(|at| *text.add(*at) != 0).count();
            std::slice::from_raw_parts(text, length + 1).to_vec()
        }
    }

    /// `command_line` ends with a zero.
    pub fn start(program: &Path, mut command_line: Vec<u16>) -> std::io::Result<()> {
        let program: Vec<u16> = program.as_os_str().encode_wide().chain([0]).collect();
        // SAFETY: both structures are plain data, and zero is a valid value
        // of each field.
        let (mut start, mut process): (STARTUPINFOW, PROCESS_INFORMATION) =
            unsafe { (std::mem::zeroed(), std::mem::zeroed()) };
        start.cb = u32::try_from(size_of::<STARTUPINFOW>()).unwrap_or(0);
        // SAFETY: both texts end with a zero, and all pointers are valid
        // during the call. The new process gets no handle of this process.
        let started = unsafe {
            CreateProcessW(
                program.as_ptr(),
                command_line.as_mut_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                0,
                CREATE_NEW_CONSOLE,
                std::ptr::null(),
                std::ptr::null(),
                &raw const start,
                &raw mut process,
            )
        };
        if started == 0 {
            return Err(std::io::Error::last_os_error());
        }
        // SAFETY: the call above opened both handles.
        unsafe {
            CloseHandle(process.hThread);
            CloseHandle(process.hProcess);
        }
        Ok(())
    }
}

/// The result of the button.
#[derive(Clone, Copy)]
struct Restored {
    /// The paired devices stay paired.
    paired: bool,
    /// The station starts again.
    started: bool,
}

/// What a client asks for.
#[derive(Debug, PartialEq, Eq)]
enum Request {
    Page,
    Restore,
    /// Another path, another web site, or a wrong token.
    Other,
}

struct Server {
    address: SocketAddr,
    /// Only the page of this server knows it, so another web site cannot
    /// start the restore.
    token: String,
    /// The text of the error.
    text: String,
    /// The time of the backup for the button.
    utc: Option<String>,
}

impl Server {
    /// Answers the requests until `after` has passed since the first page, or
    /// until `wait` has passed without a page, or until the library is
    /// restored. After an error of `restore`, the user can try again.
    fn serve(
        &mut self,
        listener: &TcpListener,
        wait: Duration,
        after: Duration,
        mut restore: impl FnMut() -> Result<Restored, String>,
    ) -> std::io::Result<()> {
        listener.set_nonblocking(true)?;
        let mut end = Instant::now() + wait;
        let mut answered = false;
        while Instant::now() < end {
            let Ok((stream, _)) = listener.accept() else {
                std::thread::sleep(Duration::from_millis(20));
                continue;
            };
            match self.request(&stream).unwrap_or(Request::Other) {
                Request::Page => {
                    let sent = answer(&stream, "200 OK", &self.page()).is_ok();
                    if sent && !answered {
                        answered = true;
                        end = Instant::now() + after;
                    }
                }
                Request::Restore => match restore() {
                    Ok(restored) => {
                        let _ = answer(&stream, "200 OK", &restored_page(restored));
                        return Ok(());
                    }
                    Err(problem) => {
                        tracing::error!(%problem, "restore from the page failed");
                        self.text = problem;
                        let _ = answer(&stream, "200 OK", &self.page());
                    }
                },
                Request::Other => {
                    let _ = answer(&stream, "404 Not Found", "");
                }
            }
        }
        Ok(())
    }

    /// Reads one request. A request with another host name comes from
    /// another web site.
    fn request(&self, stream: &TcpStream) -> std::io::Result<Request> {
        stream.set_nonblocking(false)?;
        stream.set_write_timeout(Some(TRANSFER))?;
        let (head, body) = read_request(stream)?;
        if header(&head, "host") != Some(&self.address.to_string()) {
            return Ok(Request::Other);
        }
        let token = format!("token={}", self.token);
        Ok(if head.starts_with("GET / ") {
            Request::Page
        } else if head.starts_with("POST /restore ") && self.utc.is_some() && body == token {
            Request::Restore
        } else {
            Request::Other
        })
    }

    fn page(&self) -> String {
        let log = crate::log_file::diagnostics();
        let button = self.utc.as_ref().map(|utc| (utc.as_str(), &*self.token));
        page(&self.text, log["file"].as_str(), button)
    }
}

/// The head and the body of one request. A slow client gets [`TRANSFER`] for
/// all of it, because the server has one thread.
fn read_request(mut stream: &TcpStream) -> std::io::Result<(String, String)> {
    let end = Instant::now() + TRANSFER;
    let mut bytes = Vec::new();
    loop {
        let text = String::from_utf8_lossy(&bytes);
        if let Some((head, body)) = text.split_once("\r\n\r\n") {
            let length = header(head, "content-length").map_or(Ok(0), str::parse::<usize>);
            if body.len() >= length.map_err(|_| Error::from(ErrorKind::InvalidData))? {
                return Ok((head.to_owned(), body.to_owned()));
            }
        }
        if bytes.len() > MAX_REQUEST {
            return Err(ErrorKind::InvalidData.into());
        }
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(ErrorKind::TimedOut.into());
        }
        stream.set_read_timeout(Some(left))?;
        let mut part = [0; 4096];
        match stream.read(&mut part)? {
            0 => return Err(ErrorKind::UnexpectedEof.into()),
            count => bytes.extend_from_slice(&part[..count]),
        }
    }
}

fn header<'a>(head: &'a str, name: &str) -> Option<&'a str> {
    head.lines()
        .filter_map(|line| line.split_once(':'))
        .find(|(found, _)| found.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.trim())
}

fn answer(mut stream: &TcpStream, status: &str, body: &str) -> std::io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\n\
         Content-Length: {}\r\nCache-Control: no-store\r\n\
         Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; \
         form-action 'self'; frame-ancestors 'none'\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    )
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// `text` as HTML. The parts between backquotes are commands or links.
fn html(text: &str) -> String {
    escaped(text)
        .split('`')
        .enumerate()
        .map(|(index, part)| match index % 2 {
            0 => part.to_owned(),
            _ if part.starts_with("http://127.0.0.1:") => {
                format!("<a href=\"{part}\">{part}</a>")
            }
            _ => format!("<code>{part}</code>"),
        })
        .collect()
}

/// The page with `error`. `button` is the time of the backup and the token
/// of the button.
fn page(error: &str, log: Option<&str>, button: Option<(&str, &str)>) -> String {
    let log = log.map_or_else(String::new, |log| {
        format!(
            "<p>The log file has more messages: <code>{}</code></p>",
            escaped(log)
        )
    });
    let end = match button {
        Some((utc, token)) => format!(
            "<form method=\"post\" action=\"/restore\">\
             <input type=\"hidden\" name=\"token\" value=\"{token}\">\
             <button>Use the backup from {}</button></form>\
             <p>The button puts this backup in place and starts OOSST again. \
             The sessions after this time are then only in the damaged library. \
             OOSST keeps it as a copy.</p>\
             <p>{}If the button does not work, start OOSST again.</p>",
            escaped(&minutes(utc)),
            if cfg!(windows) {
                "Keep the OOSST window open until then. "
            } else {
                ""
            }
        ),
        None => {
            "<p>After the correction, start OOSST again. This page does not change.</p>".to_owned()
        }
    };
    document(
        "OOSST did not start",
        &format!("<p role=\"alert\">{}</p>{end}{log}", html(error)),
    )
}

/// `2026-12-26T05:00:12Z` as `2026-12-26 05:00 UTC`. Another form stays as
/// it is.
fn minutes(utc: &str) -> String {
    match (utc.get(..10), utc.get(10..11), utc.get(11..16)) {
        (Some(day), Some("T"), Some(time)) => format!("{day} {time} UTC"),
        _ => utc.to_owned(),
    }
}

/// The page after the restore.
fn restored_page(restored: Restored) -> String {
    let devices = if restored.paired {
        ""
    } else {
        "<p>If you paired a tablet or a phone, pair it again: \
         the damaged library had no readable list of the devices.</p>"
    };
    let next = if restored.started {
        "OOSST starts again in a new tab."
    } else {
        "Start OOSST again."
    };
    document(
        "The backup is in place",
        &format!("<p role=\"status\">{next}</p>{devices}"),
    )
}

fn document(title: &str, body: &str) -> String {
    format!(
        "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width\">\
         <title>{title}</title>\
         <style>:root{{color-scheme:light dark}}\
         body{{font:1.1rem/1.6 system-ui,sans-serif;max-width:42rem;margin:4rem auto;padding:0 1rem}}\
         code{{overflow-wrap:anywhere;padding:.1em .3em;border:1px solid;border-radius:.3em}}\
         button{{font:inherit;padding:.6em 1.2em;cursor:pointer}}\
         </style><h1>{title}</h1>{body}</html>"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(windows)]
    use std::path::PathBuf;

    fn send(address: SocketAddr, first: &str, host: &str, body: &str) -> String {
        let mut stream = TcpStream::connect(address).expect("connect");
        let request = format!(
            "{first} HTTP/1.1\r\nHost: {host}\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(request.as_bytes()).expect("request");
        let mut answer = String::new();
        let _ = stream.read_to_string(&mut answer);
        answer
    }

    fn in_thread<T: Send + 'static>(
        work: impl FnOnce() -> T + Send + 'static,
    ) -> std::thread::JoinHandle<T> {
        std::thread::Builder::new()
            .name("error-page".to_owned())
            .spawn(work)
            .expect("thread")
    }

    fn server(utc: Option<&str>) -> (TcpListener, Server) {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("listener");
        let server = Server {
            address: listener.local_addr().expect("address"),
            token: "secret".to_owned(),
            text: "the error".to_owned(),
            utc: utc.map(str::to_owned),
        };
        (listener, server)
    }

    #[test]
    fn nfr_inst_011_the_page_has_the_error_and_the_log_file() {
        let page = page(
            "The library <a> is damaged. Run `oosst-station restore-library`.",
            Some("/home/a&b/oosst.log"),
            None,
        );
        assert!(page.contains("The library &lt;a&gt; is damaged."), "{page}");
        assert!(page.contains("<code>oosst-station restore-library</code>."));
        assert!(page.contains("<code>/home/a&amp;b/oosst.log</code>"));
        assert!(!page.contains("<button>"));
        assert_eq!(
            html("at `http://127.0.0.1:8080/`."),
            "at <a href=\"http://127.0.0.1:8080/\">http://127.0.0.1:8080/</a>."
        );
    }

    /// NFR-INST-011: the server ends after the page, and only the own page
    /// of the browser gets the text.
    #[test]
    fn nfr_inst_011_the_server_gives_the_page_and_ends() {
        let (listener, mut server) = server(None);
        let address = server.address;
        let thread = in_thread(move || {
            let (wait, after) = (Duration::from_secs(20), Duration::from_millis(300));
            server.serve(&listener, wait, after, || panic!("no restore"))
        });
        let host = address.to_string();
        // A connection without a request does not stop the server.
        drop(TcpStream::connect(address).expect("connect"));
        for (first, host) in [
            ("GET /", "example.org"),
            ("GET /favicon.ico", &*host),
            ("POST /restore", &*host),
        ] {
            let answer = send(address, first, host, "token=secret");
            assert!(answer.starts_with("HTTP/1.1 404"), "{first} {answer}");
        }
        let answer = send(address, "GET /", &host, "");
        assert!(answer.starts_with("HTTP/1.1 200") && answer.contains("the error"));
        thread.join().expect("server").expect("end");
        assert!(TcpStream::connect(address).is_err(), "the server ended");
    }

    /// NFR-INST-011 "Restore button": only the button of the page
    /// starts the restore.
    #[test]
    fn nfr_inst_011_nfr_rel_010_the_button_restores_the_library() {
        let (listener, mut server) = server(Some("2026-12-26T05:00:12Z"));
        let address = server.address;
        let wait = Duration::from_secs(20);
        // The first try fails, for example while a virus scanner reads the
        // file. The button stays.
        let mut answers = [
            Ok(Restored {
                paired: false,
                started: true,
            }),
            Err("could not move".to_owned()),
        ]
        .into_iter()
        .collect::<Vec<_>>();
        let thread = in_thread(move || {
            server.serve(&listener, wait, wait, || {
                answers.pop().expect("two clicks at most")
            })
        });
        let host = address.to_string();
        let page = send(address, "GET /", &host, "");
        assert!(page.contains("Use the backup from 2026-12-26 05:00 UTC<"));
        assert!(page.contains("value=\"secret\""));
        for (host, body) in [("example.org", "token=secret"), (&*host, "token=other")] {
            assert!(send(address, "POST /restore", host, body).starts_with("HTTP/1.1 404"));
        }
        let failed = send(address, "POST /restore", &host, "token=secret");
        assert!(failed.contains("could not move") && failed.contains("<button>"));
        let done = send(address, "POST /restore", &host, "token=secret");
        assert!(done.contains("OOSST starts again") && done.contains("pair it again"));
        thread.join().expect("server").expect("end");
    }

    #[test]
    fn nfr_inst_011_the_server_ends_without_a_browser() {
        let (listener, mut server) = server(None);
        let wait = Duration::from_millis(50);
        server
            .serve(&listener, wait, wait, || panic!("no restore"))
            .expect("end");
    }

    /// NFR-INST-011: a client that sends its request byte by byte cannot hold
    /// the server.
    #[test]
    fn nfr_inst_011_a_slow_request_ends() {
        let (listener, server) = server(None);
        let address = server.address;
        let client = in_thread(move || {
            let mut stream = TcpStream::connect(address).expect("connect");
            while stream.write_all(b"x").is_ok() {
                std::thread::sleep(Duration::from_millis(100));
            }
        });
        let (stream, _) = listener.accept().expect("client");
        let start = Instant::now();
        assert!(server.request(&stream).is_err());
        assert!(start.elapsed() < TRANSFER * 3, "{:?}", start.elapsed());
        drop(stream);
        client.join().expect("client");
    }

    /// NFR-INST-011: a program starts in its own window with the options of
    /// its command line.
    #[cfg(windows)]
    #[test]
    fn nfr_inst_011_windows_starts_the_program_again() {
        assert!(new_window::own_command_line().ends_with(&[0]));
        let file = std::env::temp_dir().join(format!("oosst-start-{}", uuid::Uuid::now_v7()));
        let shell = PathBuf::from(std::env::var_os("ComSpec").expect("shell"));
        let line = format!("cmd /C mkdir \"{}\"\0", file.display());
        new_window::start(&shell, line.encode_utf16().collect()).expect("start");
        let end = Instant::now() + Duration::from_secs(30);
        while !file.is_dir() {
            assert!(Instant::now() < end, "the program did not run");
            std::thread::sleep(Duration::from_millis(50));
        }
        std::fs::remove_dir(&file).expect("cleanup");
    }
}
