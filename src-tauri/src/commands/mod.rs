//! Thin IPC layer. Logic lives in `git`, `scanner` and `store`.

pub mod repos;
pub mod settings;

use std::sync::Mutex;

use crate::store::Store;

pub struct AppState {
    pub store: Store,
    /// Only one scan runs at a time; later requests wait for it.
    pub scanning: Mutex<()>,
}
