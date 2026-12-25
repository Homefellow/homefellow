//! How much memory request bodies may take in one isolate at once. Cloudflare gives an isolate 128 MB, shared
//! by every request it's serving (and, possibly, by several objects), so a body is read only once its estimated
//! cost fits within [`BUDGET`] alongside everything else being read at that moment. A request that can't get
//! room waits for it, up to [`WAIT_MS`], and is then told to try again a little later.
//!
//! What a request holds, for a body of B bytes (a file's request is the only large one):
//!
//! | Where | Held at most | Factor |
//! |---|---|---|
//! | The front Worker, while it reads | the body as read (B), then the copy it passes on (B) | [`FRONT_FACTOR`] = 2 |
//! | The household's object | the copy passed to it (B, until it's read), the body as read (B), the file decoded from it (3/4 B), and the copy of that R2 takes (3/4 B) | [`OBJECT_FACTOR`] = 3.5 |
//!
//! The front Worker gives its room back once it has passed the body on, since from then the object counts the
//! copy it was passed. WebAssembly's memory doesn't shrink, but freed memory is reused, so these are high-water
//! marks per request, not amounts that add up over time. With the largest file the rules allow by default
//! (16 MB, a body of about 22 MB) the object's request costs about 79 MB, within the budget; the deploy
//! configuration's 10 MB files cost about 49 MB.

use std::cell::Cell;
use std::time::Duration;

#[cfg(test)]
use homefellow_protocol::mailbox::Request as _;
use homefellow_protocol::{MailboxError, Moment};

use crate::context::platform_now;

/// The most the bodies being handled in one isolate may cost at once: 80 MB of the isolate's 128 MB, leaving the
/// rest for the runtime, the program (about 1 MB of WebAssembly) and its own bookkeeping.
pub const BUDGET: u64 = 80 * 1024 * 1024;
/// What a body costs in the front Worker, in tenths of its size.
pub const FRONT_FACTOR: u64 = 20;
/// What a body costs in a household's object, in tenths of its size.
pub const OBJECT_FACTOR: u64 = 35;
/// How long a request waits for room before it's told to try again.
pub const WAIT_MS: i64 = 10_000;
/// When a request that got no room is told to try again.
const RETRY_MS: i64 = 5_000;

thread_local! {
    /// What the bodies being read in this isolate cost now.
    static IN_USE: Cell<u64> = const { Cell::new(0) };
}

/// The cost of a body of `bytes` at `factor` tenths.
pub fn cost(factor: u64, bytes: u64) -> u64 {
    bytes.saturating_mul(factor) / 10
}

/// Room held for one body; given back when dropped.
#[derive(Debug)]
pub struct Held(u64);

impl Drop for Held {
    fn drop(&mut self) {
        let held = self.0;
        IN_USE.with(|u| u.set(u.get().saturating_sub(held)));
    }
}

fn try_hold(bytes: u64) -> Option<Held> {
    IN_USE.with(|u| {
        let now = u.get();
        let after = now.checked_add(bytes).filter(|a| *a <= BUDGET)?;
        u.set(after);
        Some(Held(bytes))
    })
}

/// Holds `bytes` of room, waiting up to [`WAIT_MS`] for it.
pub async fn hold(bytes: u64) -> Result<Held, MailboxError> {
    if bytes > BUDGET {
        return Err(MailboxError::Transport {
            message: "a request larger than this mailbox can hold".into(),
        });
    }
    let began = platform_now();
    loop {
        if let Some(h) = try_hold(bytes) {
            return Ok(h);
        }
        let now = platform_now();
        if now.saturating_sub(began) >= WAIT_MS {
            let retry_after = Moment::from_millis(now.saturating_add(RETRY_MS)).map_err(|_| {
                MailboxError::Transport {
                    message: "the clock is outside the moments allowed".into(),
                }
            })?;
            return Err(MailboxError::TooManyTries { retry_after });
        }
        worker::Delay::from(Duration::from_millis(25)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_is_held_up_to_the_budget_and_given_back_when_dropped() {
        let one = try_hold(BUDGET / 2).expect("room for half");
        let two = try_hold(BUDGET / 2).expect("room for the other half");
        assert!(try_hold(1).is_none(), "nothing past the budget");
        drop(one);
        assert!(try_hold(BUDGET / 2 + 1).is_none());
        let three = try_hold(BUDGET / 2).expect("the half given back");
        drop((two, three));
        assert!(try_hold(BUDGET).is_some());
        assert!(try_hold(BUDGET + 1).is_none());
    }

    #[test]
    fn the_largest_default_files_request_fits_and_the_estimate_holds() {
        let config = homefellow_mailbox::Config::default();
        let file = homefellow_mailbox::wire::body_limit(
            homefellow_protocol::mailbox::PutFile::PATH,
            &config,
        );
        assert!(cost(OBJECT_FACTOR, file) <= BUDGET);
        assert!(cost(FRONT_FACTOR, file) <= BUDGET);
        assert_eq!(cost(35, 10), 35);
    }
}
