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
    rich.take(&[
        TextDelta::Retain {
            retain: 2,
            attributes: None,
        },
        TextDelta::Delete { delete: 2 },
        TextDelta::Insert {
            insert: "XY".to_owned(),
            attributes: None,
        },
    ]);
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

/// `UNDO-028`, audit `W410`: a delta of many items over a text of many runs
/// reads the runs once. Each other character of a long text takes a mark.
/// Then one event takes every marked character out. The copy holds the
/// characters left, with no mark, as one run.
#[test]
fn a_delta_of_many_items_reads_the_runs_once() {
    let n = 20_000;
    let mut rich = Rich::one(&"ab".repeat(n), Marks::new());
    let marked = || {
        Some(
            [("b".to_owned(), LoroValue::Bool(true))]
                .into_iter()
                .collect(),
        )
    };
    let marking: Vec<TextDelta> = (0..n)
        .flat_map(|_| {
            [
                TextDelta::Retain {
                    retain: 1,
                    attributes: marked(),
                },
                TextDelta::Retain {
                    retain: 1,
                    attributes: None,
                },
            ]
        })
        .collect();
    rich.take(&marking);
    assert_eq!(rich.run_lens().count(), 2 * n, "each character its own run");
    let taking: Vec<TextDelta> = (0..n)
        .flat_map(|_| {
            [
                TextDelta::Delete { delete: 1 },
                TextDelta::Retain {
                    retain: 1,
                    attributes: None,
                },
            ]
        })
        .collect();
    let edits = rich.take(&taking);
    assert_eq!(edits.len(), n);
    assert_eq!(rich.plain(), "b".repeat(n));
    assert_eq!(rich.run_lens().count(), 1);
}
