use super::{
    Authored, Day, Failures, FracMs, Instant, LamportStamp, Ms, Ns, PageLoad, Relayed, Sec,
    SheetDateTime, SheetDay, StoredAsI64, TimeSpan, UnixMs, UnixSec,
};
use crate::Count;
use std::time::Duration;

#[test]
fn a_lamport_stamp_reads_back_what_a_crdt_stored() {
    assert_eq!(LamportStamp::from_i64(7).to_i64_saturating(), 7);
    assert_eq!(LamportStamp::from_i64(-1), LamportStamp::new(0));
    assert_eq!(LamportStamp::new(u64::MAX).to_i64_saturating(), i64::MAX);
    assert!(LamportStamp::new(3) > LamportStamp::new(2));
}

#[test]
fn a_span_serializes_as_the_bare_integer_of_its_unit() {
    assert_eq!(
        serde_json::to_string(&TimeSpan::<Ms>::new(1500)).unwrap(),
        "1500"
    );
    assert_eq!(
        serde_json::to_string(&TimeSpan::<Sec>::new(900)).unwrap(),
        "900"
    );
    assert_eq!(
        serde_json::from_str::<TimeSpan<Ms>>("1500").unwrap(),
        TimeSpan::new(1500)
    );
}

#[test]
fn a_span_and_an_instant_debug_print_their_former_names() {
    assert_eq!(format!("{:?}", TimeSpan::<Ms>::new(3)), "Millis(3)");
    assert_eq!(format!("{:?}", Instant::<Authored>::new(3)), "Timestamp(3)");
    assert_eq!(
        format!("{:?}", Instant::<PageLoad>::new(1.5)),
        "PageTime(1.5)"
    );
}

#[test]
fn a_millisecond_span_scales_and_backs_off_without_overflow() {
    let ms = TimeSpan::<Ms>::new;
    assert_eq!(ms(2_000).times(3), ms(6_000));
    assert_eq!(ms(2_000).doubled(Count::<Failures>::new(2)), ms(8_000));
    assert_eq!(ms(2).doubled(Count::<Failures>::new(64)), ms(u64::MAX));
    assert_eq!(ms(u64::MAX).times(2), ms(u64::MAX));
    assert_eq!(ms(1_000).to_timer_i32(), 1_000);
    assert_eq!(ms(u64::MAX).to_timer_i32(), i32::MAX);
    let at = Instant::<Authored>::new;
    assert_eq!(at(10).plus(ms(5)), at(15));
    assert_eq!(at(10).since(at(4)), ms(6));
    assert_eq!(at(4).since(at(10)), ms(0));
    assert_eq!(ms(900).checked_sub(ms(60)), Some(ms(840)));
    assert_eq!(ms(60).checked_sub(ms(60)), Some(ms(0)));
    assert_eq!(ms(59).checked_sub(ms(60)), None);
}

#[test]
fn a_span_converts_between_units_rounding_down_and_saturating() {
    assert_eq!(
        TimeSpan::<Ms>::new(1_999).to_floor::<Sec>(),
        TimeSpan::new(1)
    );
    assert_eq!(
        TimeSpan::<Sec>::new(3).to_floor::<Ms>(),
        TimeSpan::new(3_000)
    );
    assert_eq!(
        TimeSpan::<Sec>::new(u64::MAX).to_floor::<Ns>(),
        TimeSpan::new(u64::MAX)
    );
    assert_eq!(
        TimeSpan::<Ms>::new(250).to_fractional(),
        TimeSpan::<FracMs>::new(250.0)
    );
}

#[test]
fn a_measured_mean_reads_as_whole_nanoseconds() {
    assert_eq!(TimeSpan::<Ns>::from_mean(12.7), TimeSpan::new(12));
    assert_eq!(TimeSpan::<Ns>::from_mean(-3.0), TimeSpan::new(0));
    assert_eq!(TimeSpan::<Ns>::from_mean(f64::NAN), TimeSpan::new(0));
    assert_eq!(serde_json::to_string(&TimeSpan::<Ns>::new(5)).unwrap(), "5");
}

#[test]
fn a_span_converts_to_the_same_duration() {
    assert_eq!(
        TimeSpan::<Ms>::new(1500).to_duration(),
        Duration::from_millis(1500)
    );
    assert_eq!(
        TimeSpan::<Sec>::new(2).to_duration(),
        Duration::from_secs(2)
    );
    assert_eq!(
        TimeSpan::<Ns>::new(1_000_000_007).to_duration(),
        Duration::from_nanos(1_000_000_007)
    );
    assert_eq!(
        TimeSpan::<Ms>::from_duration(Duration::from_secs(3)),
        TimeSpan::new(3000)
    );
    assert_eq!(
        TimeSpan::<Ms>::from_duration(Duration::MAX),
        TimeSpan::new(u64::MAX)
    );
    assert_eq!(
        TimeSpan::<FracMs>::from_duration(Duration::from_micros(1_500)),
        TimeSpan::new(1.5)
    );
}

#[test]
fn two_page_instants_are_their_distance_in_milliseconds_apart() {
    let start = Instant::<PageLoad>::new(100.0);
    let span = TimeSpan::<FracMs>::new(16.5);
    assert_eq!(start.after(span) - start, span);
    assert_eq!(start.before(span).after(span), start);
    assert_eq!(start.max(Instant::new(40.0)), start);
    assert_eq!(start.since_epoch(), TimeSpan::new(100.0));
}

#[test]
fn a_timestamp_reads_back_what_a_crdt_stored() {
    let at = Instant::<Authored>::new;
    assert_eq!(Instant::from_i64(at(42).to_i64_saturating()), at(42));
    assert_eq!(Instant::<Authored>::from_i64(-1), at(0));
    assert_eq!(serde_json::to_string(&at(7)).unwrap(), "7");
}

#[test]
fn a_timestamp_stored_as_i64_keeps_its_signed_spelling() {
    #[derive(serde::Serialize, serde::Deserialize, PartialEq, Debug)]
    struct Stored(#[serde(with = "super::stored_as_i64")] Instant<Authored>);
    let bytes = postcard::to_allocvec(&Stored(Instant::new(3))).unwrap();
    assert_eq!(bytes, postcard::to_allocvec(&3_i64).unwrap());
    assert_eq!(
        postcard::from_bytes::<Stored>(&bytes).unwrap(),
        Stored(Instant::new(3))
    );
}

#[test]
fn a_millisecond_instant_falls_in_its_second() {
    let at = Instant::<UnixMs>::new(1_999).plus(TimeSpan::new(1));
    assert_eq!(at, Instant::new(2_000));
    assert_eq!(at.to_unix_seconds(), Instant::<UnixSec>::new(2));
}

#[test]
fn an_instant_moves_by_a_span_and_never_goes_below_zero() {
    let at = Instant::<UnixSec>::new;
    let secs = TimeSpan::<Sec>::new;
    assert_eq!(at(100).plus(secs(20)), at(120));
    assert_eq!(at(100).since(at(40)), secs(60));
    assert_eq!(at(40).since(at(100)), secs(0));
    assert_eq!(at(u64::MAX).to_i64_saturating(), i64::MAX);
}

/// A spreadsheet date measures signed days back to another, where a
/// relay instant stops at zero.
#[test]
fn a_sheet_day_measures_signed_days_and_saturates_at_either_end() {
    let day = Instant::<SheetDay>::new;
    assert_eq!(day(46_294) - day(46_265), TimeSpan::<Day>::new(29));
    assert_eq!(day(46_265) - day(46_294), TimeSpan::<Day>::new(-29));
    assert_eq!(day(i64::MIN) - day(1), TimeSpan::<Day>::new(i64::MIN));
    assert_eq!(day(i64::MAX) - day(-1), TimeSpan::<Day>::new(i64::MAX));
    assert!(day(-1) < Instant::EPOCH);
    assert_eq!(Instant::<SheetDay>::UNIX_EPOCH, day(25_569));
}

#[test]
fn a_sheet_date_time_falls_on_its_day_and_keeps_its_time() {
    let at = Instant::<SheetDateTime>::new(46_294.75);
    assert_eq!(at.day(), Instant::<SheetDay>::new(46_294));
    assert!((at.time_of_day().get() - 0.75).abs() < f64::EPSILON);
    let before = Instant::<SheetDateTime>::new(-0.25);
    assert_eq!(before.day(), Instant::<SheetDay>::new(-1));
    assert!((before.time_of_day().get() - 0.75).abs() < f64::EPSILON);
    assert_eq!(
        Instant::<SheetDateTime>::from_unix_days(TimeSpan::new(1.5)),
        Instant::new(25_570.5)
    );
    assert_eq!(
        Instant::<SheetDateTime>::new(f64::NAN).day(),
        Instant::EPOCH
    );
}

/// The three spreadsheet types write the bare `i64` or `f64` the
/// hand-written newtypes held, and print their former names.
#[test]
fn a_sheet_date_writes_its_bare_number_and_prints_its_former_name() {
    let day = Instant::<SheetDay>::new(-7);
    let count = TimeSpan::<Day>::new(-29);
    let at = Instant::<SheetDateTime>::new(46_294.75);
    assert_eq!(
        postcard::to_allocvec(&day).unwrap(),
        postcard::to_allocvec(&-7_i64).unwrap()
    );
    assert_eq!(
        postcard::to_allocvec(&count).unwrap(),
        postcard::to_allocvec(&-29_i64).unwrap()
    );
    assert_eq!(
        postcard::to_allocvec(&at).unwrap(),
        postcard::to_allocvec(&46_294.75_f64).unwrap()
    );
    assert_eq!(serde_json::to_string(&day).unwrap(), "-7");
    assert_eq!(serde_json::to_string(&at).unwrap(), "46294.75");
    let bytes = postcard::to_allocvec(&count).unwrap();
    assert_eq!(
        postcard::from_bytes::<TimeSpan<Day>>(&bytes).unwrap(),
        count
    );
    assert_eq!(
        serde_json::from_str::<Instant<SheetDateTime>>("46294.75").unwrap(),
        at
    );
    assert_eq!(format!("{day:?}"), "DaySerial(-7)");
    assert_eq!(format!("{count:?}"), "DayCount(-29)");
    assert_eq!(format!("{at:?}"), "DateSerial(46294.75)");
}

#[test]
fn a_relay_instant_measures_the_span_since_another_and_never_goes_below_zero() {
    let at = Instant::<UnixMs>::new;
    let ms = TimeSpan::<Ms>::new;
    assert_eq!(at(1_000).since(at(250)), ms(750));
    assert_eq!(at(250).since(at(1_000)), ms(0));
    assert_eq!(at(7).since(at(7)), ms(0));
}

#[test]
fn a_relayed_instant_ages_on_the_readers_clock_and_never_below_zero() {
    let stamped = Instant::<Relayed>::new(1_000);
    let ms = TimeSpan::<Ms>::new;
    assert_eq!(stamped.age_at(Instant::<UnixMs>::new(4_000)), ms(3_000));
    assert_eq!(stamped.age_at(Instant::<UnixMs>::new(400)), ms(0));
    assert_eq!(serde_json::to_string(&stamped).unwrap(), "1000");
    assert_eq!(format!("{stamped:?}"), "RelayMillis(1000)");
}
