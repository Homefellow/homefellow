//! `homefellow-node`: the Homefellow home hub (docs/home-node.md).
//!
//! ```text
//! homefellow-node init --data-dir /var/lib/homefellow [--config <file>] [--name "Home hub"] [--master-key-out <file>]
//!                      [--ops-bind 127.0.0.1:7420] [--mailbox-bind 127.0.0.1:7421]
//! homefellow-node join --invite <link or code> [--name <name>] [--config <file>]
//! homefellow-node join-near [--name <name>] [--config <file>] [--relay <url|none>] [--wait-mins 10]
//! homefellow-node run [--config <file>]
//! homefellow-node backup-now [--config <file>]
//! homefellow-node status [--config <file>] [--json] [--if-running]
//! homefellow-node verify-backup <snapshot folder>
//! homefellow-node restore --snapshot <folder> [--config <file>] [--words-file <file>]
//! homefellow-node ops-token
//! homefellow-node api-token --name <name> --scopes read:today,write:lists
//! homefellow-node gen-master-key <file>
//! ```
//!
//! Every command that opens the household takes `--dev-file-keys` to keep keys in plain files (a throwaway test
//! hub only); otherwise the master key comes from `HOMEFELLOW_NODE_MASTER_KEY_FILE` or the systemd credential
//! `master_key`. The configuration is `--config`, else `HOMEFELLOW_NODE_CONFIG`, else /etc/homefellow/node.toml.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::{Duration, Instant};

use homefellow_core::{Device, Status, StoreOptions};
use homefellow_near::{EndpointOptions, RelayChoice};
use homefellow_node::api::{self, ApiServer, ApiState};
use homefellow_node::ask::AskJobs;
use homefellow_node::backup::{self, BackupOutcome, Vault};
use homefellow_node::config::{self, NodeConfig};
use homefellow_node::connectors::caldav::CalendarFeeds;
use homefellow_node::connectors::immich::ImmichBridge;
use homefellow_node::context::HubContext;
use homefellow_node::keystore::{
    EncryptedFileKeyStore, HubItem, KeyMode, MasterKey, SharedKeyStore,
};
use homefellow_node::member::{self, DataDirLock, MailboxCounters};
use homefellow_node::ops::{self, OpsServer, OpsState};
use homefellow_node::pairing::{self, PairingEvent};
use homefellow_node::supervisor::{
    self, Control, HealthHandle, NodeHealth, Supervisor, SupervisorOptions,
};
use homefellow_node::tunnel::{self, TunnelHealth, TunnelServer};
use homefellow_node::webhooks::Webhooks;
use homefellow_node::{NodeError, NodeResult, VERSION};

const USAGE: &str = "\
homefellow-node: the Homefellow home hub (docs/home-node.md)

Setting up:
  init --data-dir <dir> [--config <file>] [--name <name>] [--master-key-out <file>]
       [--ops-bind <addr:port>] [--mailbox-bind <addr:port>] [--force]
  gen-master-key <file>
  ops-token
  api-token --name <name> --scopes <scope,scope,...>

Joining the household (as a device that isn't a grown-up's):
  join --invite <link or code> [--name <name>] [--config <file>]
  join-near [--name <name>] [--config <file>] [--relay <url|none>] [--wait-mins <n>]

Running:
  run [--config <file>]
  status [--config <file>] [--json] [--if-running]
  backup-now [--config <file>]

Backups:
  verify-backup <snapshot folder>
  restore --snapshot <folder> [--config <file>] [--words-file <file>]

Commands that open the household also take --dev-file-keys (plain key files: a test hub only).
The master key comes from HOMEFELLOW_NODE_MASTER_KEY_FILE or the systemd credential master_key.
The configuration is --config, else HOMEFELLOW_NODE_CONFIG, else /etc/homefellow/node.toml.";

/// The command line after the command's name.
struct Args {
    positional: Vec<String>,
    options: BTreeMap<String, String>,
    flags: BTreeSet<String>,
}

impl Args {
    fn parse(raw: &[String], flags: &[&str], options: &[&str]) -> Result<Args, String> {
        let mut a = Args {
            positional: Vec::new(),
            options: BTreeMap::new(),
            flags: BTreeSet::new(),
        };
        let mut it = raw.iter();
        while let Some(arg) = it.next() {
            let Some(name) = arg.strip_prefix("--") else {
                a.positional.push(arg.clone());
                continue;
            };
            let (name, inline) = match name.split_once('=') {
                Some((n, v)) => (n, Some(v.to_owned())),
                None => (name, None),
            };
            if flags.contains(&name) && inline.is_none() {
                a.flags.insert(name.to_owned());
            } else if options.contains(&name) {
                let value = match inline {
                    Some(v) => v,
                    None => it
                        .next()
                        .cloned()
                        .ok_or_else(|| format!("--{name} needs a value"))?,
                };
                a.options.insert(name.to_owned(), value);
            } else {
                return Err(format!("unknown option --{name}"));
            }
        }
        Ok(a)
    }
    fn get(&self, name: &str) -> Option<&str> {
        self.options.get(name).map(String::as_str)
    }
    fn flag(&self, name: &str) -> bool {
        self.flags.contains(name)
    }
}

enum Failure {
    Usage(String),
    Node(NodeError),
}

impl From<NodeError> for Failure {
    fn from(e: NodeError) -> Self {
        Failure::Node(e)
    }
}

impl From<homefellow_core::SyncError> for Failure {
    fn from(e: homefellow_core::SyncError) -> Self {
        Failure::Node(e.into())
    }
}

type CliResult = Result<(), Failure>;

fn main() -> ExitCode {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let Some((command, rest)) = raw.split_first() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let result = match command.as_str() {
        "init" => init(rest),
        "join" => join(rest),
        "join-near" => join_near(rest),
        "run" => run(rest),
        "backup-now" => backup_now(rest),
        "status" => status(rest),
        "verify-backup" => verify_backup(rest),
        "restore" => restore(rest),
        "ops-token" => ops_token(rest),
        "api-token" => api_token(rest),
        "gen-master-key" => gen_master_key(rest),
        "version" | "--version" | "-V" => {
            println!("homefellow-node {VERSION}");
            Ok(())
        }
        "help" | "--help" | "-h" => {
            println!("{USAGE}");
            Ok(())
        }
        other => Err(Failure::Usage(format!("unknown command {other:?}"))),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(Failure::Usage(m)) => {
            eprintln!("{m}\n\n{USAGE}");
            ExitCode::from(2)
        }
        Err(Failure::Node(e)) => {
            eprintln!("homefellow-node: {e}");
            ExitCode::from(1)
        }
    }
}

fn usage(m: impl Into<String>) -> Failure {
    Failure::Usage(m.into())
}

fn parse(rest: &[String], flags: &[&str], options: &[&str]) -> Result<Args, Failure> {
    Args::parse(rest, flags, options).map_err(Failure::Usage)
}

fn load_config(a: &Args) -> NodeResult<NodeConfig> {
    NodeConfig::load(&NodeConfig::path_from(a.get("config")))
}

/// The household on this hub, opened under the data folder's lock.
struct Opened {
    device: Device,
    counters: Arc<MailboxCounters>,
    keys: SharedKeyStore,
    /// The tunnel's key, when `[tunnel]` is on.
    tunnel_key: Option<zeroize::Zeroizing<[u8; 32]>>,
    _lock: DataDirLock,
}

fn open(cfg: &NodeConfig, dev_file_keys: bool) -> NodeResult<Opened> {
    let lock = DataDirLock::acquire(&cfg.data_dir)?;
    let mode = KeyMode::choose(dev_file_keys)?;
    if mode.is_plain() {
        eprintln!(
            "warning: keys are kept in plain files (--dev-file-keys). Use this only for a throwaway test hub."
        );
    }
    let store = EncryptedFileKeyStore::open(cfg.keys_dir(), mode)?;
    let tunnel_key = if cfg.tunnel.enabled {
        Some(store.hub_secret(HubItem::TunnelKey)?)
    } else {
        None
    };
    let keys = SharedKeyStore::new(Box::new(store));
    let counters = Arc::new(MailboxCounters::default());
    let device = member::open_device(
        &cfg.data_dir,
        Box::new(keys.clone()),
        member::http_connector(counters.clone()),
        StoreOptions::default(),
    )?;
    Ok(Opened {
        device,
        counters,
        keys,
        tunnel_key,
        _lock: lock,
    })
}

fn household_name(device: &Device) -> String {
    device
        .store()
        .household()
        .ok()
        .flatten()
        .and_then(|h| h.name)
        .unwrap_or_else(|| "the household".to_owned())
}

// ----- setting up -----

fn init(rest: &[String]) -> CliResult {
    let a = parse(
        rest,
        &["force"],
        &[
            "data-dir",
            "config",
            "name",
            "master-key-out",
            "ops-bind",
            "mailbox-bind",
        ],
    )?;
    let data_dir = a
        .get("data-dir")
        .ok_or_else(|| usage("init needs --data-dir"))?;
    let data_dir = std::path::absolute(data_dir)
        .map_err(|e| NodeError::io(format!("reading {data_dir}"), e))?;
    let config_path = match a.get("config") {
        Some(c) => PathBuf::from(c),
        None => data_dir.join("node.toml"),
    };
    if config_path.exists() && !a.flag("force") {
        return Err(NodeError::Config(format!(
            "{} is already there; pass --force to replace it (with a new console token)",
            config_path.display()
        ))
        .into());
    }
    let name = a.get("name").unwrap_or("Home hub");
    let (token, hash) = ops::new_token();
    let binds = config::Binds {
        ops: a.get("ops-bind").unwrap_or(config::DEFAULT_OPS_BIND),
        mailbox: a
            .get("mailbox-bind")
            .unwrap_or(config::DEFAULT_MAILBOX_BIND),
    };
    config::parse_bind("--ops-bind", binds.ops)?;
    config::parse_bind("--mailbox-bind", binds.mailbox)?;
    let text = config::template(&data_dir, name, &hash, binds);
    // Checked before anything is written.
    NodeConfig::parse(&text, config_path.parent().unwrap_or(Path::new(".")))?;
    homefellow_node_make_dir(&data_dir)?;
    if let Some(dir) = config_path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)
            .map_err(|e| NodeError::io(format!("making {}", dir.display()), e))?;
    }
    std::fs::write(&config_path, text)
        .map_err(|e| NodeError::io(format!("writing {}", config_path.display()), e))?;
    println!("Wrote {}.", config_path.display());
    match a.get("master-key-out") {
        Some(p) => {
            MasterKey::write_new(Path::new(p))?;
            println!(
                "Wrote a new master key to {p}. Keep a copy somewhere safe, away from the data folder: without it \
                 the hub's keys can't be opened (the hub would need a new invite)."
            );
            println!("Point HOMEFELLOW_NODE_MASTER_KEY_FILE at it, or load it as the systemd credential master_key.");
        }
        None => {
            println!(
                "Make a master key, kept away from the data folder (a systemd credential or Docker secret):\n  \
                 homefellow-node gen-master-key /etc/homefellow/master.key\n\
                 and point HOMEFELLOW_NODE_MASTER_KEY_FILE at it."
            );
        }
    }
    println!();
    println!("Console token (shown only now; keep it in a password manager):");
    println!("  {}", token.as_str());
    println!(
        "The console is at http://{}/ (any user name, the token as the password).",
        binds.ops
    );
    println!();
    println!("Next, join the household as a device that isn't a grown-up's:");
    println!(
        "  homefellow-node join --config {} --invite \"<link from Invite someone, then A child's device>\"",
        config_path.display()
    );
    println!(
        "  or: homefellow-node join-near --config {}",
        config_path.display()
    );
    println!(
        "then: homefellow-node run --config {}",
        config_path.display()
    );
    Ok(())
}

fn homefellow_node_make_dir(dir: &Path) -> NodeResult<()> {
    // The data folder holds the household: readable only by the hub's user.
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder
        .create(dir)
        .map_err(|e| NodeError::io(format!("making {}", dir.display()), e))
}

fn ops_token(rest: &[String]) -> CliResult {
    parse(rest, &[], &[])?;
    let (token, hash) = ops::new_token();
    println!("Console token (shown only now): {}", token.as_str());
    println!("Put this in node.toml under [ops], then restart the hub:");
    println!("token_hash = \"{hash}\"");
    Ok(())
}

fn api_token(rest: &[String]) -> CliResult {
    let a = parse(rest, &[], &["name", "scopes"])?;
    let name = a
        .get("name")
        .ok_or_else(|| usage("api-token needs --name (what uses it, such as home-assistant)"))?;
    let scopes: Vec<String> = a
        .get("scopes")
        .ok_or_else(|| {
            usage(format!(
                "api-token needs --scopes, from {}",
                config::API_SCOPES.join(", ")
            ))
        })?
        .split(',')
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .collect();
    let (token, hash) = api::new_token();
    let snippet = format!(
        "[[api_tokens]]\nname = {}\nhash = \"{hash}\"\nscopes = [{}]\n",
        serde_json::to_string(name).unwrap_or_default(),
        scopes
            .iter()
            .map(|s| serde_json::to_string(s).unwrap_or_default())
            .collect::<Vec<_>>()
            .join(", ")
    );
    // The snippet is checked as node.toml would check it before anything is printed.
    NodeConfig::parse(&format!("data_dir = \"/\"\n{snippet}"), Path::new("/"))?;
    println!("API token (shown only now; keep it where the program that uses it keeps secrets):");
    println!("  {}", token.as_str());
    println!("Put this in node.toml, then restart the hub:");
    println!();
    print!("{snippet}");
    if scopes.iter().any(|s| s.starts_with("write:")) {
        println!();
        println!(
            "Writes also need the hub's own [writes] guardrail on (lists = true, todos = true) in node.toml."
        );
    }
    Ok(())
}

fn gen_master_key(rest: &[String]) -> CliResult {
    let a = parse(rest, &[], &[])?;
    let [path] = a.positional.as_slice() else {
        return Err(usage("gen-master-key needs the file to write"));
    };
    MasterKey::write_new(Path::new(path))?;
    println!(
        "Wrote a new master key to {path}. Keep a copy somewhere safe, away from the data folder."
    );
    Ok(())
}

// ----- joining -----

fn join(rest: &[String]) -> CliResult {
    let a = parse(rest, &["dev-file-keys"], &["invite", "name", "config"])?;
    let invite = a
        .get("invite")
        .ok_or_else(|| usage("join needs --invite <link or code>"))?;
    let cfg = load_config(&a)?;
    let mut opened = open(&cfg, a.flag("dev-file-keys"))?;
    let name = a.get("name").unwrap_or(cfg.device_name.trim()).to_owned();
    let report = member::join_with_invite(&mut opened.device, invite, &name)?;
    println!(
        "Joined {} as {name:?}, a device that isn't a grown-up's.",
        household_name(&opened.device)
    );
    if report.stopped == Some(homefellow_core::Stop::WaitingForCopy) {
        println!("It's waiting for another device in the home to send a copy; `run` picks it up.");
    }
    println!(
        "Now start it: homefellow-node run --config {}",
        NodeConfig::path_from(a.get("config")).display()
    );
    Ok(())
}

fn join_near(rest: &[String]) -> CliResult {
    let a = parse(
        rest,
        &["dev-file-keys"],
        &["name", "config", "relay", "wait-mins"],
    )?;
    let wait = match a.get("wait-mins") {
        Some(m) => m
            .parse::<u64>()
            .ok()
            .filter(|m| (1..=60).contains(m))
            .ok_or_else(|| usage("--wait-mins is 1 to 60"))?,
        None => 10,
    };
    let relay = RelayChoice::from_option(a.get("relay")).map_err(|e| usage(e.to_string()))?;
    let cfg = load_config(&a)?;
    let mut opened = open(&cfg, a.flag("dev-file-keys"))?;
    if !pairing::can_pair(&opened.device)? {
        return Err(NodeError::GrownUpsDevice.into());
    }
    let name = a.get("name").unwrap_or(cfg.device_name.trim()).to_owned();
    let endpoint = EndpointOptions {
        relay,
        ..EndpointOptions::default()
    };
    let mut last_percent = None;
    let joined = pairing::join_near(
        &mut opened.device,
        &name,
        endpoint,
        Duration::from_secs(wait * 60),
        &cfg.temp_dir(),
        &mut |e| match e {
            PairingEvent::Code(code) => {
                if let Ok(qr) = pairing::qr_for_terminal(&code) {
                    println!("{qr}");
                }
                println!(
                    "On a grown-up's phone, go to Settings, then Devices, then Add a device side by side, and \
                     scan this code. When it asks whose it is, choose The household's, shared."
                );
                println!("The code as text: {code}");
                println!("Waiting up to {wait} minutes…");
            }
            PairingEvent::Connected => println!("A phone connected."),
            PairingEvent::Digits(d) => {
                println!("Check the phone shows {d}, then add this hub there.")
            }
            PairingEvent::Copy { have, total } => {
                let percent = (have * 100).checked_div(total).unwrap_or(0);
                if last_percent != Some(percent / 10) {
                    last_percent = Some(percent / 10);
                    println!("Receiving the household… {percent}%");
                }
            }
            PairingEvent::Loading => println!("Loading the household…"),
            PairingEvent::Photos { done, of } => println!("Photos: {done} of {of}"),
        },
    )?;
    println!(
        "Joined {}{}. Now start it: homefellow-node run --config {}",
        household_name(&opened.device),
        if joined.refill { " (refilled)" } else { "" },
        NodeConfig::path_from(a.get("config")).display()
    );
    Ok(())
}

// ----- running -----

fn run(rest: &[String]) -> CliResult {
    let a = parse(rest, &["dev-file-keys"], &["config"])?;
    let cfg = load_config(&a)?;
    let mut opened = open(&cfg, a.flag("dev-file-keys"))?;
    member::refuse_grown_ups(&mut opened.device)?;
    let control = Control::new();
    supervisor::stop_on_signals(control.clone())?;
    let health = HealthHandle::default();

    #[cfg(feature = "embedded-mailbox")]
    let mailbox = if cfg.mailbox.enabled {
        let m = homefellow_node::mailbox::EmbeddedMailbox::from_config(&cfg)?;
        let addr = m.addr().map(|a| a.to_string()).unwrap_or_default();
        eprintln!("info  mailbox listening on {addr}");
        health.update(|h| h.mailbox = Some(addr));
        Some(m)
    } else {
        None
    };
    #[cfg(not(feature = "embedded-mailbox"))]
    if cfg.mailbox.enabled {
        return Err(NodeError::Config(
            "[mailbox] enabled = true, but this build has no embedded mailbox (feature embedded-mailbox)".into(),
        )
        .into());
    }

    let vault = Vault::new(cfg.vault());
    let ctx = HubContext::new(
        cfg.store_path(),
        StoreOptions::default(),
        opened.keys.clone(),
        control.clone(),
        health.clone(),
    );
    let photos = if cfg.immich.enabled {
        let bridge = ImmichBridge::start(&cfg, ctx.clone())?;
        eprintln!("info  photos from Immich: on");
        Some(bridge)
    } else {
        None
    };
    let ask = if cfg.ask.enabled {
        let jobs = AskJobs::start(&cfg, ctx.clone())?;
        eprintln!("info  Ask on the hub: on ({})", cfg.ask.model);
        Some(jobs)
    } else {
        None
    };
    // One state for the API and the tunnel: the same nonces remembered, whichever way a request comes.
    let api_state =
        Arc::new(ApiState::from_config(&cfg, ctx.clone(), photos.clone()).with_ask(ask.clone()));
    let api_server = if cfg.api.enabled {
        let server = ApiServer::start_shared(&cfg.api.bind, api_state.clone())?;
        eprintln!("info  hub API at http://{}/", server.addr());
        Some(server)
    } else {
        if !cfg.tunnel.enabled && (photos.is_some() || ask.is_some() || !cfg.api_tokens.is_empty())
        {
            eprintln!(
                "warn  [api] and [tunnel] are off: photos, Ask and API tokens are set up but nothing can reach them"
            );
        }
        None
    };
    let tunnel_server = match &opened.tunnel_key {
        Some(key) => {
            let server = TunnelServer::start(&cfg.tunnel, key, api_state.clone())?;
            eprintln!("info  away from home at {}", server.address());
            Some(server)
        }
        None => None,
    };
    let feeds = if cfg.calendars.is_empty() {
        None
    } else {
        if !cfg.writes.calendars {
            eprintln!(
                "warn  calendar feeds are read but not written into the household: [writes] calendars = false"
            );
        }
        Some(CalendarFeeds::start(&cfg, ctx.clone())?)
    };
    let webhooks = Webhooks::configure(&cfg, ctx.clone(), &mut opened.device)?;
    let console = if cfg.ops.enabled {
        let server = OpsServer::start(
            &cfg.ops.bind,
            OpsState {
                health: health.clone(),
                control: control.clone(),
                token_hash: cfg.ops.token_hash.clone().unwrap_or_default(),
                vault: Some(vault.clone()),
            },
        )?;
        eprintln!("info  console at http://{}/", server.addr());
        Some(server)
    } else {
        None
    };
    let Opened {
        device,
        counters,
        keys: _,
        tunnel_key: _,
        _lock,
    } = opened;
    let result = Supervisor::new(
        device,
        vault,
        counters,
        health,
        control,
        SupervisorOptions::from_config(&cfg),
    )
    .and_then(|mut s| {
        if let Some(w) = &webhooks {
            s.add_tick_hook(w.tick_hook());
        }
        s.run()
    });
    if let Some(c) = console {
        c.stop();
    }
    if let Some(t) = tunnel_server {
        t.stop();
    }
    if let Some(a) = api_server {
        a.stop();
    }
    if let Some(a) = ask {
        a.stop();
    }
    if let Some(f) = feeds {
        f.stop();
    }
    if let Some(p) = photos {
        p.stop();
    }
    if let Some(w) = webhooks {
        w.stop();
    }
    #[cfg(feature = "embedded-mailbox")]
    if let Some(m) = mailbox {
        m.stop();
    }
    drop(_lock);
    result.map(|_| ()).map_err(Failure::from)
}

/// The health of the hub when it isn't running: what the device holds and the vault's newest snapshot.
fn health_here(cfg: &NodeConfig, dev_file_keys: bool) -> NodeResult<NodeHealth> {
    let opened = open(cfg, dev_file_keys)?;
    let health = HealthHandle::default();
    // Only looks: a grown-up's device is reported, and left for `run` to refuse.
    if member::is_grown_ups(&opened.device)? == Some(true) {
        return Ok(NodeHealth {
            state: supervisor::NodeState::RefusedGrownUps,
            grown_ups: Some(true),
            device_name: cfg.device_name.clone(),
            version: VERSION.to_owned(),
            ..NodeHealth::default()
        });
    }
    if let Some(key) = &opened.tunnel_key {
        health.update(|h| {
            h.connectors.tunnel = Some(TunnelHealth {
                address: tunnel::address_for(key, &cfg.tunnel).to_text(),
                ..TunnelHealth::default()
            })
        });
    }
    let opts = SupervisorOptions {
        status_file: None,
        backup_request_file: None,
        ..SupervisorOptions::from_config(cfg)
    };
    match Supervisor::new(
        opened.device,
        Vault::new(cfg.vault()),
        opened.counters,
        health.clone(),
        Control::new(),
        opts,
    ) {
        Ok(_) => Ok(health.snapshot()),
        Err(e) => Err(e),
    }
}

fn status(rest: &[String]) -> CliResult {
    let a = parse(rest, &["dev-file-keys", "json", "if-running"], &["config"])?;
    let cfg = load_config(&a)?;
    let running = DataDirLock::held_elsewhere(&cfg.data_dir);
    if !running && a.flag("if-running") {
        return Err(NodeError::Config("the hub isn't running".into()).into());
    }
    let health = if running {
        supervisor::read_health(&cfg.status_file()).ok_or_else(|| {
            NodeError::Config(format!(
                "the hub is running but {} isn't there yet",
                cfg.status_file().display()
            ))
        })?
    } else {
        health_here(&cfg, a.flag("dev-file-keys"))?
    };
    if a.flag("json") {
        println!(
            "{}",
            serde_json::to_string_pretty(&health).unwrap_or_default()
        );
        return Ok(());
    }
    print_health(&health, running);
    Ok(())
}

fn print_health(h: &NodeHealth, running: bool) {
    let none = "—".to_owned();
    println!(
        "Home hub {} ({})",
        h.device_name,
        if running { "running" } else { "not running" }
    );
    println!(
        "  household:        {}",
        h.household_name.clone().unwrap_or_else(|| none.clone())
    );
    println!("  state:            {:?}", h.state);
    println!(
        "  device:           {}",
        h.device_id.clone().unwrap_or_else(|| none.clone())
    );
    println!(
        "  grown-up's:       {}",
        match h.grown_ups {
            Some(true) => "yes (refused)",
            Some(false) => "no",
            None => "—",
        }
    );
    println!("  position:         {}", h.position);
    if running {
        println!(
            "  last caught up:   {}",
            h.last_ok_at.clone().unwrap_or_else(|| none.clone())
        );
        println!("  errors in a row:  {}", h.consecutive_errors);
        if let Some(e) = &h.last_error {
            println!("  last error:       {e}");
        }
        println!("  copies answered:  {}", h.copies_answered);
        println!("  files healed:     {}", h.files_healed);
    }
    println!(
        "  files:            {} held, {} still coming",
        h.files_held, h.files_missing
    );
    match &h.backup.last {
        Some(b) => println!(
            "  last backup:      {} ({}, {} files, {} missing, {} bytes)",
            b.created_at, b.snapshot, b.files, b.missing_files, b.bytes
        ),
        None => println!("  last backup:      none"),
    }
    if h.backup.needs_recovery_code {
        println!("  backups:          need a recovery code (set one on a grown-up's phone)");
    }
    if let Some(e) = &h.backup.last_error {
        println!("  backup error:     {e}");
    }
    if let Some(m) = &h.mailbox {
        println!("  mailbox:          {m}");
    }
    if let Some(t) = &h.connectors.tunnel {
        println!("  away from home:   {}", t.address);
        if running {
            if let Some(l) = &t.local_address {
                println!("    on this network: {l}");
            }
            println!("    requests:       {} ({} refused)", t.requests, t.refused);
        }
    }
    if let Some(a) = &h.connectors.ask {
        println!(
            "  Ask on the hub:   {} ({} asked, {} answered, {} failed, {} waiting)",
            a.model, a.asked, a.answered, a.failed, a.waiting
        );
    }
}

fn backup_now(rest: &[String]) -> CliResult {
    let a = parse(rest, &["dev-file-keys"], &["config"])?;
    let cfg = load_config(&a)?;
    if DataDirLock::held_elsewhere(&cfg.data_dir) {
        return backup_through_running(&cfg);
    }
    let mut opened = open(&cfg, a.flag("dev-file-keys"))?;
    member::refuse_grown_ups(&mut opened.device)?;
    if !matches!(opened.device.status()?, Status::Member { .. }) {
        return Err(NodeError::NotJoined.into());
    }
    // Catch up first, if it can; a backup of what it holds otherwise.
    match opened.device.sync() {
        Ok(r) if r.stopped.is_none() => {}
        Ok(r) => eprintln!(
            "note: not fully caught up ({:?}); backing up what's here",
            r.stopped
        ),
        Err(e) => eprintln!("note: couldn't catch up ({e}); backing up what's here"),
    }
    let vault = Vault::new(cfg.vault());
    match vault.write(&mut opened.device)? {
        BackupOutcome::Written(r) => {
            println!(
                "Backed up to {} ({} files, {} missing, {} bytes).",
                vault.dir().join(&r.snapshot).display(),
                r.files,
                r.missing_files,
                r.bytes
            );
            let gone = vault.prune()?;
            if !gone.is_empty() {
                println!("Let go of {} older backups.", gone.len());
            }
            if !vault.post_hook().is_empty() {
                let result = backup::run_post_hook(
                    vault.post_hook(),
                    &vault.dir().join(&r.snapshot),
                    vault.dir(),
                    backup::HOOK_TIMEOUT,
                );
                println!("Post-backup hook: {result}");
            }
            Ok(())
        }
        BackupOutcome::NoRecoveryCode => Err(NodeError::Backup(
            "the household has no recovery code yet; set one on a grown-up's phone (Settings, then Recovery \
             code)"
                .into(),
        )
        .into()),
    }
}

/// Asks the running hub for a backup (a request file beside its status) and waits for the answer.
fn backup_through_running(cfg: &NodeConfig) -> CliResult {
    let before = supervisor::read_health(&cfg.status_file()).and_then(|h| h.backup.last_attempt_at);
    std::fs::write(cfg.backup_request_file(), b"1\n").map_err(|e| {
        NodeError::io(
            format!("writing {}", cfg.backup_request_file().display()),
            e,
        )
    })?;
    println!("Asked the running hub for a backup…");
    let deadline = Instant::now() + Duration::from_secs(15 * 60);
    while Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(500));
        let Some(h) = supervisor::read_health(&cfg.status_file()) else {
            continue;
        };
        if h.backup.running || h.backup.last_attempt_at == before {
            continue;
        }
        if let Some(e) = h.backup.last_error {
            return Err(NodeError::Backup(e).into());
        }
        if h.backup.needs_recovery_code {
            return Err(NodeError::Backup(
                "the household has no recovery code yet; set one on a grown-up's phone".into(),
            )
            .into());
        }
        if let Some(r) = h.backup.last {
            println!(
                "Backed up to {} ({} files, {} missing, {} bytes).",
                r.snapshot, r.files, r.missing_files, r.bytes
            );
            return Ok(());
        }
    }
    Err(NodeError::Backup("the running hub didn't answer within 15 minutes".into()).into())
}

// ----- backups -----

fn verify_backup(rest: &[String]) -> CliResult {
    let a = parse(rest, &[], &[])?;
    let [dir] = a.positional.as_slice() else {
        return Err(usage("verify-backup needs the snapshot folder"));
    };
    let m = backup::verify_snapshot(Path::new(dir))?;
    println!(
        "OK: household {} made {} by {}, to position {}, with {} sealed files{}.",
        m.household,
        m.created_at,
        m.made_by,
        m.position,
        m.files,
        if m.missing_files == 0 {
            String::new()
        } else {
            format!(" ({} not held when it was made)", m.missing_files)
        }
    );
    Ok(())
}

fn restore(rest: &[String]) -> CliResult {
    let a = parse(
        rest,
        &["dev-file-keys"],
        &["snapshot", "config", "words-file"],
    )?;
    let snapshot = a
        .get("snapshot")
        .ok_or_else(|| usage("restore needs --snapshot <folder>"))?;
    let cfg = load_config(&a)?;
    let mut opened = open(&cfg, a.flag("dev-file-keys"))?;
    member::refuse_grown_ups(&mut opened.device)?;
    if !matches!(opened.device.status()?, Status::Member { .. }) {
        return Err(NodeError::NotJoined.into());
    }
    let words = match a.get("words-file") {
        Some(f) => zeroize::Zeroizing::new(
            std::fs::read_to_string(f).map_err(|e| NodeError::io(format!("reading {f}"), e))?,
        ),
        None => {
            eprint!("The household's 24 recovery words: ");
            let _ = std::io::stderr().flush();
            let mut w = zeroize::Zeroizing::new(String::new());
            std::io::stdin()
                .read_to_string(&mut w)
                .map_err(|e| NodeError::io("reading the recovery words", e))?;
            w
        }
    };
    let r = backup::restore_snapshot(Path::new(snapshot), &mut opened.device, words.trim())?;
    println!(
        "Restored to position {}: {} changes were new here; {} files put back, {} already here.",
        r.position, r.added, r.files_restored, r.files_already_here
    );
    Ok(())
}
