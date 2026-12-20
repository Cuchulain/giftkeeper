//! In-memory login throttling: per (IP, username) and per IP.
//!
//! After [`MAX_FAILURES`] failures inside [`WINDOW`] further attempts are refused until
//! `last_failure + min(MAX_LOCK, BASE_LOCK * 2^(failures - MAX_FAILURES))`.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const MAX_FAILURES: usize = 5;
pub const WINDOW: Duration = Duration::from_secs(15 * 60);
pub const BASE_LOCK: Duration = Duration::from_secs(30);
pub const MAX_LOCK: Duration = Duration::from_secs(15 * 60);
const MAX_KEYS: usize = 50_000;

#[derive(Default)]
pub struct RateLimiter {
    inner: Mutex<HashMap<String, Vec<Instant>>>,
}

fn user_key(ip: &str, username: &str) -> String {
    let uname: String = username.trim().to_lowercase().chars().take(64).collect();
    format!("u|{ip}|{uname}")
}

fn ip_key(ip: &str) -> String {
    format!("i|{ip}")
}

fn lock_remaining(failures: &[Instant], now: Instant) -> Option<Duration> {
    let recent: Vec<Instant> = failures
        .iter()
        .copied()
        .filter(|t| now.duration_since(*t) < WINDOW)
        .collect();
    if recent.len() < MAX_FAILURES {
        return None;
    }
    let exp = (recent.len() - MAX_FAILURES).min(16) as u32;
    let lock = BASE_LOCK
        .saturating_mul(2u32.saturating_pow(exp))
        .min(MAX_LOCK);
    let until = *recent.last()? + lock;
    until.checked_duration_since(now).filter(|d| !d.is_zero())
}

impl RateLimiter {
    pub fn new() -> RateLimiter {
        RateLimiter::default()
    }

    /// Seconds to wait if the attempt must be refused.
    pub fn check(&self, ip: &str, username: &str) -> Option<u64> {
        self.check_at(ip, username, Instant::now())
    }

    pub fn check_at(&self, ip: &str, username: &str, now: Instant) -> Option<u64> {
        let map = self.inner.lock().expect("limiter lock");
        [user_key(ip, username), ip_key(ip)]
            .iter()
            .filter_map(|k| map.get(k).and_then(|f| lock_remaining(f, now)))
            .max()
            .map(|d| d.as_secs() + u64::from(d.subsec_nanos() > 0))
    }

    pub fn record_failure(&self, ip: &str, username: &str) {
        self.record_failure_at(ip, username, Instant::now());
    }

    pub fn record_failure_at(&self, ip: &str, username: &str, now: Instant) {
        let mut map = self.inner.lock().expect("limiter lock");
        if map.len() > MAX_KEYS {
            map.retain(|_, v| v.last().is_some_and(|t| now.duration_since(*t) < WINDOW));
            if map.len() > MAX_KEYS {
                map.clear();
            }
        }
        for k in [user_key(ip, username), ip_key(ip)] {
            let entry = map.entry(k).or_default();
            entry.retain(|t| now.duration_since(*t) < WINDOW);
            entry.push(now);
        }
    }

    /// A successful login clears the (IP, username) counter only; the per-IP counter must
    /// not be resettable by logging in to an account the attacker controls.
    pub fn record_success(&self, ip: &str, username: &str) {
        self.inner
            .lock()
            .expect("limiter lock")
            .remove(&user_key(ip, username));
    }

    /// Drops expired entries (called by the hourly maintenance task).
    pub fn purge(&self) {
        let now = Instant::now();
        self.inner
            .lock()
            .expect("limiter lock")
            .retain(|_, v| v.last().is_some_and(|t| now.duration_since(*t) < WINDOW));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locks_after_five_failures_with_backoff() {
        let rl = RateLimiter::new();
        let t0 = Instant::now();
        for i in 0..4 {
            rl.record_failure_at("1.1.1.1", "Alice", t0 + Duration::from_secs(i));
            assert!(
                rl.check_at("1.1.1.1", "alice", t0 + Duration::from_secs(i))
                    .is_none()
            );
        }
        rl.record_failure_at("1.1.1.1", "alice", t0 + Duration::from_secs(4));
        let wait = rl
            .check_at("1.1.1.1", "ALICE", t0 + Duration::from_secs(5))
            .unwrap();
        assert!((25..=30).contains(&wait), "{wait}");
        // after the lock expires attempts are allowed again, a further failure doubles the lock
        assert!(
            rl.check_at("1.1.1.1", "alice", t0 + Duration::from_secs(40))
                .is_none()
        );
        rl.record_failure_at("1.1.1.1", "alice", t0 + Duration::from_secs(40));
        let wait = rl
            .check_at("1.1.1.1", "alice", t0 + Duration::from_secs(41))
            .unwrap();
        assert!((55..=60).contains(&wait), "{wait}");
    }

    #[test]
    fn per_ip_limit_applies_across_usernames_and_other_ips_are_unaffected() {
        let rl = RateLimiter::new();
        let t0 = Instant::now();
        for i in 0..5 {
            rl.record_failure_at("2.2.2.2", &format!("user{i}"), t0);
        }
        assert!(rl.check_at("2.2.2.2", "someone-else", t0).is_some());
        assert!(rl.check_at("3.3.3.3", "someone-else", t0).is_none());
    }

    #[test]
    fn success_clears_user_counter_but_not_ip_counter() {
        let rl = RateLimiter::new();
        let t0 = Instant::now();
        for _ in 0..5 {
            rl.record_failure_at("4.4.4.4", "bob", t0);
        }
        rl.record_success("4.4.4.4", "bob");
        assert!(
            rl.check_at("4.4.4.4", "bob", t0).is_some(),
            "ip counter stays"
        );
    }

    #[test]
    fn lock_is_capped_and_window_expires() {
        let rl = RateLimiter::new();
        let t0 = Instant::now();
        for i in 0..30 {
            rl.record_failure_at("5.5.5.5", "carl", t0 + Duration::from_secs(i));
        }
        let wait = rl
            .check_at("5.5.5.5", "carl", t0 + Duration::from_secs(30))
            .unwrap();
        assert!(wait <= 900);
        assert!(
            rl.check_at("5.5.5.5", "carl", t0 + Duration::from_secs(60 * 60))
                .is_none()
        );
    }
}
