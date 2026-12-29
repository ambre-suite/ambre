use super::*;
use crate::logic::gestures;

/// A page of `width` by `height`, margins of `margin`, in millimetres.
fn page(width: f32, height: f32, margin: f32) -> document::PageFormat {
    use ambre_core::{Mm, PrintLength};
    document::PageFormat {
        width: PrintLength::<Mm>::new(width),
        height: PrintLength::<Mm>::new(height),
        margin_top: PrintLength::<Mm>::new(margin),
        margin_bottom: PrintLength::<Mm>::new(margin),
        margin_left: PrintLength::<Mm>::new(margin),
        margin_right: PrintLength::<Mm>::new(margin),
    }
}

#[test]
fn a_page_write_sets_the_whole_format_and_one_undo_takes_it_back() {
    let mut state = ProseState::new().expect("a fresh document");
    let before = state.page_format();
    let wide = page(297.0, 210.0, 12.0);
    let out = state.handle_command(ProseCommand::SetPageFormat { format: wide });
    assert!(out.update.is_some(), "the write reaches the peers");
    assert_eq!(state.page_format(), wide);
    let Some(ProseEvent::LayoutShaped { layout }) = state.layout_event() else {
        panic!("the page is laid out again");
    };
    let laid = layout
        .get::<crate::logic::layout::run::ShapedLayout>()
        .expect("a shaped layout")
        .layout
        .first_part
        .sheet
        .format;
    assert_eq!(laid, wide, "the layout is measured on the new page");
    state.handle_command(ProseCommand::Undo);
    assert_eq!(state.page_format(), before);
}

#[test]
fn a_page_with_no_room_for_text_is_refused_and_writes_nothing() {
    let mut state = ProseState::new().expect("a fresh document");
    let before = state.page_format();
    for format in [
        page(210.0, 297.0, 105.0),
        // A box of 8 mm passes under the floor (`PROSE-160`).
        page(210.0, 297.0, 101.0),
        page(210.0, 297.0, -1.0),
        page(f32::NAN, 297.0, 10.0),
        page(0.0, 297.0, 0.0),
    ] {
        let out = state.handle_command(ProseCommand::SetPageFormat { format });
        assert!(out.update.is_none(), "{format:?} writes nothing");
        assert_eq!(state.page_format(), before);
    }
}
use crate::message::DocChar;
use crate::message::{BlockId, DateFieldFormat, Page, ProseCommand};
use ambre_core::index::{Len, Span};
use ambre_core::{Authored, Instant};
use ambre_core::{Doc, Px};

pub(crate) fn with_header() -> (ProseState, BlockId) {
    let mut state = ProseState::new().expect("a fresh document");
    state.handle_command(ProseCommand::SetHeaderEnabled {
        shown: crate::message::BandState::On,
    });
    let header = state.bands().header.expect("the header block");
    (state, header)
}

fn marks_of(state: &ProseState, id: &BlockId) -> Vec<(String, String)> {
    let text = document::get_block_text(state.document(), &crate::logic::outcome::tree_id(*id));
    let mut found = Vec::new();
    for span in text.to_delta() {
        if let loro::TextDelta::Insert {
            attributes: Some(attributes),
            ..
        } = span
        {
            for (key, value) in attributes {
                let value = match value {
                    loro::LoroValue::String(s) => s.to_string(),
                    other => format!("{other:?}"),
                };
                found.push((key.to_string(), value));
            }
        }
    }
    found
}

/// The text `block` shows on `page` of `count`.
fn drawn(state: &ProseState, block: &loro::TreeID, page: Pos<Page>, count: Len<Page>) -> String {
    let name = state.document_name.as_ref();
    let page = crate::logic::layout::pass::PageLayout::default().number_of(page);
    let on = document::band::BandPage { page, count, name };
    document::band::resolve(
        state.document(),
        state.roots(),
        &crate::logic::layout::ref_texts::RefTexts::default(),
        block,
        on,
    )
    .text
}

fn refusal(outcome: &ProseOutcome) -> Option<ProseRefusal> {
    outcome.display.iter().find_map(|e| match e {
        ProseEvent::Error(e) => Some(e.reason.clone()),
        _ => None,
    })
}

#[test]
fn a_band_is_an_ordinary_block_edited_by_the_text_commands() {
    let (mut state, header) = with_header();
    let outcome = state.handle_command(ProseCommand::InsertText {
        block_id: header,
        pos: Pos::<DocChar>::ZERO,
        text: "Report".to_owned(),
    });
    assert!(outcome.update.is_some());
    assert_eq!(state.text_of(&header).as_deref(), Some("Report"));
    state.handle_command(gestures::mark(
        header,
        Span::<DocChar>::from_usize_range(0..6),
        "b".into(),
        None,
    ));
    assert_eq!(marks_of(&state, &header).len(), 1);
}

#[test]
fn a_band_stays_out_of_the_body_flow() {
    let (state, header) = with_header();
    assert!(!state.root_blocks().contains(&header));
    assert_eq!(state.root_blocks().len(), 1);
}

#[test]
fn a_band_block_cannot_be_deleted_moved_or_split() {
    let (mut state, header) = with_header();
    let body = state.root_blocks()[0];
    for command in [
        ProseCommand::DeleteBlock { block_id: header },
        ProseCommand::MoveBlock {
            block_id: header,
            new_parent: None,
            after_id: Some(body),
        },
        ProseCommand::MoveBlock {
            block_id: body,
            new_parent: None,
            after_id: Some(header),
        },
        ProseCommand::SplitBlock {
            block_id: header,
            pos: Pos::<DocChar>::ZERO,
        },
    ] {
        let outcome = state.handle_command(command);
        assert_eq!(refusal(&outcome), Some(ProseRefusal::NestingRefused));
    }
}

#[test]
fn the_configuration_names_the_block_and_holds_no_text() {
    let (mut state, header) = with_header();
    state.handle_command(ProseCommand::InsertText {
        block_id: header,
        pos: Pos::<DocChar>::ZERO,
        text: "Secret title".to_owned(),
    });
    let meta = document::meta(state.document()).map().get_deep_value();
    let dump = format!("{meta:?}");
    assert!(dump.contains(&crate::logic::outcome::tree_id(header).to_string()));
    assert!(dump.contains("enabled") && dump.contains(document::BandKey::Block.as_str()));
    assert!(!dump.contains("Secret title"));
    let bands = document::read_bands(state.document(), state.roots());
    assert_eq!(bands.header.align, Align::Left);
}

#[test]
fn showing_one_side_changes_that_side_alone() {
    let mut state = ProseState::new().expect("a fresh document");
    state.handle_command(ProseCommand::SetFooterEnabled {
        shown: crate::message::BandState::On,
    });
    let before = state.bands();
    state.handle_command(ProseCommand::SetHeaderEnabled {
        shown: crate::message::BandState::On,
    });
    let after = state.bands();
    assert_eq!(after.header_shown, BandState::On);
    assert_eq!(after.footer_shown, before.footer_shown);
    state.handle_command(ProseCommand::SetHeaderEnabled {
        shown: crate::message::BandState::Off,
    });
    assert_eq!(state.bands().header_shown, BandState::Off);
    assert_eq!(state.bands().footer_shown, BandState::On);
}

#[test]
fn hiding_a_side_keeps_its_text_for_when_it_returns() {
    let (mut state, header) = with_header();
    state.handle_command(ProseCommand::InsertText {
        block_id: header,
        pos: Pos::<DocChar>::ZERO,
        text: "Kept".to_owned(),
    });
    state.handle_command(ProseCommand::SetHeaderEnabled {
        shown: crate::message::BandState::Off,
    });
    assert_eq!(state.text_of(&header).as_deref(), Some("Kept"));
    state.handle_command(ProseCommand::SetHeaderEnabled {
        shown: crate::message::BandState::On,
    });
    assert_eq!(state.bands().header, Some(header));
    assert_eq!(state.text_of(&header).as_deref(), Some("Kept"));
}

#[test]
fn one_setting_governs_both_first_page_bands_and_touches_nothing_else() {
    let (mut state, _) = with_header();
    state.handle_command(ProseCommand::SetFooterEnabled {
        shown: crate::message::BandState::On,
    });
    let first = state.bands().header_first.expect("minted with the side");
    state.handle_command(ProseCommand::InsertText {
        block_id: first,
        pos: Pos::<DocChar>::ZERO,
        text: "Cover".to_owned(),
    });
    let before = state.bands();
    state.handle_command(ProseCommand::SetDifferentFirstPage {
        first_page: crate::message::FirstPage::OwnBands,
    });
    let on = state.bands();
    assert_eq!(on.first_page, FirstPage::OwnBands);
    assert_eq!(
        (on.header, on.footer, on.header_first, on.footer_first),
        (
            before.header,
            before.footer,
            before.header_first,
            before.footer_first
        )
    );
    assert_eq!(
        (on.header_shown, on.footer_shown),
        (before.header_shown, before.footer_shown)
    );
    state.handle_command(ProseCommand::SetDifferentFirstPage {
        first_page: crate::message::FirstPage::SameAsRest,
    });
    assert_eq!(state.text_of(&first).as_deref(), Some("Cover"));
    let meta = document::meta(state.document());
    // A key of `meta` looked for in a band register, so the raw map.
    let per_side = document::map_read(&meta, document::MetaKey::Header).is_some_and(|map| {
        map.get(document::MetaKey::DifferentFirstPage.as_str())
            .is_some()
    });
    assert!(!per_side, "the setting is the document's, not a side's");
}

#[test]
fn a_field_lands_in_the_target_block_as_one_marked_character() {
    let (mut state, header) = with_header();
    state.handle_command(ProseCommand::InsertText {
        block_id: header,
        pos: Pos::<DocChar>::ZERO,
        text: "Page ".to_owned(),
    });
    state.handle_command(ProseCommand::SetDifferentFirstPage {
        first_page: crate::message::FirstPage::OwnBands,
    });
    let before = state.bands();
    state.handle_command(ProseCommand::InsertHeaderField {
        part: None,
        field: HeaderField::PageNumber,
        target: HfTarget::Regular,
        pos: Pos::<DocChar>::new(5),
    });
    assert_eq!(state.text_of(&header), Some(format!("Page {FIELD_CHAR}")));
    assert_eq!(
        marks_of(&state, &header),
        vec![("f:pn".to_owned(), String::new())]
    );
    let first = state.bands().header_first.expect("the first-page header");
    assert_eq!(state.text_of(&first).as_deref(), Some(""));
    assert_eq!(state.bands(), before);
}

#[test]
fn a_position_past_the_end_is_clamped_to_it() {
    let (mut state, header) = with_header();
    state.handle_command(ProseCommand::InsertText {
        block_id: header,
        pos: Pos::<DocChar>::ZERO,
        text: "ab".to_owned(),
    });
    state.handle_command(ProseCommand::InsertHeaderField {
        part: None,
        field: HeaderField::Title,
        target: HfTarget::Regular,
        pos: Pos::<DocChar>::new(99),
    });
    assert_eq!(state.text_of(&header), Some(format!("ab{FIELD_CHAR}")));
}

#[test]
fn a_field_in_the_first_page_block_is_refused_while_the_setting_is_off() {
    let (mut state, _) = with_header();
    let before = state.document().oplog_vv();
    let outcome = state.handle_command(ProseCommand::InsertFooterField {
        part: None,
        field: HeaderField::PageCount,
        target: HfTarget::FirstPage,
        pos: Pos::<DocChar>::ZERO,
    });
    assert_eq!(refusal(&outcome), Some(ProseRefusal::FirstPageBandOff));
    assert!(outcome.update.is_none());
    assert_eq!(state.document().oplog_vv(), before);
}

#[test]
fn the_date_field_stores_a_format_and_no_date() {
    let (mut state, header) = with_header();
    state.handle_command(ProseCommand::StampModified {
        now: Instant::<Authored>::new(1_700_000_000_000),
    });
    state.handle_command(ProseCommand::InsertHeaderField {
        part: None,
        field: HeaderField::Date(DateFieldFormat::Long),
        target: HfTarget::Regular,
        pos: Pos::<DocChar>::ZERO,
    });
    assert_eq!(
        marks_of(&state, &header),
        vec![("f:dt".to_owned(), "long".to_owned())]
    );
    assert_eq!(state.text_of(&header), Some(FIELD_CHAR.to_string()));
}

#[test]
fn typing_beside_a_field_never_extends_it_and_a_deletion_takes_it_whole() {
    let (mut state, header) = with_header();
    state.handle_command(ProseCommand::InsertHeaderField {
        part: None,
        field: HeaderField::PageNumber,
        target: HfTarget::Regular,
        pos: Pos::<DocChar>::ZERO,
    });
    for pos in [Pos::<DocChar>::new(1), Pos::<DocChar>::ZERO] {
        state.handle_command(ProseCommand::InsertText {
            block_id: header,
            pos,
            text: "x".to_owned(),
        });
    }
    let marked: Vec<_> = marks_of(&state, &header);
    assert_eq!(marked.len(), 1, "the mark covers the field alone");
    state.handle_command(ProseCommand::DeleteText {
        block_id: header,
        range: Span::<DocChar>::from_usize_range(1..2),
    });
    assert_eq!(state.text_of(&header).as_deref(), Some("xx"));
    assert!(marks_of(&state, &header).is_empty());
}

#[test]
fn an_alignment_lands_on_the_band_named_and_on_no_other() {
    let (mut state, header) = with_header();
    state.handle_command(ProseCommand::SetFooterEnabled {
        shown: crate::message::BandState::On,
    });
    state.handle_command(ProseCommand::InsertText {
        block_id: header,
        pos: Pos::<DocChar>::ZERO,
        text: "Left".to_owned(),
    });
    let style = state.paragraph_style_of(&header);
    state.handle_command(ProseCommand::SetBandAlign {
        block_id: header,
        align: Align::Right,
    });
    let bands = document::read_bands(state.document(), state.roots());
    assert_eq!(bands.header.align, Align::Right);
    assert_eq!(bands.footer.align, Align::Left);
    assert_eq!(bands.header_first.align, Align::Left);
    assert_eq!(state.text_of(&header).as_deref(), Some("Left"));
    assert_eq!(state.paragraph_style_of(&header), style);
    let justified = state.handle_command(ProseCommand::SetBandAlign {
        block_id: header,
        align: Align::Justify,
    });
    assert_eq!(refusal(&justified), Some(ProseRefusal::BandJustified));
}

#[test]
fn a_stamp_dates_this_peers_writes_and_never_undoes() {
    let (mut state, header) = with_header();
    state.handle_command(ProseCommand::InsertText {
        block_id: header,
        pos: Pos::<DocChar>::ZERO,
        text: "a".to_owned(),
    });
    let stamped = state.handle_command(ProseCommand::StampModified {
        now: Instant::<Authored>::new(42),
    });
    assert!(stamped.update.is_some());
    assert_eq!(
        document::read_updated_at(state.document(), state.roots()),
        Some(Instant::<Authored>::new(42))
    );
    let again = state.handle_command(ProseCommand::StampModified {
        now: Instant::<Authored>::new(43),
    });
    assert!(again.update.is_none(), "nothing was written since");
    state.handle_command(ProseCommand::Undo);
    assert_eq!(state.text_of(&header).as_deref(), Some(""));
    assert_eq!(
        document::read_updated_at(state.document(), state.roots()),
        Some(Instant::<Authored>::new(42))
    );
}

/// Two peers, each holding the other's opening state.
fn two_peers() -> (ProseState, ProseState) {
    let mut alice = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("alice");
    let bob = ProseState::with_peer(ambre_core::PeerId::new(2)).expect("bob");
    let snapshot = alice.export_snapshot();
    let mut bob = bob;
    bob.import_snapshot(&snapshot)
        .expect("bob opens alice's document");
    let _ = alice.handle_command(ProseCommand::Sync {
        seen: ambre_core::Seq::new(1),
    });
    (alice, bob)
}

fn send(from: &ProseOutcome, to: &mut ProseState) {
    if let Some(delta) = &from.update {
        to.apply_remote(delta);
    }
}

#[test]
fn two_peers_typing_in_one_band_converge_as_a_paragraph_would() {
    let (mut alice, mut bob) = two_peers();
    let shown = alice.handle_command(ProseCommand::SetHeaderEnabled {
        shown: crate::message::BandState::On,
    });
    send(&shown, &mut bob);
    let header = alice.bands().header.expect("the header");
    assert_eq!(bob.bands().header, Some(header));
    let a = alice.handle_command(ProseCommand::InsertText {
        block_id: header,
        pos: Pos::<DocChar>::ZERO,
        text: "Alice ".to_owned(),
    });
    let b = bob.handle_command(ProseCommand::InsertText {
        block_id: header,
        pos: Pos::<DocChar>::ZERO,
        text: "Bob ".to_owned(),
    });
    send(&a, &mut bob);
    send(&b, &mut alice);
    let text = alice.text_of(&header);
    assert_eq!(text, bob.text_of(&header));
    let text = text.unwrap_or_default();
    assert!(text.contains("Alice ") && text.contains("Bob "));
}

#[test]
fn two_readers_resolve_one_date_from_the_stamp_and_never_their_clock() {
    let (mut alice, mut bob) = two_peers();
    let shown = alice.handle_command(ProseCommand::SetHeaderEnabled {
        shown: crate::message::BandState::On,
    });
    send(&shown, &mut bob);
    let field = alice.handle_command(ProseCommand::InsertHeaderField {
        part: None,
        field: HeaderField::Date(DateFieldFormat::Iso),
        target: HfTarget::Regular,
        pos: Pos::<DocChar>::ZERO,
    });
    send(&field, &mut bob);
    let stamp = alice.handle_command(ProseCommand::StampModified {
        now: Instant::<Authored>::new(1_772_712_000_000),
    });
    send(&stamp, &mut bob);
    let header = crate::logic::outcome::tree_id(alice.bands().header.expect("the header"));
    let seen_by_alice = drawn(&alice, &header, Pos::<Page>::ZERO, Len::<Page>::ONE);
    let seen_by_bob = drawn(&bob, &header, Pos::<Page>::ZERO, Len::<Page>::ONE);
    assert_eq!(seen_by_alice, "2026-03-05");
    assert_eq!(seen_by_bob, seen_by_alice);
}

#[test]
fn the_date_is_drawn_in_the_document_language() {
    let (mut state, header) = with_header();
    state.handle_command(ProseCommand::InsertHeaderField {
        part: None,
        field: HeaderField::Date(DateFieldFormat::Long),
        target: HfTarget::Regular,
        pos: Pos::<DocChar>::ZERO,
    });
    state.handle_command(ProseCommand::StampModified {
        now: Instant::<Authored>::new(1_772_712_000_000),
    });
    let header = crate::logic::outcome::tree_id(header);
    // A new document carries no language, so the date takes the neutral
    // form rather than a fixed language (`LOCALE-013`).
    let seeded = drawn(&state, &header, Pos::<Page>::ZERO, Len::<Page>::ONE);
    assert_eq!(seeded, "2026-03-05");
    let _ = document::meta(state.document()).insert(document::MetaKey::Locale, "en");
    let english = drawn(&state, &header, Pos::<Page>::ZERO, Len::<Page>::ONE);
    assert_eq!(english, "March 5, 2026");
    let _ = document::meta(state.document()).insert(document::MetaKey::Locale, "fr");
    let french = drawn(&state, &header, Pos::<Page>::ZERO, Len::<Page>::ONE);
    assert_eq!(french, "5 mars 2026");
    // A peer's malformed tag is no language, not French nor English.
    let _ = document::meta(state.document()).insert(document::MetaKey::Locale, "fr_FR");
    let unnamed = drawn(&state, &header, Pos::<Page>::ZERO, Len::<Page>::ONE);
    assert_eq!(unnamed, "2026-03-05");
}

/// `LOCALE-008`, `LOCALE-009`: a set redraws the date in the new
/// language, and the field keeps the format it stores.
#[test]
fn a_set_locale_redraws_the_date_and_moves_no_block() {
    let (mut state, header) = with_header();
    state.handle_command(ProseCommand::InsertHeaderField {
        part: None,
        field: HeaderField::Date(DateFieldFormat::Long),
        target: HfTarget::Regular,
        pos: Pos::<DocChar>::ZERO,
    });
    state.handle_command(ProseCommand::StampModified {
        now: Instant::<Authored>::new(1_772_712_000_000),
    });
    let header = crate::logic::outcome::tree_id(header);
    let before = crate::logic::document::read_bands(state.document(), state.roots());
    let out = state.handle_command(ProseCommand::SetDocumentLocale {
        locale: ambre_client_core::DocumentLocale::parse("fr").unwrap(),
    });
    assert!(out.update.is_some(), "a set is one delta");
    assert!(
        out.display
            .iter()
            .any(|e| matches!(e, ProseEvent::BandsUpdated { .. })),
        "the bands redraw"
    );
    let drawn = drawn(&state, &header, Pos::<Page>::ZERO, Len::<Page>::ONE);
    assert_eq!(drawn, "5 mars 2026");
    assert_eq!(
        crate::logic::document::read_bands(state.document(), state.roots()),
        before
    );
    let again = state.handle_command(ProseCommand::SetDocumentLocale {
        locale: ambre_client_core::DocumentLocale::parse("fr").unwrap(),
    });
    assert!(again.update.is_none(), "the same locale writes nothing");
}

#[test]
fn a_field_is_resolved_from_the_page_it_is_drawn_on() {
    let (mut state, header) = with_header();
    state.handle_command(ProseCommand::InsertText {
        block_id: header,
        pos: Pos::<DocChar>::ZERO,
        text: "Page  of ".to_owned(),
    });
    for (pos, field) in [
        (Pos::<DocChar>::new(9), HeaderField::PageCount),
        (Pos::<DocChar>::new(5), HeaderField::PageNumber),
    ] {
        state.handle_command(ProseCommand::InsertHeaderField {
            part: None,
            field,
            target: HfTarget::Regular,
            pos,
        });
    }
    let header = crate::logic::outcome::tree_id(header);
    let drawn: Vec<String> = (0..3)
        .map(|page| {
            let count = Len::<Page>::new(3);
            drawn(&state, &header, Pos::<Page>::new(page), count)
        })
        .collect();
    assert_eq!(drawn, vec!["Page 1 of 3", "Page 2 of 3", "Page 3 of 3"]);
}

#[test]
fn the_first_page_draws_its_own_bands_only_while_the_setting_is_on() {
    let (mut state, _) = with_header();
    state.handle_command(ProseCommand::SetFooterEnabled {
        shown: crate::message::BandState::On,
    });
    let set = state.bands();
    let block = |band: Option<document::Band>| band.and_then(|b| b.block).map(block_id);
    let off = state.paginate(&[]).clone();
    for page in (0..2).map(Pos::<Page>::new) {
        let (header, footer) = off.bands_on_page(page);
        assert_eq!((block(header), block(footer)), (set.header, set.footer));
    }
    state.handle_command(ProseCommand::SetDifferentFirstPage {
        first_page: crate::message::FirstPage::OwnBands,
    });
    let on = state.paginate(&[]).clone();
    let (header, footer) = on.bands_on_page(Pos::<Page>::new(0));
    assert_eq!(
        (block(header), block(footer)),
        (set.header_first, set.footer_first)
    );
    let (header, footer) = on.bands_on_page(Pos::<Page>::new(1));
    assert_eq!((block(header), block(footer)), (set.header, set.footer));
}

#[test]
fn an_alignment_applies_on_every_page_its_band_is_drawn_on() {
    let (mut state, header) = with_header();
    state.handle_command(ProseCommand::SetBandAlign {
        block_id: header,
        align: Align::Center,
    });
    let layout = state.paginate(&[]).clone();
    for page in (0..3).map(Pos::<Page>::new) {
        let (drawn, _) = layout.bands_on_page(page);
        assert_eq!(drawn.map(|band| band.align), Some(Align::Center));
    }
}

#[test]
fn a_shown_band_is_measured_before_the_body_is_placed() {
    let mut state = ProseState::new().expect("a fresh document");
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let bare = state.paginate(&[]).clone();
    assert_eq!(bare.first_part.header_height, Px::<Doc>::new(0.0));
    state.handle_command(ProseCommand::SetHeaderEnabled {
        shown: crate::message::BandState::On,
    });
    let header = state.bands().header.expect("the header");
    state.handle_command(ProseCommand::InsertText {
        block_id: header,
        pos: Pos::<DocChar>::ZERO,
        text: "A header".to_owned(),
    });
    let banded = state.paginate(&[]).clone();
    assert!(banded.first_part.header_height > Px::<Doc>::new(0.0));
    assert!(banded.first_part.body_height() < bare.first_part.body_height());
}

#[test]
fn a_band_taller_than_a_quarter_of_the_page_is_clipped_to_it() {
    let (mut state, header) = with_header();
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    state.handle_command(ProseCommand::InsertText {
        block_id: header,
        pos: Pos::<DocChar>::ZERO,
        text: "a very long header line ".repeat(400),
    });
    let layout = state.paginate(&[]).clone();
    let cap = layout.first_part.sheet.content_height * crate::logic::layout::geometry::BAND_SHARE;
    assert!((layout.first_part.header_height - cap).abs() < Px::<Doc>::new(0.01));
    assert!(layout.first_part.body_height() >= layout.first_part.sheet.content_height * 0.5);
    assert_eq!(layout.page_count, Len::<crate::message::Page>::new(1));
}

/// `PROSE-FEAT-498`, `PROSE-FEAT-496`: the page number lands at the end of
/// the footer, which shows. It centres an empty footer, and leaves one that
/// holds text as its author aligned it. One undo takes it back.
#[test]
fn a_page_number_lands_at_the_end_of_a_footer_that_shows() {
    let mut state = ProseState::new().expect("a fresh document");
    let number = ProseCommand::InsertPageNumber {
        part: None,
        target: HfTarget::Regular,
    };
    state.handle_command(number.clone());
    let bands = document::read_bands(state.document(), state.roots());
    let footer = state.bands().footer.expect("a footer");
    assert!(bands.footer_enabled.is_on() && !bands.header_enabled.is_on());
    assert_eq!(bands.footer.align, Align::Center);
    let carrier = document::CARRIER;
    assert_eq!(state.text_of(&footer), Some(carrier.to_string()));
    state.handle_command(ProseCommand::Undo);
    let bands = document::read_bands(state.document(), state.roots());
    assert!(!bands.footer_enabled.is_on());

    let mut written = ProseState::new().expect("a fresh document");
    written.handle_command(ProseCommand::SetFooterEnabled {
        shown: crate::message::BandState::On,
    });
    let footer = written.bands().footer.expect("a footer");
    written.handle_command(ProseCommand::InsertText {
        block_id: footer,
        pos: Pos::<DocChar>::ZERO,
        text: "Page ".to_owned(),
    });
    written.handle_command(number);
    let bands = document::read_bands(written.document(), written.roots());
    assert_eq!(bands.footer.align, Align::Left);
    assert_eq!(written.text_of(&footer), Some(format!("Page {carrier}")));
}

/// `PROSE-FEAT-495`: a second write of one day stamps nothing, and the first
/// write of the next day stamps again.
#[test]
fn a_day_is_stamped_once() {
    const DAY: u64 = 86_400_000;
    let (mut state, header) = with_header();
    let mut stamps = |now: u64| {
        state.handle_command(ProseCommand::InsertText {
            block_id: header,
            pos: Pos::<DocChar>::ZERO,
            text: "a".to_owned(),
        });
        let now = Instant::<Authored>::new(now);
        let stamped = state.handle_command(ProseCommand::StampModified { now });
        stamped.update.is_some()
    };
    assert_eq!(
        [42, 43, DAY - 1, DAY].map(&mut stamps),
        [true, false, false, true]
    );
}

/// `PROSE-UI-686`: a band shows the words of a reference, as it shows the
/// value of a field.
#[test]
fn a_band_shows_the_words_of_a_reference() {
    let (mut state, header) = with_header();
    let body = state.root_blocks()[0];
    for (block, text) in [(body, "Results"), (header, "On ")] {
        state.handle_command(ProseCommand::InsertText {
            block_id: block,
            pos: Pos::<DocChar>::ZERO,
            text: text.to_owned(),
        });
    }
    state.handle_command(ProseCommand::InsertCrossRef {
        block_id: header,
        pos: Pos::<DocChar>::new(3),
        target: crate::message::CrossRefTarget::Block(body),
        kind: crate::message::CrossRefKind::Words,
    });
    let header = crate::logic::outcome::tree_id(header);
    let one = Len::<Page>::ONE;
    assert_eq!(drawn(&state, &header, Pos::<Page>::ZERO, one), "On Results");
}
