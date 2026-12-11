use super::*;

fn bytes(n: u64) -> Count<Octets> {
    Count::<Octets>::new(n)
}

/// `SRV-385`: an absent or blank setting is no cap, and no cap admits a
/// write of any size beside any count.
#[test]
fn an_unset_cap_admits_every_write() {
    assert_eq!(StorageCap::from_setting(None), Ok(StorageCap::Unset));
    assert_eq!(StorageCap::from_setting(Some("  ")), Ok(StorageCap::Unset));
    assert_eq!(
        StorageCap::Unset.admits(bytes(u64::MAX), bytes(u64::MAX)),
        CapFit::Room
    );
}

/// `SRV-384`: a cap admits a write that reaches it, and refuses one byte
/// past it.
#[test]
fn a_cap_refuses_the_write_that_passes_it() {
    let cap = StorageCap::from_setting(Some("1000")).unwrap();
    assert_eq!(cap, StorageCap::Bytes(bytes(1000)));
    assert_eq!(cap.admits(bytes(900), bytes(100)), CapFit::Room);
    assert_eq!(cap.admits(bytes(900), bytes(101)), CapFit::Full);
    assert_eq!(cap.admits(bytes(u64::MAX), bytes(1)), CapFit::Full);
}

/// A mistyped cap stops the start rather than turning the cap off.
#[test]
fn a_setting_that_is_no_positive_count_is_refused() {
    assert_eq!(
        StorageCap::from_setting(Some("200MB")),
        Err(CapSettingError::NotACount)
    );
    assert_eq!(
        StorageCap::from_setting(Some("-1")),
        Err(CapSettingError::NotACount)
    );
    assert_eq!(
        StorageCap::from_setting(Some("0")),
        Err(CapSettingError::Zero)
    );
}
