use super::*;

fn points(at: f32) -> PrintLength<Pt> {
    PrintLength::<Pt>::new(at)
}

/// `PROSE-UI-718`: a fixed height starts at the one the lines have. Exactly and
/// At least pass it from one to the other, and a multiple drops it.
#[test]
fn a_fixed_height_starts_where_the_lines_stand() {
    let size = FontSize::from_whole_points(11);
    let seeded = LineHeight::Multiple(LineSpacingMultiple::SEEDED);
    let exact = Spacing::Exactly.height(seeded, size);
    assert_eq!(exact, LineHeight::Exact(points(15.0)));
    let least = Spacing::AtLeast.height(LineHeight::Exact(points(20.0)), size);
    assert_eq!(least, LineHeight::AtLeast(points(20.0)));
    assert_eq!(
        with_points(least, points(9.0)),
        LineHeight::AtLeast(points(9.0))
    );
    let double = Spacing::Times(LineSpacingMultiple::DOUBLE);
    let back = double.height(least, size);
    assert_eq!(back, LineHeight::Multiple(LineSpacingMultiple::DOUBLE));
}

/// `PROSE-UI-300`: a spacing the list does not offer joins it while it is the
/// one in force.
#[test]
fn a_spacing_of_a_file_joins_the_list() {
    assert_eq!(spacing_choices(None).len(), SPACINGS.len());
    assert_eq!(
        spacing_choices(Some(Spacing::Exactly)).len(),
        SPACINGS.len()
    );
    let odd = LineSpacingMultiple::new(1.0791).map(Spacing::Times);
    let offered = spacing_choices(odd);
    let first = offered
        .first()
        .map(|(spacing, label)| (*spacing, label.as_str()));
    assert_eq!(first, odd.map(|odd| (odd, "1.08")));
}

/// `PROSE-UI-719`: the head of the fold names each value that is not the
/// default, and is empty over a plain paragraph.
#[test]
fn the_fold_names_what_it_hides() {
    let plain = SelectionValues::default();
    assert_eq!(hidden_words(&plain, &[]), "");
    let stop = next_stop(&[], MeasureSystem::Metric).expect("a stop");
    let set = SelectionValues {
        keep_with_next: Reading::Uniform(KeepWithNext::WithNext),
        lone_lines: Reading::Uniform(LoneLines::Allowed),
        ..SelectionValues::default()
    };
    assert_eq!(
        hidden_words(&set, &[stop]),
        "Kept with next, Lone lines allowed, 1 tab stop"
    );
    let mixed = SelectionValues {
        keep_together: Reading::Mixed,
        ..set
    };
    assert_eq!(
        hidden_words(&mixed, &[]),
        "Mixed page breaks, Kept with next, Lone lines allowed"
    );
}

/// `PROSE-UI-721`: a new stop stands one step past the last one, and a
/// paragraph that holds as many as it can takes no more.
#[test]
fn a_new_stop_stands_past_the_last_one() {
    let first = next_stop(&[], MeasureSystem::UsCustomary).expect("a stop");
    assert_eq!(first.position, points(72.0));
    assert_eq!(
        (first.alignment, first.leader),
        (TabAlignment::Left, TabLeader::None)
    );
    let next = next_stop(&[first], MeasureSystem::UsCustomary).expect("a stop");
    assert_eq!(next.position, points(144.0));
    let full = vec![next; MAX_TAB_STOPS];
    assert_eq!(next_stop(&full, MeasureSystem::Metric), None);
}
