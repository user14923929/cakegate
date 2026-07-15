//! In-memory session storage.
//!
//! Sessions are short-lived: created when a client requests a challenge,
//! consumed once verified. A background sweep removes stale entries.

use dashmap::DashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct Session {
    pub pow_challenge: String,
    pub pow_difficulty: u8,
    pub honeypot_field_name: String,
    pub created_at: Instant,
    pub verified: bool,
}

pub type SessionStore = Arc<DashMap<Uuid, Session>>;

pub fn new_store() -> SessionStore {
    Arc::new(DashMap::new())
}

/// Removes sessions older than `max_age`. Call periodically from a
/// background task so the store doesn't grow unbounded.
pub fn sweep_expired(store: &SessionStore, max_age: Duration) {
    store.retain(|_, session| session.created_at.elapsed() < max_age);
}
