use super::*;

fn days(n: u64) -> TimeSpan<Sec> {
    ONE_DAY.times(n)
}

/// `SRV-389`: an absent or blank setting is no retention, which never
/// names a creation to delete. A mistyped one stops the start.
#[test]
fn a_setting_reads_as_whole_days_or_no_retention() {
    assert_eq!(Retention::from_setting(None), Ok(Retention::Unset));
    assert_eq!(Retention::from_setting(Some(" ")), Ok(Retention::Unset));
    assert_eq!(
        Retention::from_setting(Some("30")),
        Ok(Retention::Keep(days(30)))
    );
    assert_eq!(
        Retention::from_setting(Some("30d")),
        Err(RetentionSettingError::NotADayCount)
    );
    assert_eq!(
        Retention::from_setting(Some("0")),
        Err(RetentionSettingError::Zero)
    );
    let now = Instant::<UnixSec>::EPOCH.plus(ONE_DAY.times(1_000));
    assert_eq!(Retention::Unset.created_before(now, Instant::EPOCH), None);
}

/// `SRV-388`: inside the warning window after the retention took its
/// value, no creation is old enough. Past it, the cutoff is the
/// retention before now.
#[test]
fn a_retention_deletes_nothing_inside_the_window_after_its_change() {
    let now = Instant::<UnixSec>::EPOCH.plus(ONE_DAY.times(1_000));
    let keep = Retention::Keep(days(30));
    let recent = Instant::<UnixSec>::EPOCH.plus(ONE_DAY.times(994));
    assert_eq!(keep.created_before(now, recent), None);
    let old = Instant::<UnixSec>::EPOCH.plus(ONE_DAY.times(993));
    assert_eq!(
        keep.created_before(now, old),
        Some(Instant::<UnixSec>::EPOCH.plus(ONE_DAY.times(970)))
    );
}
