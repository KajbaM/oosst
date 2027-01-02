//! Tells the clients that stored sessions changed (FR-HIST-001, docs/17
//! §3.5): the message `history.changed` on the `state` channel. The History
//! page of another browser then reads its list again.

use crate::{AppState, ServerEvent};
use serde_json::json;
use std::time::Duration;

/// The shortest time between two messages. A hub can collect many sessions
/// one after the other, and one message is enough for them.
const PAUSE: Duration = Duration::from_millis(500);

/// Sends one message after each change, until the library closes.
pub async fn run(state: AppState) {
    let Some(history) = &state.history else {
        return;
    };
    let mut changes = history.writer().session_changes();
    while changes.changed().await.is_ok() {
        let revision = *changes.borrow_and_update();
        // No receiver only means that no hub runs yet.
        let _ = state.events.send(ServerEvent {
            kind: "history.changed",
            ch: "state",
            seq: 0,
            t_us: state.hub.session_now_us(),
            data: json!({ "revision": revision }),
            audience: crate::access::Class::Read,
            text: None,
            frame: None,
            session_id: None,
        });
        tokio::time::sleep(PAUSE).await;
    }
}
