//! One line per event on standard error, which the journal or Docker keeps with its time. Never a key, a token,
//! an invite or anything of the household's but its name.

use std::io::Write as _;
use std::sync::atomic::{AtomicBool, Ordering};

static QUIET: AtomicBool = AtomicBool::new(false);

/// Silences the log (the tests' own devices are noisy enough).
pub fn set_quiet(quiet: bool) {
    QUIET.store(quiet, Ordering::Relaxed);
}

/// Writes `<level> <message>` on one line.
pub fn write(level: &str, message: std::fmt::Arguments<'_>) {
    if QUIET.load(Ordering::Relaxed) {
        return;
    }
    let stderr = std::io::stderr();
    let mut out = stderr.lock();
    // A closed standard error only means nobody is reading.
    let _ = writeln!(out, "{level:<5} {message}");
}
