use super::*;

fn bold() -> Marks {
    let mut marks = Marks::new();
    marks.insert(InternalString::from("b"), LoroValue::Bool(true));
    marks
}

#[test]
fn a_splice_keeps_the_marks_of_each_side() {
    let mut rich = Rich::one("hello", Marks::new());
    rich.mark(
        Pos::new(1),
        Len::new(2),
        &InternalString::from("b"),
        Some(&LoroValue::Bool(true)),
    );
    rich.splice(Pos::new(2), Len::new(2), &Rich::one("XY", Marks::new()));
    assert_eq!(rich.plain(), "heXYo");
    assert_eq!(rich.slice(Pos::new(1), Len::new(1)), Rich::one("e", bold()));
    assert_eq!(
        rich.slice(Pos::new(2), Len::new(3)),
        Rich::one("XYo", Marks::new())
    );
}

#[test]
fn a_delta_reads_what_it_put_took_and_marked() {
    let mut rich = Rich::one("abcdef", Marks::new());
    let attributes = [("b".to_owned(), LoroValue::Bool(true))]
        .into_iter()
        .collect();
    let edits = rich.take(&[
        TextDelta::Retain {
            retain: 1,
            attributes: Some(attributes),
        },
        TextDelta::Delete { delete: 2 },
        TextDelta::Insert {
            insert: "Z".to_owned(),
            attributes: None,
        },
    ]);
    assert_eq!(rich.plain(), "aZdef");
    assert!(
        matches!(&edits[1], Edit::Took { at, content } if at.get() == 1 && content.plain() == "bc")
    );
    assert!(
        matches!(&edits[2], Edit::Put { at, content } if at.get() == 1 && content.plain() == "Z")
    );
}
