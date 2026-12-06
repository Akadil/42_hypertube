use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

/// Prune expired windows once the table reaches this many entries.
const PRUNE_THRESHOLD: usize = 1024;
/// Hard cap on tracked keys so a flood of distinct keys cannot exhaust memory.
const MAX_TRACKED_KEYS: usize = 16_384;

struct Window {
    count: u32,
    reset_at: Instant,
}

/// Fixed-window rate limiter keyed by an arbitrary string (usually
/// action plus client IP and username or email). One instance lives in AppState.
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
        let mut windows = self
            .windows
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let now = Instant::now();
        if windows.len() >= PRUNE_THRESHOLD {
            windows.retain(|_, entry| now < entry.reset_at);
        }
        if !windows.contains_key(key) && windows.len() >= MAX_TRACKED_KEYS {
            return false;
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_limit_and_resets_after_window() {
        let limiter = RateLimiter::new();
        let window = Duration::from_millis(20);
        assert!(limiter.allow("login:1.2.3.4:ada", 2, window));
        assert!(limiter.allow("login:1.2.3.4:ada", 2, window));
        assert!(!limiter.allow("login:1.2.3.4:ada", 2, window));
        // Distinct key is unaffected.
        assert!(limiter.allow("forgot:1.2.3.4:ada", 2, window));
        std::thread::sleep(Duration::from_millis(25));
        assert!(limiter.allow("login:1.2.3.4:ada", 2, window));
    }

    #[test]
    fn prunes_expired_entries() {
        let limiter = RateLimiter::new();
        let expired = Duration::from_millis(1);
        for i in 0..PRUNE_THRESHOLD {
            assert!(limiter.allow(&format!("k:{i}"), 5, expired));
        }
        std::thread::sleep(Duration::from_millis(5));
        assert!(limiter.allow("fresh", 5, Duration::from_secs(60)));
        assert_eq!(limiter.windows.lock().unwrap().len(), 1);
    }
}
