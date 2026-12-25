//! The `homefellow-node` command itself: setting up, refusing what it should, and running until asked to stop.

use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use homefellow_node::config::NodeConfig;

fn bin() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_homefellow-node"));
    // Nothing from the environment running the tests.
    c.env_remove("HOMEFELLOW_NODE_MASTER_KEY_FILE")
        .env_remove("HOMEFELLOW_NODE_CONFIG")
        .env_remove("CREDENTIALS_DIRECTORY");
    c
}

fn run(c: &mut Command) -> Output {
    c.stdin(Stdio::null()).output().unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

#[test]
fn setting_up_writes_what_running_reads() {
    let dir = tempfile::tempdir().unwrap();
    let key = dir.path().join("master.key");
    let data = dir.path().join("data");
    let config = data.join("node.toml");

    assert!(run(bin().arg("gen-master-key").arg(&key)).status.success());
    let again = run(bin().arg("gen-master-key").arg(&key));
    assert_eq!(again.status.code(), Some(1), "never written over");

    let init = run(bin()
        .arg("init")
        .arg("--data-dir")
        .arg(&data)
        .args(["--name", "Riveras hub"])
        .args(["--ops-bind", "127.0.0.1:0", "--mailbox-bind", "127.0.0.1:0"]));
    assert!(init.status.success(), "{}", text(&init.stderr));
    let said = text(&init.stdout);
    assert!(said.contains("Console token"), "{said}");
    let c = NodeConfig::load(&config).unwrap();
    assert_eq!(c.device_name, "Riveras hub");
    assert_eq!(c.ops.bind, "127.0.0.1:0");
    assert_eq!(c.mailbox.bind, "127.0.0.1:0");
    assert!(c.ops.token_hash.is_some());
    let token = said
        .lines()
        .skip_while(|l| !l.starts_with("Console token"))
        .nth(1)
        .unwrap()
        .trim()
        .to_owned();
    assert!(homefellow_node::ops::verify_token(
        &token,
        c.ops.token_hash.as_deref().unwrap()
    ));

    let twice = run(bin().arg("init").arg("--data-dir").arg(&data));
    assert_eq!(twice.status.code(), Some(1));
    assert!(text(&twice.stderr).contains("--force"));

    // No master key: refused, and nothing opened.
    let keyless = run(bin().arg("run").arg("--config").arg(&config));
    assert_eq!(keyless.status.code(), Some(1));
    assert!(text(&keyless.stderr).contains("master key"));

    // Not running: `status --if-running` says so without opening anything.
    let idle = run(bin()
        .args(["status", "--if-running", "--config"])
        .arg(&config));
    assert_eq!(idle.status.code(), Some(1));

    // Not joined: a backup is refused.
    let backup = run(bin()
        .args(["backup-now", "--config"])
        .arg(&config)
        .env("HOMEFELLOW_NODE_MASTER_KEY_FILE", &key));
    assert_eq!(backup.status.code(), Some(1));
    assert!(text(&backup.stderr).contains("not part of a household"));

    #[cfg(unix)]
    runs_until_sigterm(&config, &key, &data);
}

#[cfg(unix)]
fn runs_until_sigterm(config: &Path, key: &Path, data: &Path) {
    let mut hub = bin()
        .arg("run")
        .arg("--config")
        .arg(config)
        .env("HOMEFELLOW_NODE_MASTER_KEY_FILE", key)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    while !data.join("status.json").exists() {
        assert!(Instant::now() < deadline, "the hub never wrote its status");
        std::thread::sleep(Duration::from_millis(50));
    }
    let status = run(bin()
        .args(["status", "--if-running", "--config"])
        .arg(config));
    assert!(status.status.success(), "{}", text(&status.stderr));
    assert!(text(&status.stdout).contains("Riveras hub (running)"));
    let second = run(bin()
        .arg("run")
        .arg("--config")
        .arg(config)
        .env("HOMEFELLOW_NODE_MASTER_KEY_FILE", key));
    assert_eq!(second.status.code(), Some(1), "one hub per data folder");

    assert!(Command::new("kill")
        .args(["-TERM", &hub.id().to_string()])
        .status()
        .unwrap()
        .success());
    let deadline = Instant::now() + Duration::from_secs(30);
    let exit = loop {
        if let Some(s) = hub.try_wait().unwrap() {
            break s;
        }
        assert!(Instant::now() < deadline, "the hub didn't stop");
        std::thread::sleep(Duration::from_millis(50));
    };
    assert!(exit.success(), "stopped cleanly: {exit:?}");
    let mut log = String::new();
    std::io::Read::read_to_string(&mut hub.stderr.take().unwrap(), &mut log).unwrap();
    assert!(log.contains("stopping"), "{log}");
}

#[test]
fn a_command_line_that_isnt_one_exits_2() {
    for args in [
        vec!["frobnicate"],
        vec!["status", "--colour"],
        vec!["join"],
        vec!["init"],
        vec!["join-near", "--wait-mins", "0"],
    ] {
        let out = run(bin().args(&args));
        assert_eq!(
            out.status.code(),
            Some(2),
            "{args:?}: {}",
            text(&out.stderr)
        );
    }
    assert!(run(bin().arg("version")).status.success());
    let token = run(bin().arg("ops-token"));
    assert!(text(&token.stdout).contains("token_hash = \"sha256:"));
}

#[test]
fn an_api_token_is_printed_once_with_the_block_node_toml_takes() {
    let made = run(bin().arg("api-token").args([
        "--name",
        "home-assistant",
        "--scopes",
        "read:today, write:lists",
    ]));
    assert!(made.status.success(), "{}", text(&made.stderr));
    let said = text(&made.stdout);
    let token = said
        .lines()
        .skip_while(|l| !l.starts_with("API token"))
        .nth(1)
        .unwrap()
        .trim()
        .to_owned();
    assert!(
        token.starts_with(homefellow_node::api::TOKEN_PREFIX),
        "{said}"
    );
    let block: String = said
        .lines()
        .skip_while(|l| !l.starts_with("[[api_tokens]]"))
        .take(4)
        .map(|l| format!("{l}\n"))
        .collect();
    let c = NodeConfig::parse(
        &format!("data_dir = \"/srv/riveras\"\n{block}"),
        Path::new("/"),
    )
    .unwrap();
    assert_eq!(c.api_tokens.len(), 1);
    let t = &c.api_tokens[0];
    assert_eq!(t.name, "home-assistant");
    assert_eq!(t.scopes, vec!["read:today", "write:lists"]);
    assert!(homefellow_node::api::verify_token(&token, &t.hash));
    assert!(!block.contains(&token), "only its hash goes in the file");
    assert!(
        said.contains("[writes]"),
        "a write scope says the guardrail is needed too"
    );

    for bad in [
        vec!["api-token", "--scopes", "read:today"],
        vec!["api-token", "--name", "x"],
    ] {
        assert_eq!(run(bin().args(&bad)).status.code(), Some(2), "{bad:?}");
    }
    let unknown = run(bin().args(["api-token", "--name", "x", "--scopes", "write:everything"]));
    assert_eq!(unknown.status.code(), Some(1));
    assert!(text(&unknown.stderr).contains("write:everything"));
}
