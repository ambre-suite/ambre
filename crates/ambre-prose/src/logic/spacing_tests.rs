use super::*;
use crate::message::{BlockInit, DocChar, HeadingLevel, ParagraphKind, ProseCommand};
use ambre_core::index::{Len, Pos};

const NINE: Option<PrintLength<Pt>> = Some(NEW_SPACE_AFTER);
const HEADING: Option<PrintLength<Pt>> = Some(NEW_HEADING_SPACE_AFTER);
const NONE: Option<PrintLength<Pt>> = Some(PrintLength::<Pt>::ZERO);

fn new_document() -> ProseState {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    state.handle_command(ProseCommand::SeedNewDocument);
    state
}

fn own(state: &ProseState, id: &TreeID) -> Option<PrintLength<Pt>> {
    document::read_paragraph_style(&document::blocks(&state.doc), id).space_after
}

fn shown(state: &ProseState, id: &TreeID) -> Option<PrintLength<Pt>> {
    state.space_shown(id, &state.sheet())
}

fn pick(state: &mut ProseState, id: &TreeID, kind: ParagraphKind) {
    let at = (crate::logic::outcome::block_id(*id), Pos::<DocChar>::ZERO);
    state.set_selection_kind(at, at, kind);
}

fn root(state: &ProseState) -> TreeID {
    document::roots(&document::blocks(&state.doc))[0]
}

/// `PROSE-UI-285`: a change of the space of Body moves every paragraph of
/// a new document, since none stores a space.
#[test]
fn a_change_of_body_moves_each_paragraph_of_a_new_document() {
    let mut state = new_document();
    let id = root(&state);
    assert_eq!((own(&state, &id), shown(&state, &id)), (None, NINE));
    let twelve = Some(PrintLength::<Pt>::new(12.0));
    state.edit_style(
        &body_name(),
        &crate::message::StyleEdit::SetParagraph(ParagraphStyle {
            space_after: twelve,
            ..ParagraphStyle::default()
        }),
    );
    assert_eq!(shown(&state, &id), twelve);
}

/// `PROSE-UI-394`, `PROSE-UI-748`: the style list gives a heading its 10.5
/// points and a quote the 9 of the body. The paragraph stores none of them.
#[test]
fn a_block_keeps_its_space_through_each_kind_and_back() {
    let mut state = new_document();
    let id = root(&state);
    pick(&mut state, &id, ParagraphKind::Heading(HeadingLevel::H2));
    assert_eq!((own(&state, &id), shown(&state, &id)), (None, HEADING));
    pick(&mut state, &id, ParagraphKind::Heading(HeadingLevel::H3));
    assert_eq!(shown(&state, &id), HEADING, "another level keeps it");
    pick(&mut state, &id, ParagraphKind::Quote);
    assert_eq!((own(&state, &id), shown(&state, &id)), (None, NINE));
    pick(&mut state, &id, ParagraphKind::Body);
    assert_eq!((own(&state, &id), shown(&state, &id)), (None, NINE));
}

/// `PROSE-UI-394`: a paragraph an earlier release wrote holds its space
/// itself. It keeps it through a heading and back, as before.
#[test]
fn a_paragraph_that_stores_its_space_keeps_storing_it() {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    let id = root(&state);
    write_tight(&state.doc, &id, NINE).expect("the space writes");
    pick(&mut state, &id, ParagraphKind::Heading(HeadingLevel::H1));
    assert_eq!(own(&state, &id), HEADING);
    pick(&mut state, &id, ParagraphKind::Body);
    assert_eq!(own(&state, &id), NINE);
}

/// `PROSE-UI-738`: a cell, a note and a band stand tight in a new
/// document. In a document whose Body gives no space, they store nothing.
#[test]
fn a_cell_a_note_and_a_band_store_no_space_below() {
    for (mut state, wanted) in [
        (new_document(), NONE),
        (
            ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built"),
            None,
        ),
    ] {
        let first = root(&state);
        let table = state
            .mint_table(None, Some(first), Len::new(2), Len::new(2))
            .unwrap_or_else(|_| panic!("the table lands"));
        let tree = document::blocks(&state.doc);
        let rows = document::children_of(&tree, Some(table));
        for row in &rows {
            for cell in document::children_of(&tree, Some(*row)) {
                let text = document::children_of(&tree, Some(cell))[0];
                assert_eq!(own(&state, &text), wanted);
            }
        }
        let note = state
            .write_note(&state.ids.mint(), "a note")
            .expect("the note lands");
        assert_eq!(own(&state, &note), wanted);
        state.handle_command(ProseCommand::InsertBlock {
            parent_id: None,
            after_id: Some(crate::logic::outcome::block_id(first)),
            init: BlockInit::SectionBreak,
            style_id: None,
        });
        let bands: Vec<TreeID> = document::blocks(&state.doc)
            .nodes()
            .into_iter()
            .filter(|id| {
                document::node_of(&document::blocks(&state.doc), id)
                    .is_some_and(|node| node.contains(NodeKey::Band))
            })
            .collect();
        assert!(!bands.is_empty(), "the break brings its bands");
        for band in bands {
            assert_eq!(own(&state, &band), wanted);
        }
    }
}
