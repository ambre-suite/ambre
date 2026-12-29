use super::*;
use crate::logic::document::DocDefaults;
use crate::logic::document::mark::{self, MarkRoot};
use crate::logic::document::style::{BlockContext, resolve};
use crate::message::{Align, BlockType, HeadingLevel};
use ambre_core::{PrintLength, Pt};

fn id(name: &str) -> StyleId {
    StyleId::new(name.to_owned())
}

fn marks(pairs: &[(&str, &str)]) -> StyleMarks {
    pairs
        .iter()
        .map(|(key, value)| (MarkKey::from(*key), Opaque::new((*value).to_owned())))
        .collect()
}

fn sized(points: &str) -> NamedStyle {
    NamedStyle {
        marks: marks(&[("fs", points)]),
        ..NamedStyle::default()
    }
}

fn body() -> BlockContext {
    BlockContext {
        block_type: BlockType::Paragraph,
        heading_level: None,
    }
}

fn size_of(inline: &StyleMarks, paragraph: Option<&StyleId>, sheet: &StyleSheet) -> f32 {
    resolve(
        &styled_marks(inline, paragraph, sheet),
        body(),
        &DocDefaults::default(),
    )
    .font_size
    .points()
}

/// `PROSE-FEAT-020`: a named paragraph style wins over the block type, and
/// loses to the inline mark.
#[test]
fn a_named_paragraph_style_sits_between_the_inline_mark_and_the_block_type() {
    let sheet = StyleSheet::of([(id("big"), sized("20"))]);
    let own = DocDefaults::default().font_size.points();
    assert!((size_of(&StyleMarks::new(), None, &sheet) - own).abs() < f32::EPSILON);
    assert!((size_of(&StyleMarks::new(), Some(&id("big")), &sheet) - 20.0).abs() < f32::EPSILON);
    assert!(
        (size_of(&marks(&[("fs", "12")]), Some(&id("big")), &sheet) - 12.0).abs() < f32::EPSILON
    );
    let heading = BlockContext {
        block_type: BlockType::Heading,
        heading_level: HeadingLevel::new(1),
    };
    let titled = resolve(
        &styled_marks(&StyleMarks::new(), Some(&id("big")), &sheet),
        heading,
        &DocDefaults::default(),
    );
    assert!((titled.font_size.points() - 20.0).abs() < f32::EPSILON);
}

/// `PROSE-FEAT-362`: a character style sits between the inline mark and the
/// paragraph style.
#[test]
fn a_character_style_sits_between_the_inline_mark_and_the_paragraph_style() {
    let character = NamedStyle {
        kind: StyleKind::Character,
        ..sized("14")
    };
    let sheet = StyleSheet::of([(id("big"), sized("20")), (id("note"), character)]);
    let under = marks(&[("cs", "note")]);
    assert!((size_of(&under, Some(&id("big")), &sheet) - 14.0).abs() < f32::EPSILON);
    let over = marks(&[("cs", "note"), ("fs", "9")]);
    assert!((size_of(&over, Some(&id("big")), &sheet) - 9.0).abs() < f32::EPSILON);
}

/// `PROSE-FEAT-365`: the walk up the parents stops at a style it met already,
/// and at the bound, so a chain a peer made endless resolves.
#[test]
fn the_walk_up_the_parents_stops_at_a_cycle_and_at_the_bound() {
    let child = |parent: &str| NamedStyle {
        based_on: Some(id(parent)),
        ..NamedStyle::default()
    };
    let cycle = StyleSheet::of([(id("a"), child("b")), (id("b"), child("a"))]);
    assert_eq!(cycle.chain(&id("a")).len(), 2);
    let deep =
        StyleSheet::of((0..40).map(|n| (id(&format!("s{n}")), child(&format!("s{}", n + 1)))));
    assert_eq!(deep.chain(&id("s0")).len(), MAX_STYLE_DEPTH);
}

/// `PROSE-FEAT-365`: each field comes from the nearest style of the chain
/// that sets it.
#[test]
fn a_field_comes_from_the_nearest_style_that_sets_it() {
    let parent = NamedStyle {
        paragraph: ParagraphStyle {
            align: Some(Align::Center),
            space_after: Some(PrintLength::<Pt>::new(6.0)),
            ..ParagraphStyle::default()
        },
        marks: marks(&[("b", ""), ("fs", "20")]),
        ..NamedStyle::default()
    };
    let child = NamedStyle {
        based_on: Some(id("parent")),
        paragraph: ParagraphStyle {
            align: Some(Align::Right),
            ..ParagraphStyle::default()
        },
        marks: marks(&[("fs", "16")]),
        ..NamedStyle::default()
    };
    let sheet = StyleSheet::of([(id("parent"), parent), (id("child"), child)]);
    let paragraph = sheet.paragraph_of(&id("child"));
    assert_eq!(paragraph.align, Some(Align::Right));
    assert_eq!(paragraph.space_after, Some(PrintLength::<Pt>::new(6.0)));
    let resolved = sheet.marks_of(&id("child"));
    assert_eq!(resolved.get("fs").map(Opaque::as_str), Some("16"));
    assert!(resolved.contains_key("b"));
}

/// `PROSE-FEAT-366`: a block whose style the store does not hold resolves as
/// its block type.
#[test]
fn a_style_the_store_does_not_hold_resolves_as_the_block_type() {
    let sheet = StyleSheet::of([(id("big"), sized("20"))]);
    assert!(sheet.chain(&id("gone")).is_empty());
    assert_eq!(sheet.paragraph_of(&id("gone")), ParagraphStyle::default());
    let own = DocDefaults::default().font_size.points();
    assert!((size_of(&StyleMarks::new(), Some(&id("gone")), &sheet) - own).abs() < f32::EPSILON);
}

/// `PROSE-FEAT-361`: a style that names a built-in takes its
/// place, the built-in name is never stored, and a stored one reads absent.
#[test]
fn a_style_takes_the_place_of_the_built_in_it_names() {
    let title = NamedStyle {
        overrides: Some(BuiltInStyle::Heading(HeadingLevel::H1)),
        ..sized("30")
    };
    let doc = LoroDoc::new();
    write_named_style(&doc, &id("Title1"), &title).expect("a style of its own");
    assert!(matches!(
        write_named_style(&doc, &id("heading-1"), &title),
        Err(WriteError::Refused(RefusalCause::BuiltInStyleName))
    ));
    super::super::containers::root_map(&doc, Root::Styles)
        .insert("body", 1)
        .expect("a stray key");
    doc.commit();
    let sheet = read_sheet(&doc, &crate::logic::Roots::watch(&doc));
    assert!(sheet.get(&id("body")).is_none());
    let chain = sheet.chain(&id("heading-1"));
    assert_eq!(chain.len(), 1);
    assert_eq!(
        sheet
            .marks_of(&id("heading-1"))
            .get("fs")
            .map(Opaque::as_str),
        Some("30")
    );
    assert_eq!(
        read_sheet(&doc, &crate::logic::Roots::watch(&doc)).get(&id("Title1")),
        Some(&title)
    );
}

/// `PROSE-FEAT-360`: two peers that set two fields of one style keep both.
#[test]
fn two_peers_setting_two_fields_of_one_style_keep_both() {
    let (alice, bob) = (LoroDoc::new(), LoroDoc::new());
    alice.set_peer_id(1).expect("a peer id");
    bob.set_peer_id(2).expect("a peer id");
    let centred = NamedStyle {
        paragraph: ParagraphStyle {
            align: Some(Align::Center),
            ..ParagraphStyle::default()
        },
        marks: marks(&[("b", "")]),
        ..NamedStyle::default()
    };
    let spaced = NamedStyle {
        paragraph: ParagraphStyle {
            space_before: Some(PrintLength::<Pt>::new(12.0)),
            ..ParagraphStyle::default()
        },
        marks: marks(&[("i", "")]),
        ..NamedStyle::default()
    };
    write_named_style(&alice, &id("quote2"), &centred).expect("alice writes");
    write_named_style(&bob, &id("quote2"), &spaced).expect("bob writes");
    alice.commit();
    bob.commit();
    let from_bob = bob
        .export(loro::ExportMode::all_updates())
        .expect("bob exports");
    let from_alice = alice
        .export(loro::ExportMode::all_updates())
        .expect("alice exports");
    alice.import(&from_bob).expect("alice imports");
    bob.import(&from_alice).expect("bob imports");
    for doc in [&alice, &bob] {
        let sheet = read_sheet(doc, &crate::logic::Roots::watch(doc));
        let style = sheet.get(&id("quote2")).expect("one entry");
        assert_eq!(style.paragraph.align, Some(Align::Center));
        assert_eq!(
            style.paragraph.space_before,
            Some(PrintLength::<Pt>::new(12.0))
        );
        assert!(style.marks.contains_key("b") && style.marks.contains_key("i"));
    }
}

/// `PROSE-FEAT-363`, `PROSE-FEAT-364`: a character holds one character style,
/// and typing at the edge of one continues it.
#[test]
fn a_character_holds_one_character_style_and_typing_at_its_edge_continues_it() {
    assert_eq!(
        mark::expand_type_for(&MarkRoot::CharStyle.key()),
        loro::ExpandType::After
    );
    let doc = LoroDoc::new();
    mark::configure(&doc);
    let text = doc.get_text("t:probe");
    text.insert(0, "abc").expect("text");
    text.mark(0..3, "cs", "first").expect("a style");
    text.mark(1..2, "cs", "second").expect("another");
    text.insert(3, "d").expect("typing at the edge");
    let styles: Vec<Option<String>> = text
        .to_delta()
        .into_iter()
        .filter_map(|delta| match delta {
            loro::TextDelta::Insert { insert, attributes } => Some((insert, attributes)),
            _ => None,
        })
        .flat_map(|(insert, attributes)| {
            let style = attributes
                .and_then(|marks| marks.get("cs").cloned())
                .and_then(|value| match value {
                    LoroValue::String(s) => Some(s.to_string()),
                    _ => None,
                });
            insert
                .chars()
                .map(move |_| style.clone())
                .collect::<Vec<_>>()
        })
        .collect();
    let named = |s: &str| Some(s.to_owned());
    assert_eq!(
        styles,
        [
            named("first"),
            named("second"),
            named("first"),
            named("first")
        ]
    );
}

/// `PROSE-162`: a sheet reads the first [`MAX_STYLES`] ids alone, and a style
/// keeps only the formatting keys whose value its grammar accepts within
/// [`MAX_STYLE_MARK_BYTES`]. What a peer writes past either reads as absent.
#[test]
fn a_sheet_reads_a_bounded_set_of_styles_and_marks() {
    let doc = LoroDoc::new();
    for n in 0..MAX_STYLES + 5 {
        write_named_style(&doc, &id(&format!("s{n:05}")), &NamedStyle::default())
            .expect("a style is written");
    }
    let long_family = "f".repeat(MAX_STYLE_MARK_BYTES.to_usize() + 1);
    let loaded = NamedStyle {
        marks: marks(&[
            ("b", ""),
            ("zz", "x"),
            ("cm", "x"),
            ("fg", "nope"),
            ("ff", &long_family),
        ]),
        ..NamedStyle::default()
    };
    write_named_style(&doc, &id("a-loaded"), &loaded).expect("the loaded style is written");
    doc.commit();
    let sheet = read_sheet(&doc, &crate::logic::Roots::watch(&doc));
    assert_eq!(sheet.iter().count(), MAX_STYLES);
    assert!(sheet.get(&id("s00000")).is_some(), "the first ids are read");
    assert!(sheet.get(&id(&format!("s{:05}", MAX_STYLES + 4))).is_none());
    let kept: Vec<&str> = sheet
        .get(&id("a-loaded"))
        .expect("the first id")
        .marks
        .keys()
        .map(MarkKey::as_str)
        .collect();
    assert_eq!(kept, ["b"]);
}

/// `PROSE-STYLE-086`: List reads on through Body, in a document with no List
/// entry and in one whose List sets a field of its own.
#[test]
fn list_reads_on_through_body() {
    let body = NamedStyle {
        overrides: Some(BuiltInStyle::Body),
        paragraph: ParagraphStyle {
            space_after: Some(PrintLength::<Pt>::new(30.0)),
            ..ParagraphStyle::default()
        },
        ..NamedStyle::default()
    };
    let list = NamedStyle {
        overrides: Some(BuiltInStyle::List),
        paragraph: ParagraphStyle {
            same_style_gap: Some(crate::message::SameStyleGap::Closed),
            ..ParagraphStyle::default()
        },
        ..NamedStyle::default()
    };
    let older = StyleSheet::of([(id("o:body"), body.clone())]);
    let newer = StyleSheet::of([(id("o:body"), body), (id("o:list"), list)]);
    for (sheet, gap) in [
        (older, None),
        (newer, Some(crate::message::SameStyleGap::Closed)),
    ] {
        let read = sheet.paragraph_of(&id("list"));
        assert_eq!(read.space_after, Some(PrintLength::<Pt>::new(30.0)));
        assert_eq!(read.same_style_gap, gap);
    }
}
