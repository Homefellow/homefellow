//! Local export evidence. It never enters the signed V1 file.
use serde::Serialize;

// The same fields and requirements feed the native receipt decoders.
// A destination must still verify its own bytes and reject an older copy.
macro_rules! coverage {
    ($($name:ident: $ty:ty => $test:ident,)*) => {
        /// Completeness refers to this device at the export snapshot.
        /// Refresh also accounts for concurrent edits and recovery changes.
        #[derive(Debug, Clone, Eq, PartialEq, Serialize)]
        pub struct BackupCoverage {
            $(pub $name: $ty,)*
        }

        impl BackupCoverage {
            /// Field, Rust representation and condition for automatic replacement.
            pub const FIELDS: &'static [(&'static str, &'static str, &'static str)] = &[
                $((stringify!($name), stringify!($ty), stringify!($test)),)*
            ];

            pub fn ready(&self) -> bool {
                $(coverage!(@test $test self.$name))&&*
            }
        }
    };
    (@test Yes $field:expr) => { $field };
    (@test No $field:expr) => { !$field };
    (@test Zero $field:expr) => { $field == 0 };
    (@test Empty $field:expr) => { $field.is_empty() };
    (@test Info $field:expr) => { true };
}

coverage! {
    complete: bool => Yes,
    unconfirmed: u64 => Zero,
    omitted: u64 => Zero,
    gaps: Vec<[u64; 2]> => Empty,
    waiting_for_copy: bool => No,
    list_version: u64 => Info,
    key_number: u32 => Info,
    recovery_signed: bool => Info,
    current_key: bool => Yes,
    maker_belongs: bool => Yes,
    refresh: bool => No,
    photos: bool => No,
    device_data: bool => No,
}
