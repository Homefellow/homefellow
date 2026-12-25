//! The command-line device as the harness runs it: one command as an argument, or lines on standard input.

use std::io::Write;
use std::process::{Command, Stdio};

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_homefellow-cli"))
}

#[test]
fn one_command_or_one_per_line() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("device");
    let out = cli().arg(&folder).arg(r#"{"do":"ping"}"#).output().unwrap();
    assert!(out.status.success());
    // Compared as JSON: the order a reply's keys are written in means nothing.
    let reply: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(reply, serde_json::json!({"ok": true, "pong": true}));

    let mut child = cli()
        .arg(&folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"{\"do\":\"status\"}\n\n{\"do\":\"fly\"}\n")
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(
        out.status.code(),
        Some(1),
        "a failed command makes the exit status 1"
    );
    let replies: Vec<serde_json::Value> = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(replies.len(), 2);
    assert_eq!(replies[0]["state"], "not_set_up");
    assert_eq!(replies[1]["error"], "unknown_command");
}

#[test]
fn bad_usage_and_an_endless_line_are_refused() {
    assert_eq!(cli().output().unwrap().status.code(), Some(2));
    let dir = tempfile::tempdir().unwrap();
    let mut child = cli()
        .arg(dir.path().join("d"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(&vec![b'x'; homefellow_ffi::MAX_COMMAND_BYTES + 10]);
        let _ = stdin.write_all(b"\n{\"do\":\"ping\"}\n");
    });
    let out = child.wait_with_output().unwrap();
    writer.join().unwrap();
    let replies: Vec<serde_json::Value> = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(replies.len(), 2);
    assert_eq!(replies[0]["error"], "bad_argument");
    assert_eq!(replies[1]["pong"], true);
}
