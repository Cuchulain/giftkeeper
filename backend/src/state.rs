use std::sync::Arc;

use sqlx::SqlitePool;

use crate::auth::password;
use crate::auth::ratelimit::RateLimiter;
use crate::config::Config;

#[derive(Clone)]
pub struct AppState {
    pub pool: SqlitePool,
    pub config: Arc<Config>,
    pub limiter: Arc<RateLimiter>,
    /// Encrypts sync cursors; the key exists only in this process.
    pub cursors: Arc<crate::cursor::CursorCodec>,
    /// Valid Argon2id hash of a random password; verified against for unknown users so that
    /// the response time does not reveal whether a username exists.
    pub dummy_hash: Arc<String>,
}

impl AppState {
    pub fn new(pool: SqlitePool, config: Config) -> AppState {
        AppState {
            pool,
            config: Arc::new(config),
            limiter: Arc::new(RateLimiter::new()),
            cursors: Arc::new(crate::cursor::CursorCodec::new()),
            dummy_hash: Arc::new(
                password::hash_password(&crate::util::random_token())
                    .expect("argon2 hashing works"),
            ),
        }
    }
}
