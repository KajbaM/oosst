//! The core for the web (A2). Each module has the functions of one part of the
//! user interface.

use serde::{de::DeserializeOwned, Serialize};
use wasm_bindgen::prelude::*;

#[cfg(feature = "crosscheck")]
pub mod crosscheck;
mod display;
mod live_trace;
mod metrics;
pub mod packed;
mod results;
mod session;
#[cfg(test)]
mod tests;
mod tools;

pub use display::*;
pub use live_trace::*;
pub use metrics::*;
pub use results::*;
pub use session::*;
pub use tools::*;

/// The cross-check digests that the build script computed natively from
/// `src/crosscheck.rs` (docs/20 M2, NFR-MAIN-006).
#[cfg(feature = "crosscheck")]
pub const NATIVE_CROSSCHECK: &str =
    include_str!(concat!(env!("OUT_DIR"), "/native_crosscheck.txt"));

/// The cross-check digests of this build, one `name=hex` per line. In a
/// wasm32 build they come from wasm32 code (`cargo xtask crosscheck`).
#[cfg(feature = "crosscheck")]
#[wasm_bindgen]
pub fn crosscheck_report() -> String {
    crosscheck::report(&crosscheck::run())
}

/// The digests that the build script computed natively.
#[cfg(feature = "crosscheck")]
#[wasm_bindgen]
pub fn crosscheck_native_report() -> String {
    NATIVE_CROSSCHECK.to_owned()
}

/// The text of an error.
fn text(error: impl ToString) -> String {
    error.to_string()
}

/// An error for the web.
fn js_error(error: impl ToString) -> JsValue {
    JsValue::from_str(&error.to_string())
}

/// The score mode of the client: `decimal` when it is absent.
fn score_mode_of(mode: Option<String>) -> Result<oosst_core::settings::ScoreMode, String> {
    mode.map_or(Ok(oosst_core::settings::ScoreMode::default()), |mode| {
        serde_json::from_value(mode.into()).map_err(text)
    })
}

/// The answer of a function with a user input: `{"ok": true, "result": …}` or
/// `{"ok": false, "message": "…"}`.
fn answer(result: Result<impl Serialize, String>) -> String {
    match result {
        Ok(value) => serde_json::json!({"ok": true, "result": value}),
        Err(message) => serde_json::json!({"ok": false, "message": message}),
    }
    .to_string()
}

/// Reads a value from JSON.
fn read<T: DeserializeOwned>(json: &str) -> Result<T, String> {
    serde_json::from_str(json).map_err(text)
}

/// Writes a value as JSON for the web.
fn write(value: &(impl Serialize + ?Sized)) -> Result<String, JsValue> {
    serde_json::to_string(value).map_err(js_error)
}

#[wasm_bindgen]
pub fn core_version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}
