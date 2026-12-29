//! Status tray indicator (NFR-INST-002, ADR-011, docs/14 §13).
//!
//! The tray icon shows the station state and gives two actions: Open UI
//! and Quit. A pure model maps a state to the tray content and an action
//! to its effect. On Linux, a task shows the model through the
//! StatusNotifierItem D-Bus protocol (`ksni`). On Windows, the thread
//! `oosst-tray` shows it as a notification area icon (ADR-021).
//!
//! The task runs on the async runtime. It reads the state once per second
//! from the stream hub and the camera link, and it never sends to the
//! session actor. Thus it does not block the actor or the real-time path
//! (A4).
//!
//! macOS has no tray yet (docs/21 Q-PLAT-1), so only the tests use the
//! model there.
#![cfg_attr(not(any(target_os = "linux", windows)), allow(dead_code))]

use crate::device_link::LinkStatus;
use crate::hub_discovery::{Discovery, Entry, Presence};
use std::sync::Arc;
use tokio::sync::Notify;

#[cfg(any(windows, test))]
mod icon;
#[cfg(windows)]
mod win32;

/// The station state that the tray shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayState {
    /// No session runs (no session, or the session is created, ended or
    /// recovered).
    Ready,
    /// A session runs.
    Running,
    /// A session is paused.
    Paused,
    /// The station wants the camera, but the camera is lost. This state
    /// has priority over the session states.
    CameraLost,
    /// The range hub (FR-HUB-010). It has no session and no camera.
    Hub { online: usize, stations: usize },
}

impl TrayState {
    /// The tray state from the session status (docs/12 §2) and the camera
    /// link status (docs/14 §10).
    pub fn from_station(session_status: &str, camera: LinkStatus) -> Self {
        if camera == LinkStatus::Lost {
            return Self::CameraLost;
        }
        match session_status {
            "running" => Self::Running,
            "paused" => Self::Paused,
            _ => Self::Ready,
        }
    }

    /// The tray state of a hub from its station list.
    pub fn from_hub(stations: &[Entry]) -> Self {
        let online = stations
            .iter()
            .filter(|station| station.state == Presence::Online);
        Self::Hub {
            online: online.count(),
            stations: stations.len(),
        }
    }
}

/// A tray menu action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayAction {
    OpenUi,
    Quit,
}

/// What the station does for a tray action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Open this URL in the default browser (ADR-007).
    OpenBrowser(String),
    /// Stop the station as Ctrl-C does: commit and close the history
    /// library, then exit.
    Shutdown,
}

/// One entry of the tray menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuEntry {
    /// A line of text that the user cannot select.
    Label(String),
    Separator,
    Action {
        label: &'static str,
        action: TrayAction,
    },
}

/// The content of the tray icon.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrayModel {
    pub title: &'static str,
    /// The tooltip text: the state and the station URL.
    pub tooltip: String,
    /// A freedesktop icon-theme name.
    pub icon_name: &'static str,
    /// The icon asks for attention (camera lost).
    pub attention: bool,
    pub menu: Vec<MenuEntry>,
}

/// The tray content for `state`. `url` is the station URL.
pub fn model(state: TrayState, url: &str) -> TrayModel {
    let (text, icon_name) = match state {
        TrayState::Ready => ("Ready".to_owned(), "camera-web"),
        TrayState::Running => ("Session runs".to_owned(), "media-record"),
        TrayState::Paused => ("Session paused".to_owned(), "media-playback-pause"),
        TrayState::CameraLost => ("Camera lost".to_owned(), "dialog-warning"),
        TrayState::Hub { stations: 0, .. } => ("No lanes".to_owned(), "network-server"),
        TrayState::Hub { online, stations } => (
            format!("Lanes online: {online} of {stations}"),
            "network-server",
        ),
    };
    let (title, name) = match state {
        TrayState::Hub { .. } => ("OOSST range hub", "Range hub"),
        _ => ("OOSST station", "Station"),
    };
    TrayModel {
        title,
        tooltip: format!("{text}. {url}"),
        icon_name,
        attention: state == TrayState::CameraLost,
        menu: vec![
            MenuEntry::Label(format!("{name}: {text}")),
            MenuEntry::Separator,
            MenuEntry::Action {
                label: "Open UI",
                action: TrayAction::OpenUi,
            },
            MenuEntry::Action {
                label: "Quit",
                action: TrayAction::Quit,
            },
        ],
    }
}

/// The effect of a tray action. `url` is the station URL.
pub fn effect(action: TrayAction, url: &str) -> Effect {
    match action {
        TrayAction::OpenUi => Effect::OpenBrowser(url.to_owned()),
        TrayAction::Quit => Effect::Shutdown,
    }
}

/// What the tray task reads and where it sends a Quit.
pub struct Inputs {
    pub hub: crate::hub::Hub,
    pub camera: Arc<crate::camera::CameraSettingsStore>,
    /// The station list of a hub. `None` for a station.
    pub stations: Option<Arc<Discovery>>,
    /// The station URL, for the tooltip and Open UI.
    pub url: String,
    /// The tray Quit action notifies this.
    pub quit: Arc<Notify>,
}

/// The session status from the latest `state` message of the hub. The
/// message is parsed again only when the hub has a new one.
#[derive(Default)]
pub(crate) struct SessionStatus {
    gseq: Option<u64>,
    status: String,
}

impl SessionStatus {
    pub(crate) fn read(&mut self, hub: &crate::hub::Hub) -> &str {
        #[derive(serde::Deserialize)]
        struct Message {
            data: Data,
        }
        #[derive(serde::Deserialize)]
        struct Data {
            status: String,
        }
        if let Some(entry) = hub.latest_session_state() {
            if self.gseq != Some(entry.gseq) {
                self.gseq = Some(entry.gseq);
                if let crate::hub::Body::Json(text) = &entry.body {
                    if let Ok(message) = serde_json::from_str::<Message>(text.as_str()) {
                        self.status = message.data.status;
                    }
                }
            }
        }
        &self.status
    }
}

fn current_state(inputs: &Inputs, session: &mut SessionStatus) -> TrayState {
    if let Some(discovery) = &inputs.stations {
        return TrayState::from_hub(&discovery.stations());
    }
    TrayState::from_station(session.read(&inputs.hub), inputs.camera.link.status())
}

/// Starts the tray task. When the tray is disabled or not available, it
/// logs one message and the station continues without a tray.
pub fn start(enabled: bool, inputs: Inputs) {
    if !enabled {
        tracing::info!("status tray disabled by --no-tray or OOSST_NO_TRAY");
        return;
    }
    #[cfg(target_os = "linux")]
    tokio::spawn(linux::run(inputs));
    #[cfg(windows)]
    tokio::spawn(win32::run(inputs));
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        drop(inputs);
        tracing::info!("no status tray on this platform; use the console URL");
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use super::{current_state, effect, model, Effect, Inputs, MenuEntry, SessionStatus};
    use super::{TrayAction, TrayModel, TrayState};
    use ksni::TrayMethods;
    use std::time::Duration;
    use tokio::{
        sync::mpsc,
        time::{self, MissedTickBehavior},
    };

    /// Interval of the state check.
    const POLL: Duration = Duration::from_secs(1);

    struct StationTray {
        state: TrayState,
        url: String,
        /// Menu clicks go to the tray task. A full queue drops the click
        /// and logs it (A10).
        actions: mpsc::Sender<TrayAction>,
    }

    impl StationTray {
        fn model(&self) -> TrayModel {
            model(self.state, &self.url)
        }

        fn send(&self, action: TrayAction) {
            if let Err(error) = self.actions.try_send(action) {
                tracing::warn!(?action, %error, "tray action dropped");
            }
        }
    }

    impl ksni::Tray for StationTray {
        fn id(&self) -> String {
            "oosst-station".into()
        }

        fn category(&self) -> ksni::Category {
            ksni::Category::ApplicationStatus
        }

        fn title(&self) -> String {
            self.model().title.into()
        }

        fn status(&self) -> ksni::Status {
            if self.model().attention {
                ksni::Status::NeedsAttention
            } else {
                ksni::Status::Active
            }
        }

        fn icon_name(&self) -> String {
            self.model().icon_name.into()
        }

        fn attention_icon_name(&self) -> String {
            self.model().icon_name.into()
        }

        fn tool_tip(&self) -> ksni::ToolTip {
            let model = self.model();
            ksni::ToolTip {
                icon_name: model.icon_name.into(),
                title: model.title.into(),
                description: model.tooltip,
                ..Default::default()
            }
        }

        /// A click on the icon opens the UI.
        fn activate(&mut self, _x: i32, _y: i32, _xdg_token: Option<String>) {
            self.send(TrayAction::OpenUi);
        }

        fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
            use ksni::menu::StandardItem;
            self.model()
                .menu
                .into_iter()
                .map(|entry| match entry {
                    MenuEntry::Label(label) => StandardItem {
                        label,
                        enabled: false,
                        ..Default::default()
                    }
                    .into(),
                    MenuEntry::Separator => ksni::MenuItem::Separator,
                    MenuEntry::Action { label, action } => StandardItem {
                        label: label.into(),
                        icon_name: match action {
                            TrayAction::OpenUi => "web-browser",
                            TrayAction::Quit => "application-exit",
                        }
                        .into(),
                        activate: Box::new(move |tray: &mut Self, _xdg_token| tray.send(action)),
                        ..Default::default()
                    }
                    .into(),
                })
                .collect()
        }

        fn tray_unavailable(&self, reason: ksni::Error) -> bool {
            tracing::warn!(
                ?reason,
                "status tray host is offline; the icon shows again when it returns"
            );
            true
        }
    }

    /// Shows the tray and runs its actions until the station stops.
    pub(super) async fn run(inputs: Inputs) {
        let (actions, mut clicks) = mpsc::channel(8);
        let mut session = SessionStatus::default();
        let mut shown = current_state(&inputs, &mut session);
        let tray = StationTray {
            state: shown,
            url: inputs.url.clone(),
            actions,
        };
        let handle = match tray.spawn().await {
            Ok(handle) => handle,
            Err(error) => {
                tracing::warn!(
                    %error,
                    "no status tray; the station runs without a tray icon (use --no-tray to stop this message)"
                );
                return;
            }
        };
        tracing::info!("status tray icon shown");
        let mut ticker = time::interval(POLL);
        ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                Some(action) = clicks.recv() => match effect(action, &inputs.url) {
                    Effect::OpenBrowser(url) => {
                        if let Err(error) = crate::cli::open_browser(&url) {
                            tracing::warn!(%error, "could not open the browser; open the URL manually");
                        }
                    }
                    Effect::Shutdown => inputs.quit.notify_one(),
                },
                _ = ticker.tick() => {
                    let state = current_state(&inputs, &mut session);
                    if state != shown {
                        shown = state;
                        if handle.update(|tray| tray.state = state).await.is_none() {
                            tracing::warn!("status tray stopped");
                            return;
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const URL: &str = "http://127.0.0.1:8080/";

    #[test]
    fn nfr_inst_002_tray_menu_model() {
        // The state comes from the session status; a lost camera wins.
        let cases = [
            ("idle", LinkStatus::Idle, TrayState::Ready),
            ("created", LinkStatus::Connected, TrayState::Ready),
            ("ended", LinkStatus::Idle, TrayState::Ready),
            ("recovered", LinkStatus::Idle, TrayState::Ready),
            ("", LinkStatus::Idle, TrayState::Ready),
            ("running", LinkStatus::Connected, TrayState::Running),
            ("paused", LinkStatus::Idle, TrayState::Paused),
            ("running", LinkStatus::Lost, TrayState::CameraLost),
            ("idle", LinkStatus::Lost, TrayState::CameraLost),
        ];
        for (status, camera, expected) in cases {
            assert_eq!(
                TrayState::from_station(status, camera),
                expected,
                "{status} {camera:?}"
            );
        }

        // Each state has its own text and icon; only a lost camera asks
        // for attention.
        let expected = [
            (TrayState::Ready, "Ready", "camera-web", false),
            (TrayState::Running, "Session runs", "media-record", false),
            (
                TrayState::Paused,
                "Session paused",
                "media-playback-pause",
                false,
            ),
            (TrayState::CameraLost, "Camera lost", "dialog-warning", true),
        ];
        for (state, text, icon_name, attention) in expected {
            let tray = model(state, URL);
            assert_eq!(tray.title, "OOSST station");
            assert_eq!(tray.tooltip, format!("{text}. {URL}"));
            assert_eq!(tray.icon_name, icon_name);
            assert_eq!(tray.attention, attention);
            // The menu shows the state, then Open UI and Quit.
            assert_eq!(
                tray.menu,
                vec![
                    MenuEntry::Label(format!("Station: {text}")),
                    MenuEntry::Separator,
                    MenuEntry::Action {
                        label: "Open UI",
                        action: TrayAction::OpenUi,
                    },
                    MenuEntry::Action {
                        label: "Quit",
                        action: TrayAction::Quit,
                    },
                ]
            );
        }

        // Open UI opens the station URL; Quit stops the station.
        assert_eq!(
            effect(TrayAction::OpenUi, URL),
            Effect::OpenBrowser(URL.to_owned())
        );
        assert_eq!(effect(TrayAction::Quit, URL), Effect::Shutdown);
    }

    /// FR-HUB-010: the tray of a hub shows the lanes, not a session state.
    #[test]
    fn fr_hub_010_the_tray_of_a_hub_shows_the_lanes_that_are_online() {
        use crate::hub_discovery::{Event, Sighting, Source};
        let discovery = Discovery::new(Arc::new(crate::diagnostics::StationStats::new()));
        let text = |discovery: &Discovery| {
            let tray = model(TrayState::from_hub(&discovery.stations()), URL);
            assert_eq!(tray.title, "OOSST range hub");
            assert!(!tray.attention);
            tray.menu[0].clone()
        };
        let label = |text: &str| MenuEntry::Label(format!("Range hub: {text}"));
        assert_eq!(text(&discovery), label("No lanes"));
        for lane in [1, 2] {
            discovery.apply(Event::Resolved(Sighting {
                station_id: format!("s-{lane}"),
                name: format!("Range {lane}"),
                lane,
                addresses: vec![std::net::Ipv4Addr::new(192, 168, 1, 20).into()],
                port: 8080 + lane,
                instance: Some(format!("range-{lane}")),
                url: None,
                source: Source::Mdns,
            }));
        }
        assert_eq!(text(&discovery), label("Lanes online: 2 of 2"));
        discovery.apply(Event::Removed {
            instance: "range-1".to_owned(),
        });
        assert_eq!(text(&discovery), label("Lanes online: 1 of 2"));
    }
}
