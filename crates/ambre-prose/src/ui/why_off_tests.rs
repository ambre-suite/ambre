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
        assert_eq!(why(taken(), id), None);
        assert_eq!(
            why(cells(), id),
            Some("A format is copied from text, not from cells")
        );
    }
}

fn taken() -> Place {
    Place {
        format: FormatTaken::Yes,
        ..Place::default()
    }
}

/// `PROSE-UI-709`: a format is copied before it is laid.
#[test]
fn a_paste_of_a_format_asks_for_a_copy() {
    let none = Place::default();
    assert_eq!(why(none, c::COPY_FORMAT), None);
    assert_eq!(why(none, c::PASTE_FORMAT), Some("Copy a format first"));
    assert_eq!(why(taken(), c::PASTE_FORMAT), None);
}

/// `PROSE-UI-710`: a merge asks for two cells it can join.
#[test]
fn a_merge_asks_for_two_cells() {
    let count = ambre_core::Count::new;
    let of = |rows, cols| Place {
        table: TableFocus::Cells {
            cells: count(rows * cols),
            rows: count(rows),
            cols: count(cols),
        },
        ..text()
    };
    let reasons = |place| {
        [c::TABLE_MERGE, c::TABLE_MERGE_ACROSS, c::TABLE_MERGE_DOWN].map(|id| why(place, id))
    };
    let caret = Place {
        table: TableFocus::Caret,
        ..Place::default()
    };
    let two = Some("Select two cells or more first");
    assert_eq!(reasons(caret), [two; 3]);
    assert_eq!(reasons(of(1, 1)), [two; 3]);
    let two_columns = Some("Select cells of two columns or more first");
    assert_eq!(reasons(of(2, 1)), [None, two_columns, None]);
    let two_rows = Some("Select cells of two rows or more first");
    assert_eq!(reasons(of(1, 2)), [None, None, two_rows]);
    assert_eq!(reasons(of(2, 2)), [None; 3]);
}

/// `PROSE-UI-711`: a block of code and a table of contents become no heading,
/// and code still takes a mark.
#[test]
fn code_and_contents_become_no_heading() {
    let on = |block| Place {
        block,
        ..Place::default()
    };
    for (id, _) in c::HEADING_LEVELS {
        let code = Some("A block of code cannot be a heading");
        assert_eq!(why(on(Block::Code), id), code);
        assert!(why(on(Block::Contents), id).is_some());
        assert_eq!(why(Place::default(), id), None);
    }
    assert!(why(on(Block::Contents), c::FOOTNOTE).is_some());
    assert_eq!(why(on(Block::Code), c::FOOTNOTE), None);
    assert_eq!(why(on(Block::Code), c::BOLD), None);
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
    let separator = Some("A cell holds no separator");
    assert_eq!(why(caret, c::INSERT_SEPARATOR), separator);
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
        (
            c::PICTURE_MENU.as_slice(),
            Block::Picture,
            "Select a picture first",
        ),
        (
            c::CONTENTS_MENU.as_slice(),
            Block::Contents,
            "Put the caret in a table of contents first",
        ),
    ] {
        for &id in menu {
            assert_eq!(why(Place::default(), id), Some(words), "{id:?}");
            assert_eq!(why(on(block), id), None, "{id:?}");
        }
    }
    for id in [c::JUSTIFY, c::COPY_FORMAT, c::PASTE_FORMAT] {
        assert!(why(on(Block::Picture), id).is_some(), "{id:?}");
        let place = Place {
            format: FormatTaken::Yes,
            ..on(Block::Contents)
        };
        assert_eq!(why(place, id), None, "{id:?}");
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
        // `PROSE-UI-712`: the alignment of a band has three places.
        let justified =
            (aside == Aside::Band).then_some("A header and a footer stand left, centred or right");
        assert_eq!(why(place, c::JUSTIFY), justified);
        assert_eq!(why(place, c::ALIGN_CENTRE), None);
        for id in c::NOTE_MENU {
            let words = (aside == Aside::Band).then_some("Put the caret in a footnote first");
            assert_eq!(why(place, id), words, "{id:?}");
        }
    }
    assert!(blocks.iter().all(|&id| why(Place::default(), id).is_none()));
}

/// `PROSE-UI-706`: a header and a footer take the three other alignments.
#[test]
fn a_band_is_never_justified() {
    let band = Place {
        aside: Aside::Band,
        ..Place::default()
    };
    let words = Some("A header and a footer stand left, centred or right");
    assert_eq!(why(band, c::JUSTIFY), words);
    for id in [c::ALIGN_LEFT, c::ALIGN_CENTRE, c::ALIGN_RIGHT] {
        assert_eq!(why(band, id), None, "{id:?}");
    }
    let note = Place {
        aside: Aside::Note,
        ..Place::default()
    };
    assert_eq!(why(note, c::JUSTIFY), None);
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

/// `PROSE-UI-739`: a selected picture and a table of contents take no cross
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
                Some("Put the caret in a text first")
            );
        }
    }
}
