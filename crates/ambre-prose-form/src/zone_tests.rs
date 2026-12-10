use super::*;

fn paris() -> Zone {
    Zone::resolve(&TimeZone::named("Europe/Paris").expect("a name")).expect("a zone")
}

/// `PROSE-IO-084`: a wall time reads under the rules of its own date.
/// 16:13 in Paris is 14:13 UTC in May, summer time, and 15:13 UTC in
/// January, whatever the date of the import.
#[test]
fn a_wall_time_reads_under_the_rules_of_its_date() {
    let may = Instant::<Authored>::new(1_462_810_380_000); // 2016-05-09T16:13
    assert_eq!(
        paris().instant_of(may),
        Some(Instant::new(1_462_803_180_000))
    ); // 14:13Z
    let january = Instant::<Authored>::new(1_452_356_000_000); // 2016-01-09T16:13:20
    assert_eq!(
        paris().instant_of(january),
        Some(Instant::new(1_452_352_400_000))
    ); // 15:13:20Z
    assert_eq!(paris().wall_of(Instant::new(1_462_803_180_000)), Some(may));
    assert_eq!(Zone::utc().instant_of(may), Some(may));
}

/// A name the database does not hold is refused, never read as UTC.
#[test]
fn an_unknown_zone_is_refused() {
    let zone = TimeZone::named("Mars/Olympus_Mons").expect("a well-formed name");
    assert_eq!(Zone::resolve(&zone).err(), Some(UnknownZone));
}
