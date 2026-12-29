use super::*;
use crate::logic::document::{Orientation, PageFormat};
use crate::logic::outcome::tree_id;
use crate::message::{
    Align, BandState, BlockId, BlockInit, BlockType, DocChar, FirstPage, PageMargin, PageNumbering,
    PageStart, ProseCommand, ProseEvent, SectionBands,
};
use ambre_core::index::Pos;
use ambre_core::{Bounded, Mm, PeerId, PrintLength};

fn mm(length: f32) -> PrintLength<Mm> {
    PrintLength::<Mm>::new(length)
}

fn insert(state: &mut ProseState, init: BlockInit) -> BlockId {
    let after_id = state.root_blocks().last().copied();
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id,
        init,
        style_id: None,
    });
    *state.root_blocks().last().expect("a block")
}

/// A paragraph, a section break and a paragraph.
fn document() -> (ProseState, BlockId) {
    let mut state = ProseState::with_peer(PeerId::new(1)).expect("a document");
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let opened = insert(&mut state, BlockInit::SectionBreak);
    insert(&mut state, BlockInit::Paragraph);
    (state, opened)
}

fn peer(state: &ProseState, id: u64) -> ProseState {
    let mut other = ProseState::with_peer(PeerId::new(id)).expect("a document");
    other
        .import_snapshot(&state.export_snapshot())
        .expect("the document opens");
    other
}

/// Give each of the two what the other wrote.
fn exchange(alice: &mut ProseState, bob: &mut ProseState) {
    let (from_alice, from_bob) = (alice.export_snapshot(), bob.export_snapshot());
    alice.import_snapshot(&from_bob).expect("a merge");
    bob.import_snapshot(&from_alice).expect("a merge");
    assert_eq!(
        alice.document().state_frontiers(),
        bob.document().state_frontiers()
    );
    assert_eq!(alice.sections(), bob.sections());
}

fn set(state: &mut ProseState, block_id: BlockId, edit: SectionEdit) -> Option<ProseRefusal> {
    let outcome = state.handle_command(ProseCommand::SetSection { block_id, edit });
    outcome.display.into_iter().find_map(|event| match event {
        ProseEvent::Error(e) => Some(e.reason),
        _ => None,
    })
}

fn landscape() -> SectionEdit {
    SectionEdit::Page(PageEdit::Sheet {
        width: mm(297.0),
        height: mm(210.0),
    })
}

fn margin(margin: PageMargin, to: f32) -> SectionEdit {
    SectionEdit::Page(PageEdit::Margin { margin, to: mm(to) })
}

/// A break no user of this build writes: it stores no page.
fn bare_break(state: &mut ProseState) -> BlockId {
    let opened = insert(state, BlockInit::SectionBreak);
    let tree = document::blocks(&state.doc);
    let attrs = document::attrs_read(&tree, &tree_id(opened)).expect("the settings");
    for key in [
        document::AttrKey::Sheet,
        document::AttrKey::MarginTop,
        document::AttrKey::MarginBottom,
        document::AttrKey::MarginLeft,
        document::AttrKey::MarginRight,
    ] {
        attrs.delete(key).expect("the key goes");
    }
    state.doc.commit();
    opened
}

/// `PROSE-200`: a new break takes the page of the part it splits. A later
/// change of that part, or of the document, leaves it as it is.
#[test]
fn a_new_break_copies_the_page_of_the_part_it_splits() {
    let (mut state, second) = document();
    assert_eq!(set(&mut state, second, landscape()), None);
    let third = insert(&mut state, BlockInit::SectionBreak);
    let widths = |state: &ProseState| -> Vec<f32> {
        let of = |part: &document::section::Section| part.page.width.get();
        state.sections().iter().map(of).collect()
    };
    assert_eq!(widths(&state), [210.0, 297.0, 297.0]);
    let small = SectionEdit::Page(PageEdit::Sheet {
        width: mm(148.0),
        height: mm(210.0),
    });
    assert_eq!(set(&mut state, second, small), None);
    assert_eq!(widths(&state), [210.0, 148.0, 297.0]);
    state.handle_command(ProseCommand::SetPageFormat {
        format: PageFormat {
            margin_top: mm(33.0),
            ..PageFormat::default()
        },
    });
    let tops: Vec<_> = state.sections().iter().map(|p| p.page.margin_top).collect();
    assert_eq!(tops, [mm(33.0), mm(20.0), mm(20.0)]);
    // The text of a part whose break goes takes the page before it.
    state.handle_command(ProseCommand::DeleteBlock { block_id: third });
    assert_eq!(widths(&state), [210.0, 148.0]);
}

/// `PROSE-UI-764`: one change reaches every part, and nothing else of their
/// pages. One undo takes it back. A part it leaves no room in refuses it whole.
#[test]
fn a_change_of_every_page_is_one_command_and_one_undo() {
    let (mut state, second) = document();
    assert_eq!(set(&mut state, second, landscape()), None);
    let before = state.sections();
    let every = |state: &mut ProseState, margin, to| {
        state.handle_command(ProseCommand::SetEveryPage {
            edit: PageEdit::Margin { margin, to: mm(to) },
        })
    };
    assert!(every(&mut state, PageMargin::Left, 31.0).update.is_some());
    let after = state.sections();
    assert!(after.iter().all(|part| part.page.margin_left == mm(31.0)));
    assert_eq!(after[1].page.width, mm(297.0));
    assert_eq!(after[0].page.width, mm(210.0));
    state.handle_command(ProseCommand::Undo);
    assert_eq!(state.sections(), before);
    // The sheet on its side has room, the one that stands has none.
    assert!(every(&mut state, PageMargin::Left, 200.0).update.is_none());
    assert_eq!(state.sections(), before);
    // The value every part holds writes nothing.
    assert!(every(&mut state, PageMargin::Left, 20.0).update.is_none());
}

/// `PROSE-FEAT-555`: a part that takes bands of its own starts with a copy of
/// those it drew, text, state and alignment. A change of one side then leaves
/// the other.
#[test]
fn a_part_starts_its_own_bands_with_a_copy() {
    let (mut state, opened) = document();
    state.handle_command(ProseCommand::SetHeaderEnabled {
        shown: BandState::On,
    });
    let of_document = block_id(state.sections()[0].bands.header.block.expect("a header"));
    let write = |state: &mut ProseState, block_id, text: &str| {
        state.handle_command(ProseCommand::InsertText {
            block_id,
            pos: Pos::<DocChar>::ZERO,
            text: text.to_owned(),
        });
    };
    write(&mut state, of_document, "Handbook");
    state.handle_command(ProseCommand::SetBandAlign {
        block_id: of_document,
        align: Align::Right,
    });
    let own = SectionEdit::Bands(SectionBands::Own);
    assert_eq!(set(&mut state, opened, own), None);
    let bands = state.sections()[1].bands;
    let header = block_id(bands.header.block.expect("a header"));
    assert_ne!(header, of_document);
    assert_eq!(state.text_of(&header).as_deref(), Some("Handbook"));
    assert_eq!(bands.header.align, Align::Right);
    assert!(bands.header_enabled.is_on() && !bands.footer_enabled.is_on());
    write(&mut state, header, "Plan. ");
    assert_eq!(state.text_of(&of_document).as_deref(), Some("Handbook"));
    // Off and on again finds the band it wrote, and copies nothing over it.
    let before = SectionEdit::Bands(SectionBands::AsBefore);
    assert_eq!(set(&mut state, opened, before), None);
    assert_eq!(set(&mut state, opened, own), None);
    assert_eq!(state.text_of(&header).as_deref(), Some("Plan. Handbook"));
}

/// `PROSE-180`: a part takes each setting it does not store from the part
/// before, and the first one from the document.
#[test]
fn a_part_starts_as_the_part_before() {
    let mut state = ProseState::with_peer(PeerId::new(1)).expect("a document");
    let second = bare_break(&mut state);
    let third = bare_break(&mut state);
    let parts = state.sections();
    assert_eq!(
        parts.iter().map(|part| part.opened_by).collect::<Vec<_>>(),
        [None, Some(tree_id(second)), Some(tree_id(third))]
    );
    assert!(parts.iter().all(|part| part.page == PageFormat::default()));
    assert_eq!(set(&mut state, second, landscape()), None);
    assert_eq!(set(&mut state, third, margin(PageMargin::Left, 40.0)), None);
    let parts = state.sections();
    assert_eq!(parts[0].page, PageFormat::default());
    assert_eq!(parts[1].page.width, mm(297.0));
    assert_eq!(parts[2].page.width, mm(297.0));
    assert_eq!(parts[1].page.margin_left, mm(20.0));
    assert_eq!(parts[2].page.margin_left, mm(40.0));
    // The document keeps its page, and a change of it reaches the two parts.
    assert_eq!(state.page_orientation(), Some(Orientation::Portrait));
    state.handle_command(ProseCommand::SetPageFormat {
        format: PageFormat {
            margin_top: mm(33.0),
            ..PageFormat::default()
        },
    });
    assert!(
        state
            .sections()
            .iter()
            .all(|part| part.page.margin_top == mm(33.0))
    );
}

/// `PROSE-181`: a break in a cell, a list item, a band or a note opens no part
/// and shows nothing. The document keeps it.
#[test]
fn a_break_out_of_the_body_opens_no_part() {
    use crate::logic::tables::tests::{cell_at, document_with_table};
    let (mut state, table) = document_with_table(PeerId::new(1), 1, 1);
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let cell = cell_at(&state, table, 0, 0);
    let item = insert(
        &mut state,
        BlockInit::ListItem {
            style: crate::message::ListStyle::Bullet,
        },
    );
    state.handle_command(ProseCommand::SetHeaderEnabled {
        shown: BandState::On,
    });
    let header = state.bands().header.expect("a header");
    state.handle_command(ProseCommand::InsertFootnote {
        block_id: item,
        pos: Pos::<DocChar>::ZERO,
        note_text: "A note.".to_owned(),
    });
    let note = state
        .shaped_layout()
        .layout
        .blocks
        .iter()
        .flat_map(|block| block.notes.clone())
        .next()
        .expect("a note")
        .block_id;
    let pages = state.shaped_layout().layout.page_count;
    for parent in [cell, tree_id(item), tree_id(header), note] {
        // The command refuses the place, so a peer writes it.
        let refused = state.handle_command(ProseCommand::InsertBlock {
            parent_id: Some(block_id(parent)),
            after_id: None,
            init: BlockInit::SectionBreak,
            style_id: None,
        });
        assert!(refused.update.is_none());
        let misplaced = document::create_block(&state.doc, Some(parent), BlockType::SectionBreak)
            .expect("a peer's block");
        state.doc.commit();
        assert_eq!(state.sections().len(), 1);
        assert_eq!(
            set(&mut state, block_id(misplaced), landscape()),
            Some(ProseRefusal::NotASectionBreak(block_id(misplaced)))
        );
        let mut read = peer(&state, 2);
        read.load_faces(&crate::logic::layout::fonts::shipped_faces());
        let layout = read.shaped_layout();
        assert_eq!(layout.layout.page_count, pages);
        assert!(
            layout
                .layout
                .blocks
                .iter()
                .all(|block| block.block_id != misplaced)
        );
        assert_eq!(
            read.block_type_of(&block_id(misplaced)),
            Some(BlockType::SectionBreak)
        );
    }
}

/// `PROSE-181`: a break of the body moved into a list item closes its part,
/// and the page it opened goes with it.
#[test]
fn a_break_a_peer_moves_into_a_list_closes_its_part() {
    let (mut state, opened) = document();
    let item = insert(
        &mut state,
        BlockInit::ListItem {
            style: crate::message::ListStyle::Bullet,
        },
    );
    let pages = |state: &mut ProseState| state.shaped_layout().layout.page_count.to_usize();
    assert_eq!(pages(&mut state), 2);
    let mut bob = peer(&state, 2);
    document::blocks(&bob.doc)
        .mov(tree_id(opened), tree_id(item))
        .expect("a peer moves the break");
    bob.doc.commit();
    exchange(&mut state, &mut bob);
    assert_eq!(state.sections().len(), 1);
    assert_eq!(pages(&mut state), 1);
}

/// `PROSE-182`: the bands of a part come with its break. Two members who write
/// its header at once write in one paragraph.
#[test]
fn two_members_write_the_header_of_one_part() {
    let (mut alice, opened) = document();
    let mut bob = peer(&alice, 2);
    for (state, text) in [(&mut alice, "Report "), (&mut bob, "Draft ")] {
        for edit in [
            SectionEdit::Bands(SectionBands::Own),
            SectionEdit::Header(BandState::On),
        ] {
            assert_eq!(set(state, opened, edit), None);
        }
        let header = state.sections()[1].bands.header.block.expect("a header");
        state.handle_command(ProseCommand::InsertText {
            block_id: block_id(header),
            pos: Pos::<DocChar>::ZERO,
            text: text.to_owned(),
        });
    }
    exchange(&mut alice, &mut bob);
    let part = alice.sections()[1];
    assert!(part.bands.header_enabled.is_on());
    let header = block_id(part.bands.header.block.expect("a header"));
    let text = alice.text_of(&header).expect("a text");
    assert!(
        text.contains("Report ") && text.contains("Draft "),
        "{text}"
    );
    // The band of a part is aligned as a band of the document is.
    alice.handle_command(ProseCommand::SetBandAlign {
        block_id: header,
        align: Align::Center,
    });
    assert_eq!(alice.sections()[1].bands.header.align, Align::Center);
    assert_eq!(alice.sections()[0].bands.header.align, Align::Left);
}

/// `PROSE-183`: two members who change two settings of one part keep both. Two
/// who set its sheet leave one of the two sheets, and no mix.
#[test]
fn two_settings_of_one_part_both_land() {
    let (mut alice, opened) = document();
    let mut bob = peer(&alice, 2);
    assert_eq!(set(&mut alice, opened, landscape()), None);
    assert_eq!(set(&mut bob, opened, margin(PageMargin::Top, 35.0)), None);
    exchange(&mut alice, &mut bob);
    let page = alice.sections()[1].page;
    assert_eq!(
        (page.width, page.height, page.margin_top),
        (mm(297.0), mm(210.0), mm(35.0))
    );
    // One changes the height alone, the other both sides.
    for (state, width, height) in [(&mut alice, 297.0, 150.0), (&mut bob, 100.0, 200.0)] {
        let edit = SectionEdit::Page(PageEdit::Sheet {
            width: mm(width),
            height: mm(height),
        });
        assert_eq!(set(state, opened, edit), None);
    }
    exchange(&mut alice, &mut bob);
    let page = alice.sections()[1].page;
    let sheet = (page.width.get(), page.height.get());
    assert!(
        sheet == (297.0, 150.0) || sheet == (100.0, 200.0),
        "{sheet:?}"
    );
}

/// `PROSE-184`: one member deletes a break while another sets its page. The
/// part goes, and an undo gives it back with the new page.
#[test]
fn a_deleted_break_comes_back_with_the_page_another_set() {
    let (mut alice, opened) = document();
    let mut bob = peer(&alice, 2);
    alice.handle_command(ProseCommand::DeleteBlock { block_id: opened });
    assert_eq!(set(&mut bob, opened, landscape()), None);
    exchange(&mut alice, &mut bob);
    assert_eq!(alice.sections().len(), 1);
    assert_eq!(alice.sections()[0].page, PageFormat::default());
    alice.handle_command(ProseCommand::Undo);
    assert_eq!(alice.sections()[1].page.width, mm(297.0));
}

/// `PROSE-185`: two members who add a break at one place leave two parts, in
/// one order for both, and each keeps its settings.
#[test]
fn two_breaks_at_one_place_open_two_parts() {
    let mut alice = ProseState::with_peer(PeerId::new(1)).expect("a document");
    let mut bob = peer(&alice, 2);
    let first = insert(&mut alice, BlockInit::SectionBreak);
    let second = insert(&mut bob, BlockInit::SectionBreak);
    assert_eq!(set(&mut alice, first, landscape()), None);
    assert_eq!(set(&mut bob, second, margin(PageMargin::Top, 35.0)), None);
    exchange(&mut alice, &mut bob);
    let parts = alice.sections();
    assert_eq!(parts, bob.sections());
    assert_eq!(parts.len(), 3);
    let part = |id| {
        parts
            .iter()
            .find(|part| part.opened_by == Some(tree_id(id)))
            .expect("a part")
    };
    assert_eq!(part(first).page.width, mm(297.0));
    assert_eq!(part(second).page.margin_top, mm(35.0));
}

/// `PROSE-188`: a part numbers its pages after the part before, or from 0 to
/// 9,999. A number a peer wrote outside reads as the nearest of the two.
#[test]
fn the_first_number_of_a_part_is_held_to_its_bounds() {
    let (mut state, opened) = document();
    let start = |n| PageNumbering::From(Bounded::<PageStart>::saturating_from(n));
    assert_eq!(state.sections()[1].numbers, PageNumbering::Continue);
    assert_eq!(
        set(&mut state, opened, SectionEdit::Numbers(start(0))),
        None
    );
    assert_eq!(state.sections()[1].numbers, start(0));
    let tree = document::blocks(&state.doc);
    let attrs = document::attrs_read(&tree, &tree_id(opened)).expect("the settings");
    for (stored, read) in [(i64::MAX, 9_999), (-3, 0)] {
        attrs
            .insert(document::AttrKey::NumStart, stored)
            .expect("a peer's number");
        state.doc.commit();
        assert_eq!(state.sections()[1].numbers, start(read));
    }
    let after = SectionEdit::Numbers(PageNumbering::Continue);
    assert_eq!(set(&mut state, opened, after), None);
    assert_eq!(state.sections()[1].numbers, PageNumbering::Continue);
}

/// `PROSE-189`: a part that draws the bands of the part before keeps its own,
/// which come back with the switch.
#[test]
fn the_bands_of_a_part_survive_the_switch() {
    let (mut state, opened) = document();
    state.handle_command(ProseCommand::SetHeaderEnabled {
        shown: BandState::On,
    });
    state.handle_command(ProseCommand::SetDifferentFirstPage {
        first_page: FirstPage::OwnBands,
    });
    let of_document = state.sections()[0].bands;
    for edit in [
        SectionEdit::Bands(SectionBands::Own),
        SectionEdit::Header(BandState::Off),
        SectionEdit::Footer(BandState::On),
        SectionEdit::FirstPage(FirstPage::OwnBands),
    ] {
        assert_eq!(set(&mut state, opened, edit), None);
    }
    let own = state.sections()[1].bands;
    assert!(own.footer_enabled.is_on() && !own.header_enabled.is_on());
    assert!(own.different_first_page.has_own());
    let before = SectionEdit::Bands(SectionBands::AsBefore);
    assert_eq!(set(&mut state, opened, before), None);
    let shown = state.sections()[1].bands;
    assert_eq!(shown.header, of_document.header);
    assert!(shown.header_enabled.is_on());
    assert!(!shown.different_first_page.has_own());
    let again = SectionEdit::Bands(SectionBands::Own);
    assert_eq!(set(&mut state, opened, again), None);
    assert_eq!(state.sections()[1].bands, own);
}

/// `PROSE-160`: a page with no room for text is refused. One a merge or a
/// peer left reads as the page of the part before.
#[test]
fn a_part_with_no_room_for_text_reads_the_page_before() {
    let (mut state, opened) = document();
    let stored = state.document().get_deep_value();
    for edit in [
        margin(PageMargin::Left, 185.0),
        margin(PageMargin::Left, -1.0),
        margin(PageMargin::Top, f32::NAN),
        SectionEdit::Page(PageEdit::Sheet {
            width: mm(30.0),
            height: mm(30.0),
        }),
        SectionEdit::Page(PageEdit::Sheet {
            width: mm(f32::INFINITY),
            height: mm(200.0),
        }),
    ] {
        assert_eq!(
            set(&mut state, opened, edit),
            Some(ProseRefusal::PageWithoutContent),
            "{edit:?}"
        );
    }
    assert_eq!(state.document().get_deep_value(), stored);
    assert_eq!(set(&mut state, opened, margin(PageMargin::Top, 35.0)), None);
    let tree = document::blocks(&state.doc);
    let attrs = document::attrs_read(&tree, &tree_id(opened)).expect("the settings");
    for sheet in ["", "x", "210", "0x10", "infx200", "20x20"] {
        attrs
            .insert(document::AttrKey::Sheet, sheet)
            .expect("a peer's sheet");
        state.doc.commit();
        let page = state.sections()[1].page;
        assert_eq!(page.width, mm(210.0), "{sheet}");
        // A sheet no text spells leaves the margin, a sheet too small does not.
        let top = if sheet == "20x20" { 20.0 } else { 35.0 };
        assert_eq!(page.margin_top, mm(top), "{sheet}");
    }
}

/// `PROSE-191`: the bands of a deleted break stay in the document, for an
/// undo to bring back. No count, search, check of the spelling or export
/// reads their text.
#[test]
fn the_bands_of_a_deleted_break_are_read_by_nothing() {
    use crate::message::{FindCommand, FindOptions};
    use ambre_bus::app::find::FindQuery;
    use ambre_bus::interop::{InteropAnswer, InteropRequest};
    let (mut state, opened) = document();
    state.handle_command(ProseCommand::SetDocumentLocale {
        locale: ambre_client_core::DocumentLocale::parse("en").expect("a tag"),
    });
    for edit in [
        SectionEdit::Bands(SectionBands::Own),
        SectionEdit::Header(BandState::On),
    ] {
        assert_eq!(set(&mut state, opened, edit), None);
    }
    // The first pass reads the whole document, and the next one what changed.
    state.layout_event();
    assert!(state.spell_pass().0.is_empty());
    let header = state.sections()[1].bands.header.block.expect("a header");
    state.handle_command(ProseCommand::InsertText {
        block_id: block_id(header),
        pos: Pos::<DocChar>::ZERO,
        text: "Confidentail".to_owned(),
    });
    state.handle_command(ProseCommand::DeleteBlock { block_id: opened });
    assert_eq!(state.sections().len(), 1);
    let kept = state.text_of(&block_id(header));
    assert_eq!(kept.as_deref(), Some("Confidentail"));

    state.handle_command(ProseCommand::CountWords);
    assert_eq!(state.word_count().words.get(), 0);
    let found = state.handle_command(ProseCommand::Find(FindCommand::FindStart {
        query: ambre_bus::app::find::FindText::new("Confidentail".to_owned())
            .map(|text| FindQuery::new(text, FindOptions::default())),
    }));
    assert!(found.display.iter().any(|event| matches!(
        event,
        ProseEvent::FindResults { matches, .. } if matches.is_empty()
    )));
    state.layout_event();
    let (jobs, _) = state.spell_pass();
    assert!(jobs.is_empty(), "no word leaves for the check");
    let done = state.handle_converted(ProseCommand::Interop(InteropRequest::Export(
        crate::message::ExportFormat::Markdown,
    )));
    let file = done.display.iter().find_map(|event| match event {
        ProseEvent::Interop(InteropAnswer::ExportReady { file, .. }) => {
            Some(String::from_utf8_lossy(file.data.as_bytes()).into_owned())
        }
        _ => None,
    });
    assert!(!file.expect("a file").contains("Confidentail"));

    state.handle_command(ProseCommand::Undo);
    assert_eq!(state.sections().len(), 2);
}
