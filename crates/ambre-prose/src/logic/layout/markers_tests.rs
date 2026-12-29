use super::*;
use crate::logic::ProseState;
use crate::logic::outcome::tree_id;
use crate::message::{BlockInit, ProseCommand, TodoMark};
use crate::ui::tests::append;
use ambre_core::OrderedStyle;

/// A list mark of `style` at `depth`, with the plain marker of its level
/// or the one `marker` names.
fn mark(style: ListStyle, depth: u32, marker: Option<ListMarker>) -> ListMark {
    ListMark {
        style,
        depth: Count::<ListDepth>::new(depth),
        marker,
        at: Px::<Doc>::ZERO,
    }
}

fn nth(n: u32) -> Ordinal<ListItem> {
    (1..n).fold(Ordinal::<ListItem>::FIRST, |at, _| at.next())
}

/// `PROSE-FEAT-373`: a bullet changes with its level. A number is spelled
/// in its ordered style and followed by a full stop. A box shows its ticked
/// state. A marker the item names, as a Word level spells it, replaces the
/// plain one.
#[test]
fn each_level_draws_its_bullet_and_each_style_its_number() {
    let ordered = |style| ListStyle::Ordered(style);
    let cases = [
        (mark(ListStyle::Bullet, 0, None), 1, "\u{2022}"),
        (mark(ListStyle::Bullet, 1, None), 1, "\u{25e6}"),
        (mark(ListStyle::Bullet, 2, None), 1, "\u{25aa}"),
        (mark(ListStyle::Bullet, 3, None), 1, "\u{2022}"),
        (mark(ordered(OrderedStyle::Decimal), 0, None), 12, "12."),
        (mark(ordered(OrderedStyle::LowerAlpha), 0, None), 28, "ab."),
        (mark(ordered(OrderedStyle::UpperAlpha), 0, None), 3, "C."),
        (mark(ordered(OrderedStyle::LowerRoman), 0, None), 4, "iv."),
        (mark(ordered(OrderedStyle::UpperRoman), 0, None), 14, "XIV."),
        (
            mark(ListStyle::Todo(TodoMark::Open), 0, None),
            1,
            "\u{2610}",
        ),
        (
            mark(ListStyle::Todo(TodoMark::Done), 0, None),
            1,
            "\u{2611}",
        ),
        (
            mark(
                ordered(OrderedStyle::Decimal),
                0,
                Some(ListMarker {
                    before: Some('('),
                    after: Some(')'),
                }),
            ),
            3,
            "(3)",
        ),
        (
            mark(
                ordered(OrderedStyle::Decimal),
                0,
                Some(ListMarker {
                    before: None,
                    after: Some('-'),
                }),
            ),
            1,
            "1-",
        ),
        (
            mark(
                ListStyle::Bullet,
                0,
                Some(ListMarker {
                    before: Some('\u{27a2}'),
                    after: None,
                }),
            ),
            1,
            "\u{27a2}",
        ),
    ];
    for (mark, number, drawn) in cases {
        assert_eq!(
            marker_text(mark, nth(number)),
            drawn,
            "{mark:?} at {number}"
        );
    }
}

/// The markers the first window of `state` draws, by block.
fn drawn(state: &mut ProseState) -> HashMap<TreeID, String> {
    state
        .shaped_layout()
        .markers
        .into_iter()
        .map(|(id, (text, _))| (id, text))
        .collect()
}

/// `PROSE-FEAT-374`: the number drawn on each ordered item is the ordinal
/// the document reads for it. A nested run counts on its own level and
/// leaves the run of its parent open. A run that resumes after a paragraph
/// starts at one.
#[test]
fn the_drawn_number_is_the_ordinal_of_its_item() {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document");
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let decimal = BlockInit::ListItem {
        style: ListStyle::Ordered(OrderedStyle::Decimal),
    };
    let alpha = BlockInit::ListItem {
        style: ListStyle::Ordered(OrderedStyle::LowerAlpha),
    };
    let one = append(&mut state, decimal.clone(), "one");
    let two = append(&mut state, decimal.clone(), "two");
    let nested_a = append(&mut state, alpha.clone(), "nested a");
    let nested_b = append(&mut state, alpha, "nested b");
    let three = append(&mut state, decimal.clone(), "three");
    let _ = append(&mut state, BlockInit::Paragraph, "a break");
    let again = append(&mut state, decimal, "again");
    for nested in [nested_a, nested_b] {
        state.handle_command(ProseCommand::IndentList { block_id: nested });
    }
    let drawn = drawn(&mut state);
    let tree = crate::logic::document::blocks(state.document());
    let (decimal, alpha) = (OrderedStyle::Decimal, OrderedStyle::LowerAlpha);
    for (block, style, text) in [
        (one, decimal, "1."),
        (two, decimal, "2."),
        (nested_a, alpha, "a."),
        (nested_b, alpha, "b."),
        (three, decimal, "3."),
        (again, decimal, "1."),
    ] {
        let id = tree_id(block);
        assert_eq!(drawn.get(&id).map(String::as_str), Some(text), "{block:?}");
        let ordinal = document::numbering::compute_ordinal(&tree, &id).expect("an ordered item");
        assert_eq!(
            format!("{}.", style.spell(ordinal)),
            text,
            "the ordinal of {block:?}"
        );
    }
}
