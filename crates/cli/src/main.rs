//! A device on the command line, for tests and the harness: the same commands as the app, run by the same
//! code (`homefellow_ffi::Session`).
//!
//! ```sh
//! homefellow-cli <folder> '{"do":"status"}'     # one command; prints its reply
//! homefellow-cli <folder> < commands.jsonl       # one command per line; one reply per line
//! ```
//!
//! The exit status is 0 if every command succeeded, 1 if any failed, 2 for bad usage or a folder that won't
//! open. **Keys are kept in plain files in the folder:** this device is for tests only.

use std::io::{BufRead, Read, Write};
use std::path::Path;
use std::process::ExitCode;

use homefellow_ffi::{Failure, Session, MAX_COMMAND_BYTES};

fn succeeded(reply: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(reply)
        .ok()
        .and_then(|r| r.get("ok").and_then(|v| v.as_bool()))
        == Some(true)
}

/// Runs one command and prints its reply on one line. Returns whether it succeeded.
fn answer(session: &mut Session, command: &str, out: &mut impl Write) -> bool {
    let reply = session.run(command);
    say(out, &reply);
    succeeded(&reply)
}

fn say(out: &mut impl Write, reply: &str) {
    // A closed pipe only means nobody is reading any more.
    let _ = writeln!(out, "{reply}");
    let _ = out.flush();
}

/// Runs each line of standard input as a command. Returns whether every one succeeded.
fn each_line(session: &mut Session, out: &mut impl Write) -> bool {
    let stdin = std::io::stdin();
    let mut input = stdin.lock();
    // Read at most one command's worth plus the newline at a time, so a line with no end can't fill memory.
    let limit = (MAX_COMMAND_BYTES + 1) as u64;
    let mut all_ok = true;
    let mut line = Vec::new();
    let mut skipping = false;
    loop {
        line.clear();
        match Read::by_ref(&mut input)
            .take(limit)
            .read_until(b'\n', &mut line)
        {
            Ok(0) => return all_ok,
            Ok(_) => {}
            Err(e) => {
                eprintln!("reading standard input: {e}");
                return false;
            }
        }
        let ended = line.last() == Some(&b'\n');
        if skipping {
            // The rest of a line already answered as too long.
            skipping = !ended;
            continue;
        }
        if !ended && line.len() as u64 >= limit {
            say(
                out,
                &Failure::arg(format!("a command is at most {MAX_COMMAND_BYTES} bytes"))
                    .to_json()
                    .to_string(),
            );
            all_ok = false;
            skipping = true;
            continue;
        }
        let text = String::from_utf8_lossy(&line);
        let text = text.trim();
        if !text.is_empty() {
            all_ok &= answer(session, text, out);
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let (folder, one) = match args.as_slice() {
        [_, folder] => (folder, None),
        [_, folder, command] => (folder, Some(command)),
        _ => {
            eprintln!("usage: homefellow-cli <folder> ['<json command>']  (without a command, one per line on standard input)");
            return ExitCode::from(2);
        }
    };
    let mut session = match Session::open(Path::new(folder)) {
        Ok(s) => s,
        Err(f) => {
            eprintln!("can't open {folder}: {}: {}", f.code.as_str(), f.message);
            return ExitCode::from(2);
        }
    };
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    let all_ok = match one {
        Some(command) => answer(&mut session, command, &mut out),
        None => each_line(&mut session, &mut out),
    };
    if all_ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}
