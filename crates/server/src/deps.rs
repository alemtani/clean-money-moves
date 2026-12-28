//! What the server draws from the outside world: randomness and the time. Injected so tests
//! are deterministic.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use uuid::Uuid;

/// The current time.
pub trait Clock: Send + Sync {
    /// Milliseconds since the Unix epoch.
    fn now_ms(&self) -> i64;
}

/// New secrets and IDs.
pub trait IdSource: Send + Sync {
    /// 256 random bits for a session token (DESIGN.md §6.3).
    fn token_bytes(&self) -> [u8; 32];
    /// A new player or game ID.
    fn uuid(&self) -> Uuid;
}

#[derive(Clone)]
pub struct Deps {
    pub clock: Arc<dyn Clock>,
    pub ids: Arc<dyn IdSource>,
}

impl Deps {
    /// The real clock, the OS's randomness and random (v4) UUIDs.
    pub fn system() -> Deps {
        Deps {
            clock: Arc::new(SystemClock),
            ids: Arc::new(SystemIds),
        }
    }
}

struct SystemClock;

impl Clock for SystemClock {
    fn now_ms(&self) -> i64 {
        let since_epoch = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("the clock is after 1970");
        i64::try_from(since_epoch.as_millis()).expect("milliseconds fit in an i64")
    }
}

struct SystemIds;

impl IdSource for SystemIds {
    fn token_bytes(&self) -> [u8; 32] {
        let mut bytes = [0; 32];
        getrandom::fill(&mut bytes).expect("the OS has randomness");
        bytes
    }

    fn uuid(&self) -> Uuid {
        Uuid::new_v4()
    }
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;

    fn now_ms() -> i64 {
        i64::try_from(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_millis(),
        )
        .unwrap()
    }

    #[test]
    fn the_system_clock_tells_the_time() {
        let before = now_ms();
        let now = Deps::system().clock.now_ms();
        let after = now_ms();
        assert!(
            before <= now && now <= after,
            "{before} <= {now} <= {after}"
        );
    }

    #[test]
    fn system_tokens_are_random() {
        let ids = Deps::system().ids;
        let (a, b) = (ids.token_bytes(), ids.token_bytes());
        assert_ne!(a, b);
        assert_ne!(a, [0; 32]);
    }

    #[test]
    fn system_uuids_are_random_v4() {
        let ids = Deps::system().ids;
        let (a, b) = (ids.uuid(), ids.uuid());
        assert_ne!(a, b);
        assert_eq!(a.get_version_num(), 4);
    }
}
