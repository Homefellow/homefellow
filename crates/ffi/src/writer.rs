//! A transfer may be waiting on a remote mailbox for seconds. Only ordinary
//! household edits may use that time. The reader stays a separate projection.
use homefellow_commands::{command_kind, native_policy, CommandKind, Effect};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

#[derive(Debug, PartialEq, Default)]
enum Phase {
    #[default]
    Idle,
    Exclusive,
    Transfer,
    Waiting,
    BetweenEntries,
}

#[derive(Debug, Default)]
struct State {
    phase: Phase,
    pending_edits: usize,
}

#[derive(Debug, Default)]
pub(crate) struct Writer {
    state: Mutex<State>,
    changed: Condvar,
}

struct Restore<'a>(&'a Writer, Phase);

impl Drop for Restore<'_> {
    fn drop(&mut self) {
        self.0.lock().phase = std::mem::take(&mut self.1);
        self.0.changed.notify_all();
    }
}

pub(crate) fn transfer(name: &str) -> bool {
    matches!(name, "sync" | "send_files" | "fetch_files" | "fetch_file")
}

fn household(name: &str) -> bool {
    command_kind(name) == Some(CommandKind::Write)
        && native_policy(name).is_some_and(|p| p.effect == Effect::Household)
}

impl Writer {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn run<T>(
        &self,
        name: Option<&str>,
        primary: impl FnOnce() -> T,
        edit: impl FnOnce() -> T,
    ) -> T {
        let mut state = self.lock();
        let local = name.is_some_and(household);
        loop {
            match state.phase {
                Phase::Idle => break,
                // Keep this guard for the whole edit. A second edit waits
                // its turn and a returning response cannot overtake it.
                Phase::Waiting if local => return edit(),
                Phase::BetweenEntries if local => {
                    // Grant just one edit before the next received entry.
                    // The transfer reacquires the lock after the edit exits.
                    state.phase = Phase::Transfer;
                    self.changed.notify_all();
                    return edit();
                }
                _ => {
                    if local {
                        state.pending_edits += 1;
                    }
                    state = self
                        .changed
                        .wait(state)
                        .unwrap_or_else(PoisonError::into_inner);
                    if local {
                        state.pending_edits -= 1;
                    }
                }
            }
        }
        state.phase = if name.is_some_and(transfer) {
            Phase::Transfer
        } else {
            Phase::Exclusive
        };
        drop(state);
        let _restore = Restore(self, Phase::Idle);
        primary()
    }

    #[cfg(test)]
    pub fn has_waiting_edit(&self) -> bool {
        self.lock().pending_edits > 0
    }

    /// A mailbox page can contain thousands of entries. Yield only to an
    /// already waiting editor, and revalidate before taking another entry.
    pub fn between_entries(&self, store: &homefellow_core::Store) -> homefellow_core::Result<()> {
        use homefellow_core::{CoreError, Refusal};
        let mut state = self.lock();
        if state.phase != Phase::Transfer || state.pending_edits == 0 {
            return Ok(());
        }
        let before = store.device_access()?;
        state.phase = Phase::BetweenEntries;
        self.changed.notify_all();
        let state = self
            .changed
            .wait_while(state, |s| s.phase == Phase::BetweenEntries)
            .unwrap_or_else(PoisonError::into_inner);
        debug_assert_eq!(state.phase, Phase::Transfer);
        drop(state);
        if store.device_access()? != before {
            return Err(CoreError::Refused(Refusal::RecordChanged));
        }
        Ok(())
    }

    /// The request has been prepared. Reacquire exclusive access before
    /// returning even a refusal to the device's response checks.
    pub fn exchange<T>(&self, send: impl FnOnce() -> T) -> T {
        let mut state = self.lock();
        let _resume = if state.phase == Phase::Transfer {
            state.phase = Phase::Waiting;
            self.changed.notify_all();
            Some(Restore(self, Phase::Transfer))
        } else {
            None
        };
        drop(state);
        send()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::panic::catch_unwind;

    #[test]
    fn only_household_edits_and_background_transfers_can_overlap() {
        for name in ["sync", "send_files", "fetch_files", "fetch_file"] {
            assert!(crate::is_transfer(name.into()));
            assert!(!crate::is_read(name.into()));
            assert!(!household(name));
        }
        for name in [
            "set_device_person",
            "recover",
            "forget",
            "invite",
            "ask_step",
            "not_a_command",
        ] {
            assert!(!transfer(name));
            assert!(!household(name));
        }
        assert!(household("save_service"));
        assert!(household("undo"));
    }

    #[test]
    fn after_an_unwind_the_next_command_can_still_enter() {
        let writer = Writer::default();
        let result = catch_unwind(|| {
            writer.run(
                Some("sync"),
                || {
                    writer.exchange(|| {
                        writer.run(Some("save_service"), || unreachable!(), || panic!("edit"))
                    })
                },
                || unreachable!(),
            )
        });
        assert!(result.is_err());
        assert_eq!(writer.lock().phase, Phase::Idle);
        assert_eq!(
            writer.run(None, || "restored", || unreachable!()),
            "restored"
        );
    }
}
