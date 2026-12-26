//! The frames of the style commands: what a create and an update to match
//! leave alone (`features/ambre-spec-prose-style-management.md section 3`).

use crate::logic::ProseState;
use crate::logic::document::sheet::{StyleKind, read_sheet};
use crate::logic::document::{self, Root};
use crate::logic::outcome::tree_id;
use crate::logic::selection::tests::two_paragraphs;
use crate::message::{
    Align, BlockId, DocChar, ParagraphStyle, ProseCommand, StyleCommand, StyleId,
};
use ambre_core::index::Pos;
use ambre_core::{Opaque, PrintLength, Pt};
use loro::LoroValue;

type Spot = (BlockId, Pos<DocChar>);

/// Three paragraphs: the two of the selection, then one outside it, which
/// names a style of its own, "Old".
fn three_with_a_style() -> (ProseState, Spot, Spot, BlockId, StyleId) {
    let mut state = ProseState::new().expect("a document is built");
    let (_, second, anchor, focus) = two_paragraphs(&mut state);
    state.handle_command(ProseCommand::SplitBlock {
        block_id: second,
        pos: Pos::<DocChar>::new(5),
    });
    let third = state.root_blocks()[2];
    state.handle_command(ProseCommand::InsertText {
        block_id: third,
        pos: Pos::<DocChar>::ZERO,
        text: "outside".to_owned(),
    });
    let at = (third, Pos::<DocChar>::ZERO);
    state.handle_command(ProseCommand::SetSelectionParagraph {
        anchor: at,
        focus: at,
        style: ParagraphStyle {
            align: Some(Align::Right),
            ..ParagraphStyle::default()
        },
    });
    state.handle_command(ProseCommand::Style(
        StyleCommand::CreateStyleFromSelection {
            anchor: at,
            focus: at,
            name: Opaque::new("Old".to_owned()),
            kind: StyleKind::Paragraph,
        },
    ));
    let old = state.style_of(&third).expect("the third block names Old");
    (state, anchor, focus, third, old)
}

/// What the frame holds: the text of every block, the attributes of the
/// block outside the selection, the entry of `Old`, and the annotations.
fn frame(state: &ProseState, outside: BlockId, old: &StyleId) -> Vec<LoroValue> {
    let mut held: Vec<LoroValue> = state
        .root_blocks()
        .iter()
        .map(|block| LoroValue::from(state.text_of(block).unwrap_or_default()))
        .collect();
    let tree = document::blocks(&state.doc);
    held.push(
        tree.get_meta(tree_id(outside))
            .map(|meta| meta.get_deep_value())
            .unwrap_or(LoroValue::Null),
    );
    let styles = document::root_map(&state.doc, Root::Styles).get_deep_value();
    let LoroValue::Map(styles) = styles else {
        return held;
    };
    held.push(styles.get(old.as_str()).cloned().unwrap_or(LoroValue::Null));
    held.push(document::root_map(&state.doc, Root::Annots).get_deep_value());
    held
}

/// `PROSE-STYLE-050`: creating a style changes no text, no anchor, no other
/// style and no block outside the selection.
#[test]
fn a_create_leaves_the_text_and_whatever_lies_outside_the_selection() {
    let (mut state, anchor, focus, outside, old) = three_with_a_style();
    let before = frame(&state, outside, &old);
    for kind in [StyleKind::Paragraph, StyleKind::Character] {
        let (anchor, focus) = match kind {
            StyleKind::Paragraph => (anchor, focus),
            StyleKind::Character => (anchor, (anchor.0, Pos::<DocChar>::new(3))),
        };
        let out = state.handle_command(ProseCommand::Style(
            StyleCommand::CreateStyleFromSelection {
                anchor,
                focus,
                name: Opaque::new(format!("New {kind:?}")),
                kind,
            },
        ));
        assert!(out.update.is_some(), "{kind:?} is made");
        assert_eq!(frame(&state, outside, &old), before, "{kind:?}");
    }
    assert_eq!(read_sheet(&state.doc, &state.roots).live().count(), 3);
}

/// `PROSE-STYLE-060`: an update to match writes no block outside the
/// selection, and no other style.
#[test]
fn an_update_to_match_leaves_the_other_blocks_and_styles() {
    let (mut state, anchor, focus, outside, old) = three_with_a_style();
    state.handle_command(ProseCommand::Style(
        StyleCommand::CreateStyleFromSelection {
            anchor,
            focus,
            name: Opaque::new("Lead".to_owned()),
            kind: StyleKind::Paragraph,
        },
    ));
    state.handle_command(ProseCommand::SetSelectionParagraph {
        anchor,
        focus,
        style: ParagraphStyle {
            space_after: Some(PrintLength::<Pt>::new(9.0)),
            ..ParagraphStyle::default()
        },
    });
    let before = frame(&state, outside, &old);
    let out = state.handle_command(ProseCommand::Style(StyleCommand::UpdateStyleToMatch {
        anchor,
        focus,
    }));
    assert!(out.update.is_some(), "the style takes the setting");
    assert_eq!(frame(&state, outside, &old), before);
}
