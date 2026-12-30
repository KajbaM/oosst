//! The server of the station: the port, the clients and the end.

use crate::{
    advertise::{advertise, stop_advertisement, watch_lane},
    cli, connections, hub_mode,
    library_lock::LibraryLock,
    network,
    router::router,
    security, start_error_page, stop_request, task_guard, tray, AppState, Command,
};
use anyhow::Context;
use oosst_core::settings::Settings;
use std::{net::SocketAddr, sync::Arc, time::Duration};
use tokio::{
    sync::{mpsc, oneshot},
    task::JoinHandle,
    time,
};

/// Serves the clients until the user or the system stops the station.
/// `settings` are the settings of the start: `network.*` and the station
/// name apply at a restart (FR-NET-001).
pub(super) async fn run(
    state: AppState,
    options: &cli::Options,
    settings: &Settings,
    library_lock: LibraryLock,
    actor: JoinHandle<()>,
) -> anyhow::Result<()> {
    let ports = cli::candidate_ports(options.port, settings.station.port);
    let listener = network::bind(settings.network.lan_enabled, ports.iter().copied())
        .await
        .map_err(|error| anyhow::anyhow!(network::no_port(&ports, &error)))?;
    let address = listener.local_addr()?;
    let port = address.port();
    let url = format!("http://127.0.0.1:{port}/");
    let policy = security::shared(security::Policy::from_env(port));
    library_lock.publish(port);
    announce(&url, address, options.hub, settings, &policy).await?;
    let advertisement = Arc::new(std::sync::Mutex::new(
        advertise(&state, settings, port).await,
    ));
    watch_lane(&state, Arc::clone(&advertisement), port);
    if !settings.network.lan_enabled {
        println!(
            "OOSST LAN access is off: only this computer can connect. \
             Turn it on in Settings → Station → Network, then start OOSST again."
        );
    }
    let quit = Arc::new(tokio::sync::Notify::new());
    let commands = state.commands.clone();
    let tray_inputs = tray::Inputs {
        hub: state.hub.clone(),
        camera: Arc::clone(&state.camera_settings),
        stations: state.stations.clone(),
        url: url.clone(),
        quit: Arc::clone(&quit),
    };
    let per_address = match state.mode {
        hub_mode::StationMode::Station => connections::PER_ADDRESS,
        hub_mode::StationMode::Hub => connections::HUB_PER_ADDRESS,
    };
    let listener = connections::Connections::new(listener, per_address, Arc::clone(&state.stats));
    let app = router(state, policy);
    start_error_page::want(false);
    if options.open_browser {
        if let Err(error) = cli::open_browser(&url) {
            tracing::warn!(%error, "could not open the browser; open the URL manually");
        }
    }
    tray::start(options.tray, tray_inputs);
    let reason = tokio::select! {
        // The peer address decides the role (FR-NET-003, docs/17 §2).
        result = std::future::IntoFuture::into_future(axum::serve(
            // `tap_io` gives the peer address to the handlers.
            axum::serve::ListenerExt::tap_io(listener, |_| ()),
            app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
        )) => {
            stop_advertisement(&advertisement).await;
            return result.context("serving station");
        }
        reason = stop_request::wait(&quit) => reason,
        error = task_guard::actor_end(actor) => {
            stop_advertisement(&advertisement).await;
            return Err(error);
        }
    };
    stop_request::announce(reason);
    stop_advertisement(&advertisement).await;
    shut_down(&commands).await;
    // The next station can open the library now.
    drop(library_lock);
    Ok(())
}

/// Tells the user the addresses of the station, and starts the refresh of
/// the LAN addresses.
async fn announce(
    url: &str,
    address: SocketAddr,
    hub: bool,
    settings: &Settings,
    policy: &security::SharedPolicy,
) -> anyhow::Result<()> {
    let (port, lan_enabled) = (address.port(), settings.network.lan_enabled);
    println!("OOSST station ready at {url} (listening on {address})");
    if hub {
        println!("OOSST hub mode: no camera, no microphone and no shooting session");
    }
    tracing::info!(%address, lan_enabled, "station bound");
    if lan_enabled {
        let hosts = tokio::task::spawn_blocking(move || network::current_hosts(port))
            .await
            .context("reading the network interfaces")?;
        let lan =
            network::LanHosts::new(security::Policy::from_env(port), Arc::clone(policy), hosts);
        println!("OOSST LAN access is on. Other devices can open the station at:");
        for address in lan.hosts() {
            println!("  http://{}/", address.host);
        }
        if lan.hosts().is_empty() {
            println!("  (no LAN address found; the list refreshes every 10 s)");
        }
        tracing::info!(hosts = ?lan.hosts(), "LAN access on");
        lan.spawn_refresh(port);
    }
    Ok(())
}

/// The longest wait for the session actor to commit and close the history
/// library at shutdown.
pub(crate) const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(10);

/// Stops the station: the session actor commits the open session data and
/// closes the history library (NFR-REL-001). A session that was open shows
/// as `recovered` at the next start (docs/12 §2).
async fn shut_down(commands: &mpsc::Sender<Command>) {
    let (reply, result) = oneshot::channel();
    let closed = async {
        commands
            .send(Command::Shutdown(reply))
            .await
            .map_err(|_| "the session actor stopped".to_owned())?;
        result
            .await
            .map_err(|_| "the session actor stopped".to_owned())?
    };
    match time::timeout(SHUTDOWN_TIMEOUT, closed).await {
        Ok(Ok(())) => tracing::info!("history library closed"),
        Ok(Err(error)) => tracing::warn!(%error, "history library not closed correctly"),
        Err(_) => tracing::warn!(
            timeout_s = SHUTDOWN_TIMEOUT.as_secs(),
            "history library not closed in time"
        ),
    }
}
