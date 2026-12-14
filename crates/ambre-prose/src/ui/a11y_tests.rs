use crate::message::DocChar;
use crate::message::HeadingLevel;
use crate::message::{BlockInit, CursorPosition};
use ambre_core::index::Pos;
use ambre_core::{Px, View};

use crate::logic::ProseState;
use crate::ui::state::ProseUiState;
use crate::ui::tests::append;

/// `CHROME-023`: a page announces the block at the caret by its kind and
/// its text. An empty block is announced as empty, and nothing is said
/// before a caret exists.
#[test]
fn a_page_announces_the_block_at_the_caret() {
    let mut logic = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    logic.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let title = append(
        &mut logic,
        BlockInit::Heading {
            level: HeadingLevel::H1,
        },
        "Introduction",
    );
    let body = append(&mut logic, BlockInit::Paragraph, "");
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    if let Some(event) = logic.layout_event() {
        ui.apply_event(&event);
    }
    assert_eq!(ui.caret_announcement(), None, "no caret, nothing to say");

    ui.cursor = Some(CursorPosition {
        block_id: title,
        offset: Pos::<DocChar>::new(3),
        anchor: None,
    });
    assert_eq!(
        ui.caret_announcement(),
        Some((title, "Heading, Introduction".to_owned()))
    );
    ui.cursor = Some(CursorPosition {
        block_id: body,
        offset: Pos::<DocChar>::ZERO,
        anchor: None,
    });
    assert_eq!(
        ui.caret_announcement(),
        Some((body, "Paragraph, empty".to_owned()))
    );
}
