use super::*;
use crate::message::{ListItem, ParagraphLook};
use ambre_core::{Bounded, OrderedStyle};

/// The markers of a text whose paragraphs are `items`, `None` for a plain one.
fn markers(items: &[Option<(ListKind, u8)>]) -> Vec<String> {
    let looks = items
        .iter()
        .map(|item| ParagraphLook {
            align: None,
            list: item.map(|(kind, level)| ListItem {
                kind,
                level: Bounded::new(level).expect("a level of a list"),
            }),
        })
        .collect();
    let text = vec!["x"; items.len()].join("\n");
    list_markers(&Body::from_parts(text, Vec::new(), looks))
        .into_iter()
        .map(|(_, marker)| marker)
        .collect()
}

const ONE: ListKind = ListKind::Ordered(OrderedStyle::Decimal);

#[test]
fn a_count_goes_on_past_the_items_inside_it() {
    let inner = ListKind::Ordered(OrderedStyle::LowerAlpha);
    let items = [(ONE, 0), (inner, 1), (inner, 1), (ONE, 0), (inner, 1)].map(Some);
    assert_eq!(markers(&items), ["1.", "a.", "b.", "2.", "a."]);
}

#[test]
fn a_plain_paragraph_or_another_marker_starts_the_count_again() {
    let items = [
        Some((ONE, 0)),
        None,
        Some((ONE, 0)),
        Some((ListKind::Bullet, 0)),
        Some((ONE, 0)),
    ];
    assert_eq!(markers(&items), ["1.", "1.", "\u{2022}", "1."]);
}

#[test]
fn a_bullet_changes_with_its_level_and_an_item_may_start_deep() {
    let items = [
        (ListKind::Bullet, 2),
        (ListKind::Bullet, 1),
        (ListKind::Bullet, 0),
    ]
    .map(Some);
    assert_eq!(markers(&items), ["\u{25aa}", "\u{25e6}", "\u{2022}"]);
}
