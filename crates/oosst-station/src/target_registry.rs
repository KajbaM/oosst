//! Custom target registry (FR-SCO-008, docs/07 §3). The station keeps the
//! validated documents of the custom targets in memory, so `target_data`
//! resolves a custom id like a built-in one. It holds configuration only,
//! never session state (A5). The library rows are the source; the targets
//! API updates the registry after each row write.

use std::collections::BTreeMap;
use std::sync::{Arc, PoisonError, RwLock};

static CUSTOM: RwLock<BTreeMap<String, Arc<str>>> = RwLock::new(BTreeMap::new());

/// Replaces all custom targets (at start, from the library rows).
pub fn load(targets: impl IntoIterator<Item = (String, String)>) {
    let mut map = CUSTOM.write().unwrap_or_else(PoisonError::into_inner);
    map.clear();
    for (id, json) in targets {
        map.insert(id, Arc::from(json));
    }
}

/// Adds or replaces one custom target.
pub fn set(id: &str, json: &str) {
    CUSTOM
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(id.to_owned(), Arc::from(json));
}

/// Removes one custom target.
pub fn remove(id: &str) {
    CUSTOM
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(id);
}

/// The document of a custom target.
pub fn get(id: &str) -> Option<Arc<str>> {
    CUSTOM
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(id)
        .cloned()
}
