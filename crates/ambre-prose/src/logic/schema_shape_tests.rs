//! The schema shape belt: the key set and the value types a build writes,
//! frozen per `SCHEMA_VERSION` (`SCHEMA-018`).
//!
//! A shape is the document with every value removed: one line per reachable
//! path, each naming the type the value under it holds. Adding a key, dropping
//! one, or changing an `i64` into an `f64` moves a line; changing a title from
//! `"a"` to `"b"` does not. The frozen text is therefore a diff a reviewer
//! reads, and a build that writes a new shape under an unchanged
//! `SCHEMA_VERSION` turns red.
//!
//! **What holds the freeze honest.** A shape is only as wide as the scenario
//! that builds it. A key no command reaches leaves no line, so dropping it
//! would go unnoticed. [`every_declared_key_appears_in_the_shape`] closes that
//! gap: it demands a line for each key the schema enums of `doc.rs` and the
//! mark registry declare. A new key with no scenario behind it fails there
//! rather than passing silently.
//!
//! **What it cannot hold.** A value whose meaning moves under an unchanged key
//! and an unchanged type leaves the shape identical (`SCHEMA-017`). That half
//! is the reading belt's, in `schema_reading_tests.rs`, over this same scenario.

use crate::logic::gestures;
use crate::message::DocChar;
use crate::message::MarkKey;
use ambre_core::crdt::CrdtName;
use ambre_core::index::{Len, Pos, Span};
use std::collections::BTreeSet;

use ambre_core::schema::{migration_peer, step_fingerprint};
use loro::{ExportMode, LoroDoc, LoroValue, TreeID};

use crate::logic::ProseState;
use crate::logic::document;
use crate::logic::document::schema::{MIGRATIONS, SCHEMA_VERSION};
use crate::logic::outcome::tree_id;
use crate::message::HeadingLevel;
use crate::message::{
    Align, BlockInit, CellFormat, LineHeight, LineSpacingMultiple, ListStyle, OrderedStyle,
    ParagraphStyle, ProseCommand, StyleCommand, VAlign,
};
use ambre_core::{Authored, Instant, PrintLength, Pt};

/// The frozen shapes, one section per `SCHEMA_VERSION`.
const FROZEN: &str = include_str!("../../schema/shapes.txt");

/// The frozen scaffolding identities, one section per `SCHEMA_VERSION`.
const SCAFFOLD: &str = include_str!("../../schema/scaffold.txt");

/// What each migration step writes, one section per `SCHEMA_VERSION`.
const STEPS: &str = include_str!("../../schema/migrations.txt");

/// The source the key declarations are read from, so the coverage assertion
/// cannot drift from the module it guards.
pub(super) const DOC_SOURCE: &str = concat!(
    include_str!("document/mod.rs"),
    include_str!("document/anchors.rs"),
    include_str!("document/band.rs"),
    include_str!("document/containers.rs"),
    include_str!("document/error.rs"),
    include_str!("document/keys.rs"),
    include_str!("document/page.rs"),
    include_str!("document/style.rs"),
    include_str!("document/table.rs"),
    include_str!("document/tree.rs"),
    include_str!("document/values.rs"),
    include_str!("document/tests.rs"),
);

/// The segment a tree node, a body container or a user-named register collapses
/// to. Their names carry a `TreeID` or a peer id, so a shape that kept them
/// would differ between two runs of the same build.
pub(super) const ANY: &str = "*";

/// The type a value holds, named in the one spelling the freeze uses.
///
/// Not the Rust type and not Loro's. The number shapes Loro stores stay apart
/// here, because an `i64` key turning into an `f64` one is the drift this belt
/// exists to catch.
fn type_name(value: &LoroValue) -> &'static str {
    match value {
        LoroValue::Null => "null",
        LoroValue::Bool(_) => "bool",
        LoroValue::Double(_) => "f64",
        LoroValue::I64(_) => "i64",
        LoroValue::Binary(_) => "binary",
        LoroValue::String(_) => "string",
        LoroValue::List(_) => "list",
        LoroValue::Map(_) => "map",
        LoroValue::Container(_) => "container",
    }
}

/// A document's shape: the lines the freeze holds, plus the key segments the
/// coverage assertion answers from.
#[derive(Default)]
struct Shape {
    lines: BTreeSet<String>,
    keys: BTreeSet<String>,
}

impl Shape {
    /// Record one path and the type under it.
    fn record(&mut self, path: &str, value: &LoroValue) {
        self.lines.insert(format!("{path}: {}", type_name(value)));
    }
}

/// Walk a map, recording every key and descending into the nested maps.
///
/// A list is recorded and not entered: a table's column widths is the one
/// the schema holds, and its entries are numbers alone. The tree and the rich
/// text have their own readers below. Four keys collapse to [`ANY`]. One
/// names a block, as a table's region map does. One names an annotation,
/// one is the position a tab stop is keyed by, and one is the id of a style.
fn walk_map(prefix: &str, value: &LoroValue, shape: &mut Shape) {
    let LoroValue::Map(entries) = value else {
        return;
    };
    for (key, child) in entries.iter() {
        // A tab stop is keyed by its position, so its key is a value.
        let names_one = TreeID::try_from(key.as_str()).is_ok()
            || ambre_core::Uuid::parse_str(key).is_ok()
            || (prefix.ends_with("/tb") && key.parse::<i64>().is_ok())
            || prefix == document::Root::Styles.as_str();
        let key = if names_one {
            ANY.to_owned()
        } else {
            key.clone()
        };
        let path = format!("{prefix}/{key}");
        shape.keys.insert(key);
        shape.record(&path, child);
        match child {
            LoroValue::Map(_) => walk_map(&path, child, shape),
            // A list of maps, as a thread's replies are: each item is one
            // record of the same shape, read under [`ANY`].
            LoroValue::List(items) => {
                for item in items.iter() {
                    let item_path = format!("{path}/{ANY}");
                    if matches!(item, LoroValue::Map(_)) {
                        shape.record(&item_path, item);
                        walk_map(&item_path, item, shape);
                    }
                }
            }
            _ => {}
        }
    }
}

/// The shape of a document: the root registers, the tree nodes, and the bodies
/// with the marks laid over them.
fn shape_of(doc: &LoroDoc) -> Shape {
    let mut shape = Shape::default();
    let LoroValue::Map(roots) = doc.get_deep_value() else {
        return shape;
    };

    for (name, value) in roots.iter() {
        if document::parse_body_key(name).is_some() {
            // Every body is one shape: the name carries a `TreeID`.
            shape.keys.insert(body_tag(name));
            shape.record(ANY_BODY, value);
            continue;
        }
        shape.keys.insert(name.clone());
        shape.record(name, value);
        if name != document::Root::Blocks.as_str() {
            walk_map(name, value, &mut shape);
        }
    }

    walk_tree(doc, &mut shape);
    walk_marks(doc, &mut shape);
    shape
}

/// The body container, under the one name every body collapses to.
pub(super) const ANY_BODY: &str = "t:*";

/// The field a rich-text run carries its marks under. Loro's naming, not the
/// schema's, so it stays out of the frozen lines.
const RUN_MARKS: &str = "attributes";

/// The tag half of a body key, which is the key `doc.rs` declares.
fn body_tag(name: &str) -> String {
    name.split(':').next().unwrap_or(name).to_owned()
}

/// Every tree node's metadata map, merged into one shape.
///
/// The union is the point: a heading carries `a/level` and a paragraph does
/// not, and the schema holds both.
fn walk_tree(doc: &LoroDoc, shape: &mut Shape) {
    let tree = document::blocks(doc);
    for id in tree.nodes() {
        let Ok(meta) = tree.get_meta(id) else {
            continue;
        };
        walk_map(
            &format!("{}/{ANY}", document::Root::Blocks.as_str()),
            &meta.get_deep_value(),
            shape,
        );
    }
}

/// The mark keys laid over the bodies, which no deep value shows.
///
/// A mark lives in the rich-text runs rather than in a map, so the plain value
/// of a body is its characters alone.
fn walk_marks(doc: &LoroDoc, shape: &mut Shape) {
    let LoroValue::Map(roots) = doc.get_deep_value() else {
        return;
    };
    for name in roots.keys() {
        if document::parse_body_key(name).is_none() {
            continue;
        }
        let LoroValue::List(runs) = doc.get_text(name.as_str()).get_richtext_value() else {
            continue;
        };
        for run in runs.iter() {
            let LoroValue::Map(fields) = run else {
                continue;
            };
            // Loro nests a run's marks under one field of its own naming; the
            // keys the schema declares are the ones inside it.
            let Some(LoroValue::Map(marks)) = fields.get(RUN_MARKS) else {
                continue;
            };
            for (key, value) in marks.iter() {
                // A comment's key carries its thread, `cm:{id}`: the id
                // collapses as an annotation's identity does.
                let key = match key.split_once(':') {
                    Some((root, id)) if ambre_core::Uuid::parse_str(id).is_ok() => {
                        format!("{root}:{ANY}")
                    }
                    _ => key.clone(),
                };
                shape.keys.insert(key.clone());
                shape.record(&format!("{ANY_BODY}/@{key}"), value);
            }
        }
    }
}

/// Render a shape as the freeze holds it: one line per path, sorted.
fn render(shape: &Shape) -> String {
    let mut out = String::new();
    for line in &shape.lines {
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// The section of the freeze that names this version, or `None` when the freeze
/// carries no such section.
fn frozen_section(version: ambre_core::Version<ambre_core::schema::Schema>) -> Option<String> {
    section_of(FROZEN, version)
}

/// The section of a frozen text that names this version.
pub(super) fn section_of(
    frozen: &str,
    version: ambre_core::Version<ambre_core::schema::Schema>,
) -> Option<String> {
    let header = format!("== v{version}");
    let mut taken = String::new();
    let mut inside = false;
    for line in frozen.lines() {
        if line.starts_with("== ") {
            if inside {
                break;
            }
            inside = line.trim_end() == header;
            continue;
        }
        if inside && !line.is_empty() {
            taken.push_str(line);
            taken.push('\n');
        }
    }
    inside.then_some(taken)
}

/// Every `const NAME: &str = "literal";` a source declares.
///
/// The declarations are the schema's key vocabulary, and reading them here is
/// what makes a new key fail the coverage assertion rather than pass unseen.
pub(super) fn declared_string_consts(source: &str) -> Vec<String> {
    let mut found = Vec::new();
    for line in source.lines() {
        let bare = line.trim_start();
        // The declaration's visibility is not part of the key it names.
        let bare = bare
            .split_once("const ")
            .filter(|(before, _)| before.is_empty() || before.starts_with("pub"))
            .map(|(_, rest)| rest);
        let Some(rest) = bare else {
            continue;
        };
        let Some((_, tail)) = rest.split_once(": &str = ") else {
            continue;
        };
        let Some(literal) = tail.strip_prefix('"').and_then(|t| t.split('"').next()) else {
            continue;
        };
        if !literal.is_empty() {
            found.push(literal.to_owned());
        }
    }
    found
}

/// Every name the schema enums of `doc.rs` declare, through their `ALL`.
///
/// The attributes no command writes yet stay out ([`document::UNWRITTEN_ATTRS`]).
/// The text mark roots are read through [`declared_mark_roots`].
pub(super) fn declared_keys() -> Vec<String> {
    fn names<K: Copy>(all: &[K], spell: fn(K) -> &'static str) -> Vec<String> {
        all.iter().map(|key| spell(*key).to_owned()).collect()
    }
    let mut found = names(document::Root::ALL, document::Root::as_str);
    found.extend(names(document::MetaKey::ALL, document::MetaKey::as_str));
    found.extend(names(document::PageKey::ALL, document::PageKey::as_str));
    found.extend(names(
        document::DefaultsKey::ALL,
        document::DefaultsKey::as_str,
    ));
    found.extend(names(document::BandKey::ALL, document::BandKey::as_str));
    found.extend(names(document::NodeKey::ALL, document::NodeKey::as_str));
    found.extend(names(
        document::LineHeightKey::ALL,
        document::LineHeightKey::as_str,
    ));
    let written: Vec<document::AttrKey> = document::AttrKey::ALL
        .iter()
        .copied()
        .filter(|key| !document::UNWRITTEN_ATTRS.contains(key))
        .collect();
    found.extend(names(&written, document::AttrKey::as_str));
    found.extend(names(document::RegionKey::ALL, document::RegionKey::as_str));
    found.extend(names(document::AnnotKey::ALL, document::AnnotKey::as_str));
    found.extend(names(document::ReplyKey::ALL, document::ReplyKey::as_str));
    found.extend(names(document::StyleKey::ALL, document::StyleKey::as_str));
    found.extend(declared_string_consts(DOC_SOURCE));
    found
}

/// Every root the mark registry declares, through its `ALL`.
pub(super) fn declared_mark_roots() -> Vec<String> {
    crate::logic::document::mark::MarkRoot::ALL
        .iter()
        .map(|root| root.as_str().to_owned())
        .collect()
}

/// A document that reaches every key the schema declares.
///
/// One block per shape, every paragraph property set, and one mark per
/// registered root. It is deliberately not a realistic document: its job is
/// width, and the coverage assertion fails when it stops having it.
/// The last child of the tree's root, a band or a note included.
/// An insert that names no anchor lands there.
fn last_child(state: &ProseState) -> Option<crate::message::BlockId> {
    let tree = document::blocks(&state.doc);
    tree.children(None)?
        .last()
        .copied()
        .map(crate::logic::outcome::block_id)
}

/// A picture block at the end of the document, with every key an image
/// carries: its address, size, text, caption and a non-default alignment.
fn write_a_picture(state: &mut ProseState) {
    use crate::message::{DisplaySize, ImageWrap};
    use ambre_core::{Doc, Px};
    state.insert_picture(
        None,
        None,
        &crate::logic::tests::hash_of('a'),
        &ambre_core::Validated::new("A lighthouse."),
        DisplaySize::new(Px::<Doc>::new(320.0), Px::<Doc>::new(240.0)),
    );
    let Some(picture) = last_child(state) else {
        panic!("the scenario inserted a picture");
    };
    state.handle_command(ProseCommand::SetImageCaption {
        block_id: picture,
        caption: ambre_core::Validated::new("The lighthouse at dusk."),
    });
    // The text goes beside it first: a picture in the middle would move.
    state.handle_command(ProseCommand::SetImageWrap {
        block_id: picture,
        wrap: ImageWrap::Side,
    });
}

pub(super) fn document_of_every_key() -> ProseState {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    let root = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertText {
        block_id: root,
        pos: Pos::<DocChar>::ZERO,
        text: "The shape of a paragraph.".to_owned(),
    });
    document::node_of(&document::blocks(&state.doc), &tree_id(root))
        .expect("the first paragraph")
        .insert(document::NodeKey::Style, "Body")
        .expect("a style is written");
    state.doc.commit();
    state.handle_command(ProseCommand::SetParagraphStyle {
        block_id: root,
        style: ParagraphStyle {
            align: Some(Align::Center),
            indent_first: Some(PrintLength::<Pt>::new(1.0)),
            indent_left: Some(PrintLength::<Pt>::new(2.0)),
            indent_right: Some(PrintLength::<Pt>::new(3.0)),
            space_before: Some(PrintLength::<Pt>::new(4.0)),
            space_after: Some(PrintLength::<Pt>::new(5.0)),
            line_height: Some(LineHeight::Multiple(LineSpacingMultiple::ONE_AND_HALF)),
            keep_together: Some(crate::message::KeepTogether::Together),
            keep_with_next: Some(crate::message::KeepWithNext::WithNext),
            // Version 5: a break may leave one line alone.
            lone_lines: Some(crate::message::LoneLines::Allowed),
            // Version 11: no space toward a neighbour of the same style.
            same_style_gap: Some(crate::message::SameStyleGap::Closed),
            // Version 5: the text a list item draws around its number.
            list_marker: Some(crate::message::ListMarker {
                before: Some('('),
                after: Some(')'),
            }),
        },
    });
    // Version 5: the look of a paragraph mark, as an import of an empty
    // paragraph stores it.
    let _ = document::node_of(&document::blocks(&state.doc), &tree_id(root)).map(|node| {
        document::write_mark_look(
            &node,
            &[(
                crate::message::mark::MarkRoot::Bold.key(),
                loro::LoroValue::from(""),
            )],
        )
    });
    state.doc.commit();
    // Version 6: a drop cap, one key per field.
    state.handle_command(ProseCommand::SetSelectionDropCap {
        anchor: (root, Pos::<DocChar>::ZERO),
        focus: (root, Pos::<DocChar>::ZERO),
        edit: crate::message::DropCapEdit {
            place: Some(crate::message::DropCapPlace::InMargin),
            lines: Some(ambre_core::Bounded::<crate::message::DropCapLines>::of_u8::<4>()),
            font: Some(crate::message::LetterFont::Family(
                ambre_core::FontFamily::Serif,
            )),
            distance: Some(PrintLength::<Pt>::new(3.0)),
        },
    });
    // Version 3: a tab stop, one entry of the mergeable stop map.
    state.handle_command(ProseCommand::SetTabStop {
        block_id: root,
        from: None,
        to: Some(crate::message::TabStop {
            position: PrintLength::<Pt>::new(35.4),
            alignment: crate::message::TabAlignment::Decimal,
            leader: crate::message::TabLeader::Dotted,
        }),
    });
    // Seed leaves the heading font absent, so only a pick writes the key.
    state.handle_command(ProseCommand::SetDefaultFont {
        font: crate::message::DefaultFont::Heading(Some(ambre_core::FontFamily::Serif)),
    });
    for init in [
        BlockInit::Heading {
            level: HeadingLevel::H2,
        },
        BlockInit::ListItem {
            style: ListStyle::Bullet,
        },
        BlockInit::ListItem {
            style: ListStyle::Ordered(OrderedStyle::LowerRoman),
        },
        BlockInit::ListItem {
            style: ListStyle::Todo(crate::message::TodoMark::Done),
        },
        BlockInit::CodeBlock {
            lang: ambre_core::Validated::<crate::message::CodeLang>::parse("rust").ok(),
        },
        BlockInit::HRule,
        BlockInit::PageBreak,
    ] {
        state.handle_command(ProseCommand::InsertBlock {
            parent_id: None,
            after_id: Some(root),
            init,
            style_id: None,
        });
    }
    write_a_table(&mut state, root);
    state.handle_command(ProseCommand::InsertToc {
        parent_id: None,
        after_id: Some(root),
        max_level: HeadingLevel::H3,
        numbered: crate::message::TocNumbering::Numbered,
    });
    write_the_bands(&mut state);
    write_a_note_and_a_reference(&mut state, root);
    hide_the_rule(&mut state);
    write_a_thread(&mut state, root);
    write_a_suggestion(&mut state, root);
    // No command sets the document locale yet, so the scenario writes the
    // register directly: the freeze still has to hold its type.
    if document::meta(&state.doc)
        .insert(document::MetaKey::Locale, "fr")
        .is_err()
    {
        panic!("the scenario could not write the locale");
    }
    state.doc.commit();
    for key in mark_roots_to_apply() {
        // The style path refuses an anchor its own command owns
        // (`PROSE-FEAT-298`). The scenario still has to reach every root, so
        // it lays those marks on the body directly. A run takes the capitals
        // from an import alone, which lays them so too. A mark that turns a
        // property off is written against a style, never by its own key.
        if crate::logic::document::mark::is_owned_anchor(&key)
            || matches!(key.as_str(), "cp" | "rg" | "ni" | "nu" | "ns")
        {
            let body = document::get_block_text(&state.doc, &crate::logic::outcome::tree_id(root));
            let value = mark_value_for(key.as_str());
            let text = value
                .as_ref()
                .map_or("", crate::logic::document::mark::MarkValue::as_str);
            if body.mark(0..3, key.as_str(), text).is_err() {
                panic!("the scenario could not lay the {key} mark");
            }
            state.doc.commit();
            continue;
        }
        state.handle_command(gestures::mark(
            root,
            Span::<DocChar>::from_usize_range(0..3),
            key.clone(),
            mark_value_for(key.as_str()),
        ));
    }
    // Written last, so the blocks and the operations of every earlier line
    // keep the names and the counters version 1 froze them under.
    write_a_picture(&mut state);
    write_the_styles(&mut state, root);
    write_a_section(&mut state);
    // Version 12: a block a restore brought back names the one it stands for.
    let brought_back = state
        .root_blocks()
        .last()
        .copied()
        .expect("a document holds a paragraph");
    document::node_of(&document::blocks(&state.doc), &tree_id(brought_back))
        .expect("the last paragraph")
        .insert(document::NodeKey::Replaces, "1@1")
        .expect("a stand-in is written");
    state.doc.commit();
    state
}

/// Version 10: a picture with text beside it, and a section break with every
/// setting of its part. Written last, so no earlier line moves.
fn write_a_section(state: &mut ProseState) {
    use crate::message::{
        BandState, FirstPage, ImageAlign, PageEdit, PageMargin, PageNumbering, PageStart,
        SectionBands, SectionEdit,
    };
    use ambre_core::{Bounded, Mm};
    let Some(picture) = last_child(state) else {
        panic!("the scenario inserted a picture");
    };
    state.handle_command(ProseCommand::SetImageAlign {
        block_id: picture,
        align: ImageAlign::Center,
    });
    state.handle_command(ProseCommand::SetImageDistance {
        block_id: picture,
        distance: PrintLength::<Pt>::new(12.0),
    });
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(picture),
        init: BlockInit::SectionBreak,
        style_id: None,
    });
    let Some(opened) = state.root_blocks().last().copied() else {
        panic!("the scenario inserted a section break");
    };
    let mm = PrintLength::<Mm>::new;
    let margin = |margin, to| SectionEdit::Page(PageEdit::Margin { margin, to: mm(to) });
    for edit in [
        SectionEdit::Page(PageEdit::Sheet {
            width: mm(297.0),
            height: mm(210.0),
        }),
        margin(PageMargin::Top, 11.0),
        margin(PageMargin::Bottom, 12.0),
        margin(PageMargin::Left, 13.0),
        margin(PageMargin::Right, 14.0),
        // Shown before it is its own, so the part copies no band of the
        // document and the frozen lines stay.
        SectionEdit::Header(BandState::On),
        SectionEdit::Footer(BandState::On),
        SectionEdit::Bands(SectionBands::Own),
        SectionEdit::FirstPage(FirstPage::OwnBands),
        SectionEdit::Numbers(PageNumbering::From(Bounded::<PageStart>::of_u16::<5>())),
    ] {
        state.handle_command(ProseCommand::SetSection {
            block_id: opened,
            edit,
        });
    }
    let bands = state.sections().last().map(|part| part.bands);
    let Some(footer) = bands.and_then(|bands| bands.footer.block) else {
        panic!("the bands come with the break");
    };
    state.handle_command(ProseCommand::SetBandAlign {
        block_id: crate::logic::outcome::block_id(footer),
        align: Align::Right,
    });
}

/// An edited built-in with every field a style holds, and a character style
/// made of the first word, then deleted. Written after the picture, so no
/// earlier line moves.
fn write_the_styles(state: &mut ProseState, root: crate::message::BlockId) {
    use crate::message::{ListStyle, OrderedStyle, StyleEdit, StyleId};
    let heading = StyleId::new("heading-1".to_owned());
    let edits = [
        StyleEdit::SetParagraph(ParagraphStyle {
            space_after: Some(ambre_core::PrintLength::new(12.0)),
            ..ParagraphStyle::default()
        }),
        StyleEdit::SetMark {
            key: MarkKey::new("fs".to_owned()),
            value: mark_value_for("fs"),
        },
        StyleEdit::SetParent(StyleId::new("body".to_owned())),
        StyleEdit::SetNext(Some(StyleId::new("body".to_owned()))),
        StyleEdit::SetNumbering(Some(ListStyle::Ordered(OrderedStyle::LowerRoman))),
    ];
    for edit in edits {
        state.handle_command(ProseCommand::Style(StyleCommand::EditStyle {
            style: heading.clone(),
            edit,
        }));
    }
    state.handle_command(ProseCommand::Style(
        StyleCommand::CreateStyleFromSelection {
            anchor: (root, Pos::<DocChar>::ZERO),
            focus: (root, Pos::<DocChar>::new(3)),
            name: ambre_core::Opaque::new("Lead".to_owned()),
            kind: crate::logic::document::sheet::StyleKind::Character,
        },
    ));
    let sheet = crate::logic::document::sheet::read_sheet(&state.doc, &state.roots);
    let made = sheet
        .iter()
        .find(|(_, style)| style.name.as_ref().map(|n| n.as_str()) == Some("Lead"));
    let Some(lead) = made.map(|(id, _)| id.clone()) else {
        panic!("the scenario could not make a style");
    };
    state.handle_command(ProseCommand::Style(StyleCommand::DeleteStyle {
        style: lead,
    }));
}

/// Both sides shown, the first page's own bands on, one band aligned, a
/// field in it, and the last-modified stamp.
fn write_the_bands(state: &mut ProseState) {
    use crate::message::{DateFieldFormat, HeaderField, HfTarget};
    state.handle_command(ProseCommand::SetHeaderEnabled {
        shown: crate::message::BandState::On,
    });
    state.handle_command(ProseCommand::SetFooterEnabled {
        shown: crate::message::BandState::On,
    });
    state.handle_command(ProseCommand::SetDifferentFirstPage {
        first_page: crate::message::FirstPage::OwnBands,
    });
    let Some(header) = state.bands().header else {
        panic!("the scenario showed the header");
    };
    state.handle_command(ProseCommand::SetBandAlign {
        block_id: header,
        align: Align::Center,
    });
    state.handle_command(ProseCommand::InsertHeaderField {
        part: None,
        field: HeaderField::Date(DateFieldFormat::Iso),
        target: HfTarget::FirstPage,
        pos: Pos::<DocChar>::ZERO,
    });
    state.handle_command(ProseCommand::StampModified {
        now: Instant::<Authored>::new(1),
    });
}

/// The horizontal rule deleted, so the hiding marker is written.
fn hide_the_rule(state: &mut ProseState) {
    let Some(rule) = state
        .root_blocks()
        .into_iter()
        .find(|id| state.block_type_of(id) == Some(crate::message::BlockType::HRule))
    else {
        panic!("the scenario inserted a rule");
    };
    state.handle_command(ProseCommand::DeleteBlock { block_id: rule });
}

/// A comment thread on `root`, with one reply after its opening one.
fn write_a_thread(state: &mut ProseState, root: crate::message::BlockId) {
    state.set_user_id(ambre_core::Id::from_bytes([7; 16]));
    state.handle_command(ProseCommand::AddComment {
        block_id: root,
        range: Span::<DocChar>::from_usize_range(0..1),
        text: "A comment.".to_owned(),
        now: Instant::<Authored>::new(1),
    });
    let Some(thread) = state.comments().into_iter().next() else {
        panic!("the scenario opened a thread");
    };
    state.handle_command(ProseCommand::ReplyToComment {
        comment_id: thread.comment_id,
        text: "A reply.".to_owned(),
        now: Instant::<Authored>::new(2),
    });
    let Some(second) = state
        .comments()
        .first()
        .and_then(|t| t.replies.get(1).cloned())
    else {
        panic!("the scenario replied to the thread");
    };
    state.handle_command(ProseCommand::EditCommentReply {
        comment_id: thread.comment_id,
        reply_id: second.reply_id,
        new_text: "A corrected reply.".to_owned(),
        now: Instant::<Authored>::new(3),
    });
}

/// A suggested insertion and a suggested deletion on `root`, the mode off
/// again after them.
fn write_a_suggestion(state: &mut ProseState, root: crate::message::BlockId) {
    state.handle_command(ProseCommand::EnableTrackChanges {
        mode: crate::message::EditMode::Suggesting,
    });
    state.handle_command(ProseCommand::InsertText {
        block_id: root,
        pos: Pos::<DocChar>::ZERO,
        text: "S".to_owned(),
    });
    state.handle_command(ProseCommand::DeleteText {
        block_id: root,
        range: Span::<DocChar>::from_usize_range(3..4),
    });
    state.handle_command(ProseCommand::EnableTrackChanges {
        mode: crate::message::EditMode::Editing,
    });
}

/// A footnote called from `root`, and three cross references there: to the
/// page and the words of `root`, and to the number of the note.
fn write_a_note_and_a_reference(state: &mut ProseState, root: crate::message::BlockId) {
    state.handle_command(ProseCommand::InsertFootnote {
        block_id: root,
        pos: Pos::<DocChar>::ZERO,
        note_text: "A note.".to_owned(),
    });
    state.handle_command(ProseCommand::InsertCrossRef {
        block_id: root,
        pos: Pos::<DocChar>::ZERO,
        target: crate::message::CrossRefTarget::Block(root),
        kind: crate::message::CrossRefKind::PageNumber,
    });
    let Some(note) = state.footnotes().into_iter().next() else {
        panic!("the scenario inserted a note");
    };
    // At the end, past the span that carries every mark.
    let end = Pos::<DocChar>::from_usize(state.text_of(&root).unwrap_or_default().chars().count());
    for (target, kind) in [
        (
            crate::message::CrossRefTarget::Block(root),
            crate::message::CrossRefKind::Words,
        ),
        (
            crate::message::CrossRefTarget::Note(note.footnote_id),
            crate::message::CrossRefKind::Number,
        ),
    ] {
        state.handle_command(ProseCommand::InsertCrossRef {
            block_id: root,
            pos: end,
            target,
            kind,
        });
    }
}

/// A two by two table after `root`, its first row merged and its last cell
/// carrying every cell property.
fn write_a_table(state: &mut ProseState, root: crate::message::BlockId) {
    state.handle_command(ProseCommand::InsertTable {
        parent_id: None,
        after_id: Some(root),
        rows: Len::<ambre_bus::app::grid::Row>::new(2),
        cols: Len::<ambre_bus::app::grid::Col>::new(2),
    });
    let Some(table) = state
        .root_blocks()
        .into_iter()
        .find(|id| state.block_type_of(id) == Some(crate::message::BlockType::Table))
    else {
        panic!("the scenario inserted a table");
    };
    state.handle_command(ProseCommand::MergeTableCells {
        table_id: table,
        start: crate::logic::tables::tests::pos((0, 0)),
        end: crate::logic::tables::tests::pos((0, 1)),
        mode: crate::message::MergeMode::All,
    });
    let last = crate::logic::tables::tests::cell_at(state, tree_id(table), 1, 1);
    let cell = crate::logic::outcome::block_id(last);
    for format in [
        CellFormat::Fill(Some(ambre_core::Rgb::from_bits(0x00ff_8800))),
        CellFormat::VAlign(VAlign::Middle),
        CellFormat::Padding(PrintLength::<Pt>::new(4.0)),
    ] {
        state.format_cell(cell, format);
    }
    state.write_old_border(
        &last,
        PrintLength::<Pt>::new(0.5),
        ambre_core::Rgb::from_bits(0x0000_0000),
    );
    state.handle_command(ProseCommand::DrawTableBorders(
        crate::message::TableBorders {
            table_id: table,
            start: crate::logic::tables::tests::pos((1, 0)),
            end: crate::logic::tables::tests::pos((1, 0)),
            preset: ambre_core::BorderPreset::All,
            pen: ambre_core::BorderPen {
                line: ambre_core::BorderLine::Dashed,
                colour: Some(ambre_core::Rgb::from_bits(0x001f_4e79)),
            },
        },
    ));
    state.handle_command(ProseCommand::SetTablePlace {
        table_id: table,
        place: crate::message::TablePlace::Centre,
    });
    state.handle_command(ProseCommand::RepeatHeaderRows {
        table_id: table,
        through: ambre_core::index::Pos::new(0),
    });
    state.handle_command(ProseCommand::ResizeTableRows {
        table_id: table,
        first: ambre_core::index::Pos::new(1),
        last: ambre_core::index::Pos::new(1),
        height: PrintLength::<Pt>::new(24.0),
    });
}

/// The mark key written for each registered root.
///
/// The header-field root is registered alone and addressed through its four
/// children, so it is written as one of them (`mark.rs`).
fn mark_roots_to_apply() -> Vec<MarkKey> {
    let mut keys: Vec<MarkKey> = declared_mark_roots()
        .into_iter()
        .map(|root| MarkKey::new(if root == "f" { "f:pn".to_owned() } else { root }))
        .collect();
    keys.sort();
    keys.dedup();
    // A mark that turns a property on takes off the one that turns it off, so
    // these come last.
    keys.sort_by_key(|key| {
        crate::logic::document::mark::MarkRoot::exactly(key)
            .and_then(crate::logic::document::mark::MarkRoot::turns_off)
            .is_some()
    });
    keys
}

/// A value the key's own grammar accepts (`PROSE-FEAT-022`).
///
/// A flag key takes none, a colour takes a hexadecimal record and a size takes
/// a number. Every other key takes any text.
fn mark_value_for(key: &str) -> Option<crate::logic::document::mark::MarkValue> {
    match key {
        "b" | "rg" | "i" | "ni" | "u" | "nu" | "s" | "ns" | "cp" | "sup" | "sub" | "c" => None,
        "fg" | "bg" => Some(crate::logic::document::mark::test_value("#ff8800")),
        "fs" => Some(crate::logic::document::mark::test_value("11")),
        _ => Some(crate::logic::document::mark::test_value("x")),
    }
}

#[test]
fn the_shape_a_build_writes_is_the_shape_frozen_for_its_version() {
    let state = document_of_every_key();
    let written = render(&shape_of(&state.doc));
    let Some(frozen) = frozen_section(SCHEMA_VERSION) else {
        panic!(
            "`schema/shapes.txt` carries no `== v{SCHEMA_VERSION}` section. \
             The version rose without a freeze; add the section below:\n{written}"
        );
    };
    assert_eq!(
        written, frozen,
        "the shape this build writes is not the shape frozen for \
         SCHEMA_VERSION {SCHEMA_VERSION}. A key or a value type moved, so raise \
         SCHEMA_VERSION and freeze the new shape as its own section \
         (`SCHEMA-018`)."
    );
}

/// Every build of one version writes the same scaffolding (`AUTHOR-024`).
/// The identity hashes the scaffolding's bytes, so it moves with any of them.
#[test]
fn the_scaffold_a_build_writes_is_the_scaffold_frozen_for_its_version() {
    let Some(identity) = super::scaffold_identity() else {
        panic!("the CRDT engine refused the scaffolding");
    };
    let written = format!("{identity:016x}\n");
    assert_eq!(
        section_of(SCAFFOLD, SCHEMA_VERSION).as_deref(),
        Some(written.as_str()),
        "the scaffolding this build writes is not the one frozen for \
         SCHEMA_VERSION {SCHEMA_VERSION} in `schema/scaffold.txt`. Another \
         build of that version writes it under another identity, and a delta \
         that waits on it never applies. Raise SCHEMA_VERSION and append a section."
    );
}

/// The canonical document of the version a step leaves: that version's
/// layout, holding what the step rewrites, written under a fixed identity.
/// Each step reads its own, so a step added later never moves what an earlier
/// one writes.
fn canonical(from: ambre_core::Version<ambre_core::schema::Schema>) -> LoroDoc {
    match from.get() {
        // Version 1: a document with no heading font. The step to 2 rewrites
        // nothing but the register.
        1 => {
            let doc = LoroDoc::new();
            doc.set_peer_id(1).expect("a fixed peer");
            let _ = doc
                .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
                .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 1_i64);
            doc.commit();
            doc
        }
        // Version 2: a document with no tab stop. The step to 3 rewrites
        // nothing but the register.
        2 => {
            let doc = LoroDoc::new();
            doc.set_peer_id(1).expect("a fixed peer");
            let _ = doc
                .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
                .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 2_i64);
            doc.commit();
            doc
        }
        // Version 3: a document with no character style mark. The step to 4
        // rewrites nothing but the register.
        3 => {
            let doc = LoroDoc::new();
            doc.set_peer_id(1).expect("a fixed peer");
            let _ = doc
                .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
                .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 3_i64);
            doc.commit();
            doc
        }
        // Version 4: a document with no list marker and no mark look, whose
        // defaults the seed wrote. The step to 5 rewrites nothing but the
        // register.
        4 => {
            let doc = LoroDoc::new();
            doc.set_peer_id(1).expect("a fixed peer");
            let _ = doc
                .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
                .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 4_i64);
            doc.commit();
            doc
        }
        // Version 5: a document with no drop cap. The step to 6 rewrites
        // nothing but the register.
        5 => {
            let doc = LoroDoc::new();
            doc.set_peer_id(1).expect("a fixed peer");
            let _ = doc
                .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
                .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 5_i64);
            doc.commit();
            doc
        }
        // Version 6: a document with no edge pen, no table place and no header
        // count. The step to 7 rewrites nothing but the register.
        6 => {
            let doc = LoroDoc::new();
            doc.set_peer_id(1).expect("a fixed peer");
            let _ = doc
                .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
                .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 6_i64);
            doc.commit();
            doc
        }
        // Version 7: a document with no deleted style, no next style and no
        // numbered style. The step to 8 rewrites nothing but the register.
        7 => {
            let doc = LoroDoc::new();
            doc.set_peer_id(1).expect("a fixed peer");
            let _ = doc
                .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
                .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 7_i64);
            doc.commit();
            doc
        }
        // Version 8: a document that stores an empty title. The step to 9
        // deletes the key.
        8 => {
            let doc = LoroDoc::new();
            doc.set_peer_id(1).expect("a fixed peer");
            let meta = doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str());
            let _ = meta.insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 8_i64);
            let _ = meta.insert("title", "");
            doc.commit();
            doc
        }
        // Version 9: a document with no correction time and
        // no reference to a note. The step to 10 rewrites nothing but the
        // register.
        9 => {
            let doc = LoroDoc::new();
            doc.set_peer_id(1).expect("a fixed peer");
            let _ = doc
                .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
                .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 9_i64);
            doc.commit();
            doc
        }
        // Version 10: a document with no mark that turns off the italic or a
        // line of its style. The step to 11 rewrites nothing but the register.
        10 => {
            let doc = LoroDoc::new();
            doc.set_peer_id(1).expect("a fixed peer");
            let _ = doc
                .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
                .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 10_i64);
            doc.commit();
            doc
        }
        // Version 11: a document with no block a restore brought back. The step
        // to 12 rewrites nothing but the register.
        11 => {
            let doc = LoroDoc::new();
            doc.set_peer_id(1).expect("a fixed peer");
            let _ = doc
                .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
                .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 11_i64);
            doc.commit();
            doc
        }
        _ => panic!("the step from version {from} has no canonical document: write one here"),
    }
}

/// Each step of the registry, run as the gate runs it on its canonical
/// document. One line per step: `from -> to` and what it wrote.
fn steps_written() -> Vec<String> {
    MIGRATIONS
        .iter()
        .map(|step| {
            let stored = canonical(step.from)
                .export(ExportMode::Snapshot)
                .expect("a snapshot");
            let scratch = LoroDoc::new();
            scratch.import(&stored).expect("the snapshot imports");
            let heads = scratch.oplog_frontiers();
            scratch
                .set_peer_id(
                    migration_peer(heads.iter().map(|id| {
                        (
                            ambre_core::PeerId::new(id.peer),
                            ambre_core::OpCounter::new(id.counter),
                        )
                    }))
                    .get(),
                )
                .expect("the migration identity");
            let before = scratch.oplog_vv();
            (step.apply)(&scratch).expect("the step runs on its canonical document");
            let written = scratch
                .export(ExportMode::updates(&before))
                .expect("the step's writes export");
            format!(
                "{} -> {} {}",
                step.from,
                step.to,
                step_fingerprint(&written)
            )
        })
        .collect()
}

/// Every build of one version runs each migration step alike (`AUTHOR-024`).
/// A step stamps the version it reaches, so a raised version moves every line
/// and freezes a section of its own.
#[test]
fn each_migration_step_writes_what_its_version_froze() {
    let listed: String = steps_written()
        .iter()
        .map(|line| format!("{line}\n"))
        .collect();
    assert_eq!(
        section_of(STEPS, SCHEMA_VERSION).as_deref(),
        Some(listed.as_str()),
        "a migration step this build runs writes other operations than the \
         ones frozen for SCHEMA_VERSION {SCHEMA_VERSION} in \
         `schema/migrations.txt`. A peer on another build of that version \
         migrates the same document another way. Restore the step, or raise \
         SCHEMA_VERSION and append a section."
    );
}

/// Version 2 adds one key to version 1 and moves no other line. A version 1
/// reader ignores a key it does not know, so it loses the heading font
/// alone. The key is optional: seed leaves it absent, and an
/// absent key reads as the body font (`PROSE-146`).
#[test]
fn version_2_adds_the_optional_heading_font_and_moves_no_other_line() {
    let lines = |v: u32| -> BTreeSet<String> {
        frozen_section(ambre_core::Version::new(v))
            .expect("a frozen section")
            .lines()
            .map(str::to_owned)
            .collect()
    };
    let (one, two) = (lines(1), lines(2));
    let added: Vec<_> = two.difference(&one).cloned().collect();
    assert_eq!(added, ["meta/defaults/heading_font_family: string"]);
    assert_eq!(one.difference(&two).count(), 0, "version 2 drops no line");

    let fresh = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    let path = "meta/defaults/heading_font_family";
    assert!(
        !render(&shape_of(&fresh.doc)).contains(path),
        "seed writes no heading font"
    );
    let defaults = fresh.defaults();
    assert_eq!(defaults.heading_font_family, None);
    let heading = crate::logic::document::style::resolve(
        &std::collections::BTreeMap::new(),
        crate::logic::document::style::BlockContext {
            block_type: crate::message::BlockType::Heading,
            heading_level: Some(HeadingLevel::H1),
        },
        &defaults,
    );
    assert_eq!(heading.font_family, Some(defaults.font_family));
}

#[test]
fn every_declared_key_appears_in_the_shape() {
    let state = document_of_every_key();
    let shape = shape_of(&state.doc);
    let mut declared = declared_keys();
    declared.extend(declared_mark_roots());
    for key in declared {
        let reached = shape.keys.contains(&key)
            || shape
                .keys
                .iter()
                .any(|seen| seen.split(':').next() == Some(key.as_str()));
        assert!(
            reached,
            "`{key}` is declared as a schema key and no line of the shape \
             carries it. Either the scenario stopped reaching it, or the key is \
             new and the scenario has to write it before the freeze can hold it."
        );
    }
}

#[test]
fn a_value_changing_leaves_the_shape_alone() {
    let first = document_of_every_key();
    let mut second = document_of_every_key();
    let block = second.root_blocks()[0];
    second.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: "A different sentence entirely.".to_owned(),
    });
    assert_eq!(
        render(&shape_of(&first.doc)),
        render(&shape_of(&second.doc)),
        "the shape reads the types and not the values"
    );
}

#[test]
fn a_key_appearing_moves_the_shape() {
    let state = document_of_every_key();
    let before = render(&shape_of(&state.doc));
    // The key is outside the schema on purpose, so it reaches the map raw.
    document::root_map(&state.doc, document::Root::Meta)
        .insert("a_key_no_build_writes", 1_i64)
        .expect("the register takes a key");
    assert_ne!(
        before,
        render(&shape_of(&state.doc)),
        "a key appearing has to move the shape, or the freeze holds nothing"
    );
}

#[test]
fn a_value_type_changing_moves_the_shape() {
    let state = document_of_every_key();
    let before = render(&shape_of(&state.doc));
    // `locale` is stored as a string; the same key under a number is the drift
    // a reviewer cannot be asked to spot.
    document::meta(&state.doc)
        .insert(document::MetaKey::Locale, 1_i64)
        .expect("the register takes a key");
    assert_ne!(
        before,
        render(&shape_of(&state.doc)),
        "a value type changing has to move the shape"
    );
}
