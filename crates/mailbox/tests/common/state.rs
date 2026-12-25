//! Reading what `wrangler dev` keeps on disk (its `--persist-to` folder), to see what the Worker stored.
#![allow(dead_code)]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Every Durable Object database of `class` under `state` (a `wrangler dev` persist folder).
pub fn databases(state: &Path, class: &str) -> BTreeSet<PathBuf> {
    let do_dir = state.join("v3").join("do");
    let mut found = BTreeSet::new();
    let Ok(dirs) = std::fs::read_dir(&do_dir) else {
        return found;
    };
    for d in dirs.flatten() {
        if !d
            .file_name()
            .to_string_lossy()
            .ends_with(&format!("-{class}"))
        {
            continue;
        }
        for f in std::fs::read_dir(d.path()).into_iter().flatten().flatten() {
            let name = f.file_name().to_string_lossy().into_owned();
            if name.ends_with(".sqlite") && name != "metadata.sqlite" {
                found.insert(f.path());
            }
        }
    }
    found
}

/// The tables the mailbox made in one object's database (the runtime's own, `_cf_*` and the local runtime's
/// `__miniflare_*`, aside: none of the mailbox's begins with `_`), with how many rows each holds. An object the mailbox never wrote to has none, whatever the runtime made for it.
pub fn mailbox_tables(db: &Path) -> Vec<(String, i64)> {
    let conn = rusqlite::Connection::open(db).expect("an object's database opens");
    let names: Vec<String> = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND substr(name, 1, 1) != '_' AND name NOT LIKE 'sqlite_%'")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(|r| r.unwrap())
        .collect();
    names
        .into_iter()
        .map(|n| {
            let rows: i64 = conn
                .query_row(&format!("SELECT COUNT(*) FROM \"{n}\""), [], |r| r.get(0))
                .unwrap();
            (n, rows)
        })
        .collect()
}

/// The keys of the R2 objects whose names start with `prefix`, in the local bucket's records.
pub fn r2_keys(state: &Path, prefix: &str) -> Vec<String> {
    let dir = state.join("v3").join("r2").join("miniflare-R2BucketObject");
    let mut keys = Vec::new();
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = f.file_name().to_string_lossy().into_owned();
        if !name.ends_with(".sqlite") || name == "metadata.sqlite" {
            continue;
        }
        let conn = rusqlite::Connection::open(f.path()).unwrap();
        let mut stmt = conn
            .prepare("SELECT key FROM _mf_objects WHERE substr(key, 1, ?1) = ?2")
            .unwrap();
        let rows = stmt
            .query_map(rusqlite::params![prefix.len() as i64, prefix], |r| {
                r.get::<_, String>(0)
            })
            .unwrap();
        keys.extend(rows.map(|r| r.unwrap()));
    }
    keys
}
