use super::*;

fn at(ms: u64) -> Instant<Relayed> {
    Instant::new(ms)
}

/// The civil date of a few instants, the leap day included.
/// The document sheet of a phone states the date and the rule
/// (`CHROME-481`).
#[test]
fn the_sheet_lead_names_the_date_and_the_rule() {
    let month = TimeSpan::<Sec>::new(30 * 24 * 3600);
    // 8 Jan 2027 at noon, far from now and three days ahead of it.
    let on = at(1_799_409_600_000);
    assert_eq!(
        expiry(on, Instant::<UnixMs>::new(1_797_000_000_000)).sheet_lead(month),
        "Kept until 8\u{a0}Jan\u{a0}2027: this instance deletes a document 30 days after its creation."
    );
    assert_eq!(
        expiry(on, Instant::<UnixMs>::new(1_799_150_400_000)).sheet_lead(month),
        "Deleted on 8\u{a0}Jan\u{a0}2027: this instance deletes a document 30 days after its creation."
    );
}

#[test]
fn a_date_reads_the_utc_day_of_an_instant() {
    assert_eq!(Date::of(at(0)).long(), "1\u{a0}Jan\u{a0}1970");
    // 2026-12-03T10:00:00Z.
    assert_eq!(
        Date::of(at(1_796_292_000_000)).long(),
        "3\u{a0}Dec\u{a0}2026"
    );
    // 2028-02-29T00:00:00Z.
    assert_eq!(Date::of(at(1_835_395_200_000)).short(), "29\u{a0}Feb");
}

/// `CHROME-488`: outside the window a chip gives the date;
/// inside it, the days left rounded up, never fewer than one.
#[test]
fn an_expiry_counts_the_days_inside_the_warning_window_alone() {
    let now = Instant::<UnixMs>::new(1_796_292_000_000);
    let day = DAY.get();
    let far = at(now.get() + 8 * day);
    assert!(matches!(expiry(far, now), Expiry::Kept(_)));
    assert_eq!(expiry(far, now).chip(), "Kept until 11\u{a0}Dec");
    let soon = at(now.get() + 2 * day + 1);
    assert_eq!(expiry(soon, now).chip(), "Deleted in 3 days");
    assert!(expiry(soon, now).is_soon());
    assert_eq!(expiry(at(now.get() - 5), now).chip(), "Deleted in 1 day");
    assert_eq!(
        expiry(at(now.get() + 7 * day), now).chip(),
        "Deleted in 7 days"
    );
    let Expiry::Soon { days, .. } = expiry(soon, now) else {
        panic!("inside the window");
    };
    assert_eq!(days_left(days, DaysWords::Bare), "3 days");
    let month = Some(TimeSpan::<Sec>::new(30 * 24 * 3600));
    assert_eq!(
        expiry(soon, now).tooltip(month),
        "Deleted on 5\u{a0}Dec\u{a0}2026: this instance deletes a document 30 days after its creation. Export it to keep a copy."
    );
    assert_eq!(
        expiry(far, now).tooltip(month),
        "This instance deletes a document 30 days after its creation."
    );
}

/// `CHROME-484`, `CHROME-531`: the space reads in decimal units, and
/// once the cap is reached the way out replaces the space left.
#[test]
fn the_space_reads_used_cap_and_left() {
    let room = StorageUse {
        cap: Count::<Octets>::new(200_000_000),
        stored: Count::<Octets>::new(38_000_000),
    };
    assert_eq!(used_line(room), "38\u{a0}MB of 200\u{a0}MB");
    assert_eq!(left_line(room), "162\u{a0}MB left.");
    assert_eq!(percent(room), 19);
    let full = StorageUse {
        cap: room.cap,
        stored: Count::<Octets>::new(201_000_000),
    };
    assert_eq!(
        left_line(full),
        "Delete a document you own, then empty the trash."
    );
    assert_eq!(percent(full), 100);
    assert_eq!(size(Count::<Octets>::new(1)), "1\u{a0}KB");
    assert_eq!(size(Count::<Octets>::new(1_250_000_000)), "1.3\u{a0}GB");
}

/// `CHROME-532`: the rule names the days of the retention.
#[test]
fn the_rule_names_the_days_of_the_retention() {
    assert_eq!(
        rule_sentence(TimeSpan::<Sec>::new(30 * 24 * 3600)),
        "This instance deletes a document 30 days after its creation."
    );
}
