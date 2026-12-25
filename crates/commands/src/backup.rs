//! Typed receipts shared by the FFI writers and the contract compiler.
//! Browser file attachments stay at the browser boundary.
use homefellow_core::{copy::CopyMade, BackupCoverage};
use serde::Serialize;

macro_rules! receipt {
    ($name:ident { $($field:ident: $ty:ty => $presence:ident $kind:ident,)* }) => {
        #[derive(Serialize)]
        pub struct $name {
            $($field: $ty,)*
        }
        impl $name {
            /// Names and presence in the existing JSON envelope.
            pub const FIELDS: &'static [(&'static str, &'static str, &'static str)] = &[
                $((stringify!($field), stringify!($presence), stringify!($kind)),)*
            ];
        }
    };
}

receipt!(BackupReceipt {
    path: String => Required Text,
    length: u64 => Required Positive,
    sha256: String => Legacy Digest,
    position: u64 => Legacy Natural,
    records: u64 => Legacy Natural,
    coverage: BackupCoverage => Legacy BackupCoverage,
});

impl BackupReceipt {
    pub fn new(path: &std::path::Path, file: CopyMade, coverage: BackupCoverage) -> Self {
        Self {
            path: path.display().to_string(),
            length: file.bytes,
            sha256: file.sha256,
            position: file.position,
            records: file.records,
            coverage,
        }
    }
}

receipt!(PreparedBackup {
    written: bool => Required Yes,
    position: u64 => Required Natural,
    unconfirmed: u64 => Required Natural,
    omitted: u64 => Required Natural,
    gaps: usize => Required Natural,
    waiting: bool => Required Flag,
    ready: bool => Required Flag,
});

impl PreparedBackup {
    pub fn new(position: u64, coverage: &BackupCoverage, destination_ready: bool) -> Self {
        Self {
            written: true,
            position,
            unconfirmed: coverage.unconfirmed,
            omitted: coverage.omitted,
            gaps: coverage.gaps.len(),
            waiting: coverage.waiting_for_copy,
            ready: coverage.ready() && destination_ready,
        }
    }
}
