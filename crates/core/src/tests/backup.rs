//! Each marker independently prevents replacing a known-good local generation.
use crate::BackupCoverage;

#[test]
fn backup_coverage_requires_every_automatic_condition() {
    let good = BackupCoverage {
        complete: true,
        unconfirmed: 0,
        omitted: 0,
        gaps: vec![],
        waiting_for_copy: false,
        list_version: 5,
        key_number: 3,
        recovery_signed: false,
        current_key: true,
        maker_belongs: true,
        refresh: false,
        photos: false,
        device_data: false,
    };
    assert!(good.ready());
    // Providers can require signing in addition to this common coverage test.
    assert!(BackupCoverage {
        recovery_signed: true,
        ..good.clone()
    }
    .ready());
    macro_rules! reject {
        ($($field:ident: $value:expr,)*) => {
            $(assert!(!BackupCoverage { $field: $value, ..good.clone() }.ready(), stringify!($field));)*
        };
    }
    reject! {
        complete: false, unconfirmed: 1, omitted: 1, gaps: vec![[7, 9]], waiting_for_copy: true,
        current_key: false, maker_belongs: false, refresh: true, photos: true, device_data: true,
    }
}
