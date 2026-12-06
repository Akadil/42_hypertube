use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

struct Window {
    count: u32,
    reset_at: Instant,
}

/// Fixed-window rate limiter keyed by an arbitrary string (usually
/// client IP plus username or email). One instance lives in AppState.
pub struct RateLimiter {
    windows: Mutex<HashMap<String, Window>>,
}

impl RateLimiter {
    pub fn new() -> Self {
        Self {
            windows: Mutex::new(HashMap::new()),
        }
    }

    /// Returns true when the key is still under `limit` inside the
    /// current window, and records the hit.
    pub fn allow(&self, key: &str, limit: u32, window: Duration) -> bool {
        let mut windows = self.windows.lock().expect("rate limiter mutex");
        let now = Instant::now();
        let entry = windows.entry(key.to_string()).or_insert(Window {
            count: 0,
            reset_at: now + window,
        });
        if now >= entry.reset_at {
            entry.count = 0;
            entry.reset_at = now + window;
        }
        if entry.count >= limit {
            return false;
        }
        entry.count += 1;
        true
    }
}

impl Default for RateLimiter {
    fn default() -> Self {
        Self::new()
    }
}
