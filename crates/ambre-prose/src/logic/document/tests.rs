use super::containers::{BODY_SEPARATOR, meta_read, root_map};
use super::keys::{DefaultsKey, LineHeightKey, PageKey};
use super::page::write_page_format;
use super::*;
use crate::message::{Align, BlockType, LineHeight, ParagraphStyle};
use ambre_core::crdt::CrdtName;
use ambre_core::{Mm, PrintLength, Pt};
use loro::{LoroDoc, TreeID};

/// A refused write names its cause by variant, and the refusal the
/// command answers with still reads the sentence the log reads.
#[test]
fn a_refused_write_reads_its_cause_sentence() {
    let error = WriteError::Refused(RefusalCause::NoWidthList);
    assert!(matches!(
        error,
        WriteError::Refused(RefusalCause::NoWidthList)
    ));
    assert_eq!(error.to_string(), "the table carries no width list");
    assert_eq!(
        crate::message::ProseRefusal::from(WriteError::Refused(RefusalCause::TreeRefusedRow)),
        crate::message::ProseRefusal::WriteFailed
    );
}

/// `PROSE-141`: a document that holds operations and no block tree reads
/// as a document of no block. The read leaves its frontiers and its
/// pending operations as they were, a write still in its transaction
/// included.
#[test]
fn a_read_of_a_document_with_no_tree_leaves_its_frontiers_and_its_pending_operations() {
    let doc = LoroDoc::new();
    root_map(&doc, Root::Annots)
        .insert("committed", 1)
        .expect("the map takes a value");
    doc.commit();
    let roots = crate::logic::Roots::watch(&doc);
    root_map(&doc, Root::Annots)
        .insert("pending", 2)
        .expect("the map takes a value");
    let frontiers = doc.state_frontiers();
    let pending = doc.get_pending_txn_len();
    assert!(pending > 0, "one write waits in the transaction");
    let _tree = blocks_read(&doc, &roots);
    let _bands = read_bands(&doc, &roots);
    assert_eq!(doc.state_frontiers(), frontiers);
    assert_eq!(doc.get_pending_txn_len(), pending);
}

#[test]
fn a_seeded_document_reads_back_the_a4_format_it_was_written_with() {
    let doc = LoroDoc::new();
    seed(&doc);
    let roots = crate::logic::Roots::watch(&doc);
    assert_eq!(read_page_format(&doc, &roots), PageFormat::default());
}

#[test]
fn a_document_with_no_page_register_reads_the_default_format() {
    let doc = LoroDoc::new();
    let roots = crate::logic::Roots::watch(&doc);
    assert_eq!(read_page_format(&doc, &roots), PageFormat::default());
}

#[test]
fn a_width_no_page_can_have_falls_back_for_that_key_alone() {
    let doc = LoroDoc::new();
    seed(&doc);
    let page = map_at(&meta(&doc), MetaKey::Page)
        .map(Fields::<PageKey>::new)
        .expect("seed writes the page register");
    page.insert(PageKey::WidthMm, 0.0)
        .expect("the register takes a double");
    page.insert(PageKey::MarginLeftMm, 5.0)
        .expect("the register takes a double");
    let roots = crate::logic::Roots::watch(&doc);
    let format = read_page_format(&doc, &roots);
    assert_eq!(format.width, PageFormat::default().width);
    assert_eq!(format.margin_left, PrintLength::<Mm>::new(5.0));
}

/// A default size a peer stored past the cap reads as the cap
/// (`CANVAS-088`).
#[test]
fn a_default_size_past_the_cap_reads_as_the_cap() {
    let doc = LoroDoc::new();
    seed(&doc);
    let defaults = map_at(&meta(&doc), MetaKey::Defaults)
        .map(Fields::<DefaultsKey>::new)
        .expect("seed writes the defaults register");
    defaults
        .insert(DefaultsKey::FontSizePt, 1.0e6)
        .expect("the register takes a double");
    let roots = crate::logic::Roots::watch(&doc);
    assert_eq!(
        read_defaults(&doc, &roots).font_size,
        crate::logic::document::mark::FONT_SIZE_MAX
    );
}

#[test]
fn a_body_key_re_reads_as_the_pair_it_joins() {
    let id = TreeID::new(0xDEAD_BEEF_0BAD_F00D, 42);
    let key = BodyKey::of(&id);
    assert_eq!(parse_body_key(key.as_str()), Some(id));
}

#[test]
fn neither_half_of_a_body_key_carries_the_separator() {
    let id = TreeID::new(u64::MAX, i32::MAX);
    let key = BodyKey::of(&id);
    assert_eq!(key.as_str().matches(BODY_SEPARATOR).count(), 1);
    assert_eq!(parse_body_key(key.as_str()), Some(id));
}

#[test]
fn a_name_that_is_not_a_body_key_reads_as_none() {
    assert_eq!(parse_body_key("blocks"), None);
    assert_eq!(parse_body_key("x:0@1"), None);
    assert_eq!(parse_body_key("t:not-an-id"), None);
}

#[test]
fn a_seeded_document_holds_one_root_paragraph() {
    let doc = LoroDoc::new();
    let root = seed(&doc).expect("the scaffolding is written");
    doc.commit();
    let tree = blocks(&doc);
    assert_eq!(roots(&tree), vec![root]);
    assert_eq!(block_type_of(&tree, &root), Some(BlockType::Paragraph));
}

#[test]
fn a_portrait_page_wider_than_it_is_tall_is_refused() {
    let doc = LoroDoc::new();
    assert!(seed(&doc).is_some());
    assert!(!write_page_format(
        &doc,
        Orientation::Portrait,
        PrintLength::<Mm>::new(297.0),
        PrintLength::<Mm>::new(210.0)
    ));
    assert!(write_page_format(
        &doc,
        Orientation::Landscape,
        PrintLength::<Mm>::new(297.0),
        PrintLength::<Mm>::new(210.0)
    ));
}

#[test]
fn an_unset_property_is_the_absence_of_its_key() {
    let doc = LoroDoc::new();
    let root = seed(&doc).expect("seeded");
    let tree = blocks(&doc);
    let node = node_of(&tree, &root).expect("a live block");
    assert_eq!(
        read_paragraph_style(&tree, &root),
        ParagraphStyle::default()
    );
    write_paragraph_style(
        &node,
        &ParagraphStyle {
            align: Some(Align::Center),
            ..ParagraphStyle::default()
        },
    )
    .expect("the write lands");
    assert_eq!(
        read_paragraph_style(&tree, &root).align,
        Some(Align::Center)
    );
    assert_eq!(read_paragraph_style(&tree, &root).indent_left, None);
    assert!(node.get(NodeKey::IndentLeft).is_none());
}

/// A stored length that is not a finite number reads as absent, so the
/// default style applies and the document opens.
#[test]
fn a_non_finite_stored_length_reads_as_absent() {
    let doc = LoroDoc::new();
    let root = seed(&doc).expect("seeded");
    let tree = blocks(&doc);
    let node = node_of(&tree, &root).expect("a live block");
    node.insert(NodeKey::IndentLeft, f64::NAN).expect("stored");
    node.insert(NodeKey::SpaceAfter, f64::INFINITY)
        .expect("stored");
    node.insert(NodeKey::SpaceBefore, f64::MAX).expect("stored");
    node.insert(NodeKey::IndentRight, 6.0).expect("stored");
    let style = read_paragraph_style(&tree, &root);
    assert_eq!(style.indent_left, None);
    assert_eq!(style.space_after, None);
    assert_eq!(style.space_before, None, "past the largest f32");
    assert_eq!(style.indent_right, Some(PrintLength::<Pt>::new(6.0)));
}

/// A write refuses a length that is not a finite number, and writes no
/// other key of the style.
#[test]
fn a_non_finite_length_is_refused_before_any_write() {
    let doc = LoroDoc::new();
    let root = seed(&doc).expect("seeded");
    let tree = blocks(&doc);
    let node = node_of(&tree, &root).expect("a live block");
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let refused = write_paragraph_style(
            &node,
            &ParagraphStyle {
                align: Some(Align::Center),
                space_before: Some(PrintLength::<Pt>::new(bad)),
                ..ParagraphStyle::default()
            },
        );
        assert!(
            matches!(
                refused,
                Err(WriteError::Refused(RefusalCause::NonFiniteLength))
            ),
            "{bad}"
        );
        assert!(node.get(NodeKey::Align).is_none());
        assert!(node.get(NodeKey::SpaceBefore).is_none());
        let refused = write_paragraph_style(
            &node,
            &ParagraphStyle {
                align: Some(Align::Center),
                line_height: Some(LineHeight::Exact(PrintLength::<Pt>::new(bad))),
                ..ParagraphStyle::default()
            },
        );
        assert!(
            matches!(
                refused,
                Err(WriteError::Refused(RefusalCause::NonFiniteLength))
            ),
            "line height {bad}"
        );
        assert!(node.get(NodeKey::Align).is_none());
        assert!(node.get(NodeKey::LineHeight).is_none());
    }
    // The author is told the input is refused, not that the engine failed.
    let refusal =
        crate::message::ProseRefusal::from(WriteError::Refused(RefusalCause::NonFiniteLength));
    assert_eq!(refusal, crate::message::ProseRefusal::NonFiniteLength);
    assert!(!refusal.to_string().contains("engine"), "{refusal}");
}

/// A stored line height that is not a finite number reads as no setting,
/// so the layout never receives one.
#[test]
fn a_non_finite_stored_line_height_reads_as_absent() {
    let doc = LoroDoc::new();
    let root = seed(&doc).expect("seeded");
    let tree = blocks(&doc);
    let node = node_of(&tree, &root).expect("a live block");
    for mode in [LineHeight::Exact, LineHeight::AtLeast] {
        write_paragraph_style(
            &node,
            &ParagraphStyle {
                line_height: Some(mode(PrintLength::<Pt>::new(12.0))),
                ..ParagraphStyle::default()
            },
        )
        .expect("the write lands");
        assert_eq!(
            read_paragraph_style(&tree, &root).line_height,
            Some(mode(PrintLength::<Pt>::new(12.0)))
        );
        let map = map_at(&node, NodeKey::LineHeight)
            .map(Fields::<LineHeightKey>::new)
            .expect("the register");
        for bad in [f64::NAN, f64::INFINITY, f64::MAX] {
            map.insert(LineHeightKey::Value, bad).expect("stored");
            assert_eq!(
                read_paragraph_style(&tree, &root).line_height,
                None,
                "{bad}"
            );
        }
    }
}

/// A stored column width that is not a finite number reads as absent, and
/// the column takes the default width.
#[test]
fn a_non_finite_stored_column_width_reads_as_the_default() {
    let doc = LoroDoc::new();
    let root = seed(&doc).expect("seeded");
    let tree = blocks(&doc);
    let node = node_of(&tree, &root).expect("a live block");
    let attrs = attrs_at(&node).expect("the attribute map");
    let widths = movable_list_at(&attrs, AttrKey::ColWidths).expect("the width list");
    for stored in [f64::NAN, f64::INFINITY, f64::MAX, 72.0] {
        widths.push(stored).expect("stored");
    }
    assert_eq!(
        col_widths(&tree, &root),
        [
            DEFAULT_COLUMN_WIDTH,
            DEFAULT_COLUMN_WIDTH,
            DEFAULT_COLUMN_WIDTH,
            PrintLength::<Pt>::new(72.0)
        ]
    );
}

#[test]
fn the_built_in_style_names_are_not_user_styles() {
    let style = |name: &str| crate::message::StyleId::new(name.to_owned());
    assert!(is_built_in_style(&style("quote")));
    assert!(is_built_in_style(&style("heading-6")));
    assert!(is_built_in_style(&style("list")));
    assert!(!is_built_in_style(&style("my-style")));
}

/// `write_page_format` used to mint a fresh page register, dropping the four
/// margins `seed` had written beside the three keys it writes.
#[test]
fn a_second_page_format_leaves_the_four_margins_in_place() {
    let doc = LoroDoc::new();
    seed(&doc).expect("the scaffolding is written");
    doc.commit();
    assert!(write_page_format(
        &doc,
        Orientation::Landscape,
        PrintLength::<Mm>::new(297.0),
        PrintLength::<Mm>::new(210.0)
    ));
    doc.commit();
    let page = map_at(&meta(&doc), MetaKey::Page)
        .map(Fields::<PageKey>::new)
        .expect("the page register");
    for key in [
        PageKey::MarginTopMm,
        PageKey::MarginBottomMm,
        PageKey::MarginLeftMm,
        PageKey::MarginRightMm,
    ] {
        assert!(page.contains(key), "{key:?} was dropped");
    }
    assert!(page.contains(PageKey::Orientation));
}

/// A tree ten thousand deep under the name `meta`, as a peer may write it.
fn deep_tree_named(doc: &LoroDoc, name: &str) {
    let tree = doc.get_tree(name);
    let mut parent = None;
    for _ in 0..10_000 {
        parent = tree.create(parent).ok();
    }
}

/// `PROSE-143`: a peer nested a tree ten thousand deep under the name `meta`. The read of
/// the `meta` register stays on a stack of 1 MiB. It takes the map root by its typed
/// identifier, and never builds the value of the tree.
#[test]
fn a_deep_tree_under_the_meta_name_reads_on_a_small_stack() {
    let locale = std::thread::Builder::new()
        .stack_size(1024 * 1024)
        .spawn(|| {
            let doc = LoroDoc::new();
            crate::logic::document::schema::stamp(&doc);
            let _ = meta(&doc).insert(MetaKey::Locale, "fr");
            deep_tree_named(&doc, Root::Meta.as_str());
            doc.commit();
            let roots = crate::logic::Roots::watch(&doc);
            meta_read(&doc, &roots)
                .and_then(|meta| meta.get(MetaKey::Locale))
                .and_then(|locale| locale.into_value().ok())
        })
        .expect("a thread")
        .join()
        .expect("no stack overflow");
    assert_eq!(locale, Some(loro::LoroValue::from("fr")));
}

/// `PROSE-160`, audit `W456`: a peer stores a page a little taller than its
/// margins. The content box would hold one line or none, so the read takes
/// the default page whole. A page whose box meets the floor reads as stored.
#[test]
fn a_page_whose_content_box_passes_under_the_floor_reads_the_default() {
    let doc = LoroDoc::new();
    seed(&doc);
    let page = map_at(&meta(&doc), MetaKey::Page)
        .map(Fields::<PageKey>::new)
        .expect("seed writes the page register");
    page.insert(PageKey::HeightMm, 41.0)
        .expect("the register takes a double");
    let roots = crate::logic::Roots::watch(&doc);
    assert_eq!(read_page_format(&doc, &roots), PageFormat::default());
    page.insert(PageKey::HeightMm, 50.0)
        .expect("the register takes a double");
    let format = read_page_format(&doc, &roots);
    assert_eq!(format.height, PrintLength::<Mm>::new(50.0));
    assert!(format.has_content_floor());
}
