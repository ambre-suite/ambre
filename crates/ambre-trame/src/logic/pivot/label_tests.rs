use super::*;

fn text(text: &str) -> Label {
    Label::Text(text.to_owned())
}

fn sorted(labels: &[Label], order: SortOrder) -> Vec<String> {
    let mut ranks: Vec<(Rank, String)> = labels
        .iter()
        .map(|label| (Rank::of(label), label.value().to_display()))
        .collect();
    ranks.sort_by(|(a, _), (b, _)| a.cmp(b, order));
    ranks.into_iter().map(|(_, shown)| shown).collect()
}

/// `PIVOT-004`: a group holds what `=` finds equal.
#[test]
fn a_case_makes_no_group_and_a_kind_does() {
    assert_eq!(text("north").key(), text("NORTH").key());
    assert_ne!(text("north").key(), text("north ").key());
    assert_ne!(text("1").key(), Label::Number(1.0).key());
    assert_ne!(text("E").key(), text("É").key());
    assert_ne!(text("TRUE").key(), Label::Boolean(true).key());
}

/// `PIVOT-004`: two numbers a cell shows alike make one group.
#[test]
fn numbers_compare_on_the_digits_a_cell_shows() {
    assert_eq!(Label::Number(0.1 + 0.2).key(), Label::Number(0.3).key());
    assert_eq!(Label::Number(-0.0).key(), Label::Number(0.0).key());
    assert_ne!(Label::Number(1.0).key(), Label::Number(1.000_001).key());
    assert_ne!(
        Label::Number(999_999_999_999_999.0).key(),
        Label::Number(999_999_999_999_998.0).key()
    );
}

/// `PIVOT-008`: an empty text is the empty label.
#[test]
fn a_cell_that_shows_nothing_is_empty() {
    let empty = CellValue::Text(String::new());
    assert_eq!(Label::of(Some(&empty), Part::Whole), Label::Empty);
    assert_eq!(Label::of(None, Part::Month), Label::Empty);
    assert_eq!(filter_key(Some(&empty)), LabelKey::Empty);
}

/// `PIVOT-005`: the letters rank first, then the accents.
#[test]
fn an_accent_stands_beside_its_letter() {
    let words = [
        "zèbre", "Eve", "Étude", "etude", "Œuvre", "ombre", "Ode", "côté", "cote",
    ];
    let labels: Vec<Label> = words.iter().map(|word| text(word)).collect();
    assert_eq!(
        sorted(&labels, SortOrder::Ascending),
        [
            "cote", "côté", "etude", "Étude", "Eve", "Ode", "Œuvre", "ombre", "zèbre"
        ]
    );
}

/// `PIVOT-005`: the kinds stand in one order.
#[test]
fn the_kinds_have_one_order_and_nothing_is_last() {
    let labels = [
        Label::Empty,
        Label::Boolean(true),
        text("a"),
        Label::Number(10.0),
        Label::Boolean(false),
        Label::Number(-2.0),
    ];
    assert_eq!(
        sorted(&labels, SortOrder::Ascending),
        ["-2", "10", "a", "false", "true", ""]
    );
    assert_eq!(
        sorted(&labels, SortOrder::Descending),
        ["true", "false", "a", "10", "-2", ""]
    );
}

/// `PIVOT-006`: a date groups by each of its parts.
#[test]
fn a_date_gives_its_parts_and_a_text_its_whole() {
    // 2026-05-23 at noon.
    let date = CellValue::Number(46_165.5);
    let part = |part| Label::of(Some(&date), part);
    assert_eq!(part(Part::Year), Label::Number(2026.0));
    assert_eq!(part(Part::Quarter), Label::Number(2.0));
    assert_eq!(part(Part::Month), Label::Number(5.0));
    assert_eq!(part(Part::Day), Label::Number(46_165.0));
    assert_eq!(part(Part::Whole), Label::Number(46_165.5));
    let late = CellValue::Text("late".into());
    assert_eq!(Label::of(Some(&late), Part::Year), text("late"));
}
