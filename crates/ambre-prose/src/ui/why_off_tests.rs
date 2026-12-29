//! Why each command of the page is off, place by place.

use super::*;

fn why(place: Place, id: StaticKey<Commands>) -> Option<&'static str> {
    place.why_off(id).map(|words| words.en)
}

fn cells() -> Place {
    let count = ambre_core::Count::new;
    Place {
        selected: TextSelected::Held,
        table: TableFocus::Cells {
            cells: count(2),
            rows: count(1),
            cols: count(2),
        },
        ..Place::default()
    }
}

fn text() -> Place {
    Place {
        selected: TextSelected::Held,
        ..Place::default()
    }
}

/// `PROSE-UI-689`: a command that acts on text is off with none selected,
/// and over cells the link and the comment are off alone.
#[test]
fn a_command_of_a_selection_asks_for_one() {
    let asks = Some("Select some text first");
    let commands = [
        c::LINK,
        c::COMMENT,
        c::COMMENT_SELECTION,
        c::CLEAR_FORMATTING,
        c::ZOOM_TO_SELECTION,
    ];
    for id in commands {
        assert_eq!(why(Place::default(), id), asks, "{id:?}");
        assert_eq!(why(text(), id), None, "{id:?}");
    }
    let over_cells: Vec<_> = commands.map(|id| why(cells(), id)).into();
    assert_eq!(over_cells, [asks, asks, asks, None, None]);
}

/// `PROSE-UI-690`: cells neither give nor take a format, and say so.
#[test]
fn cells_say_that_they_copy_no_format() {
    for id in [c::COPY_FORMAT, c::PASTE_FORMAT] {
        assert_eq!(why(Place::default(), id), None);
        assert_eq!(
            why(cells(), id),
            Some("A format is copied from text, not from cells")
        );
    }
}

/// `PROSE-UI-691`: outside a table its commands ask for one, and the split
/// of a cell asks for a merged one.
#[test]
fn a_command_of_a_table_asks_for_its_table() {
    let outside = Some("Put the caret in a table first");
    for id in [c::TABLE_DELETE, c::TABLE_SELECT_ROW, c::TABLE_UNMERGE] {
        assert_eq!(why(text(), id), outside, "{id:?}");
    }
    let caret = Place {
        table: TableFocus::Caret,
        ..Place::default()
    };
    assert_eq!(why(caret, c::TABLE_DELETE), None);
    assert_eq!(
        why(caret, c::TABLE_UNMERGE),
        Some("Put the caret in a merged cell first")
    );
    let merged = Place {
        merged: Merged::Whole,
        ..caret
    };
    assert_eq!(why(merged, c::TABLE_UNMERGE), None);
    assert_eq!(why(caret, c::INSERT_TABLE), Some("A cell holds no table"));
}

/// `PROSE-UI-693`: the commands of a picture and of a table of contents ask
/// for theirs, neither takes a mark, and a picture takes no format.
#[test]
fn a_command_of_a_block_asks_for_its_block() {
    let on = |block| Place {
        block,
        ..Place::default()
    };
    for (menu, block, words) in [
        (c::PICTURE_MENU, Block::Picture, "Select a picture first"),
        (
            c::CONTENTS_MENU,
            Block::Contents,
            "Put the caret in a table of contents first",
        ),
    ] {
        for id in menu {
            assert_eq!(why(Place::default(), id), Some(words), "{id:?}");
            assert_eq!(why(on(block), id), None, "{id:?}");
        }
    }
    for id in [c::JUSTIFY, c::COPY_FORMAT, c::PASTE_FORMAT] {
        assert!(why(on(Block::Picture), id).is_some(), "{id:?}");
        assert_eq!(why(on(Block::Contents), id), None, "{id:?}");
    }
    for block in [Block::Picture, Block::Contents] {
        assert!(why(on(block), c::BOLD).is_some(), "{block:?}");
    }
    assert_eq!(why(on(Block::Picture), c::ALIGN_CENTRE), None);
}

/// `PROSE-UI-610`, `PROSE-UI-692`: a band and a note take no block and no
/// paragraph, and the commands of a note ask for one.
#[test]
fn a_band_and_a_note_hold_one_line_of_text() {
    let blocks = [
        c::INSERT_TEXT,
        c::INSERT_PICTURE,
        c::INSERT_TABLE,
        c::INSERT_SEPARATOR,
        c::FOOTNOTE,
    ];
    for aside in [Aside::Band, Aside::Note] {
        let place = Place {
            aside,
            ..Place::default()
        };
        for id in blocks {
            let words = Some("A header, a footer and a note hold text only");
            assert_eq!(why(place, id), words, "{id:?}");
        }
        for id in c::NOTE_MENU {
            let words = (aside == Aside::Band).then_some("Put the caret in a footnote first");
            assert_eq!(why(place, id), words, "{id:?}");
        }
    }
    assert!(blocks.iter().all(|&id| why(Place::default(), id).is_none()));
}

/// `PROSE-UI-692`: the review commands ask for a suggestion, and no
/// suggestion holds a footnote or its deletion.
#[test]
fn suggestions_turn_off_what_they_cannot_hold() {
    for id in [c::ACCEPT_SUGGESTION, c::REJECT_SUGGESTION] {
        let words = Some("Put the caret in a suggestion first");
        assert_eq!(why(Place::default(), id), words);
        let held = Place {
            suggestion: CaretSuggestion::Held,
            ..Place::default()
        };
        assert_eq!(why(held, id), None);
    }
    let suggesting = Place {
        mode: EditMode::Suggesting,
        ..Place::default()
    };
    let note = Place {
        aside: Aside::Note,
        ..suggesting
    };
    let off = "off while you suggest changes";
    assert!(why(suggesting, c::FOOTNOTE).unwrap().ends_with(off));
    assert!(why(suggesting, c::INSERT_REFERENCE).unwrap().ends_with(off));
    assert_eq!(why(Place::default(), c::INSERT_REFERENCE), None);
    assert!(why(note, c::DELETE_FOOTNOTE).unwrap().ends_with(off));
    assert_eq!(why(note, c::FOOTNOTE_CALL), None);
}

/// `PROSE-UI-702`: the two moves run on a block of the page. They say why
/// they are off in a header, in a note and while the user suggests changes.
#[test]
fn a_block_moves_in_the_page_alone() {
    let page = Place::default();
    for id in [c::MOVE_UP, c::MOVE_DOWN] {
        assert_eq!(page.why_off(id), None);
        for aside in [Aside::Band, Aside::Note] {
            let place = Place { aside, ..page };
            assert_eq!(place.why_off(id), Some(NO_BLOCK_IN_A_BAND));
        }
        let mode = EditMode::Suggesting;
        let place = Place { mode, ..page };
        assert_eq!(place.why_off(id), Some(NO_MOVE_SUGGESTED));
    }
    let first = Place {
        beyond: (Beyond::Nothing, Beyond::Block),
        ..page
    };
    assert_eq!(first.why_off(c::MOVE_UP), Some(NO_BLOCK_ABOVE));
    assert_eq!(first.why_off(c::MOVE_DOWN), None);
    let last = Place {
        beyond: (Beyond::Block, Beyond::Nothing),
        ..page
    };
    assert_eq!(last.why_off(c::MOVE_DOWN), Some(NO_BLOCK_BELOW));
}

/// `PROSE-UI-732`: a selected picture and a table of contents take no cross
/// reference, whatever the mode.
#[test]
fn a_reference_asks_for_a_caret_in_the_text() {
    for block in [Block::Picture, Block::Contents] {
        for mode in [EditMode::Editing, EditMode::Suggesting] {
            let place = Place {
                block,
                mode,
                ..Place::default()
            };
            assert_eq!(
                why(place, c::INSERT_REFERENCE),
                Some("Put the caret in the text first")
            );
        }
    }
}
