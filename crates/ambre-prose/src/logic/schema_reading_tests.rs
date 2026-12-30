//! The schema reading belt: what each stored value means, frozen per
//! `SCHEMA_VERSION` (`SCHEMA-017`).
//!
//! The shape belt freezes the keys and the types. An indent stored in points
//! and read in pixels keeps both, so the shape stays green while every older
//! document lays out wrong. This belt freezes the other half: one line per
//! stored value, carrying the value as stored and what this build reads it as.
//!
//! **Two columns, two drifts.** A line reads `path = stored => reading`. A
//! second document that opened the first one's snapshot takes the reading,
//! through the readers the layout and the view use. A reader that moves its unit moves the reading. A writer and a
//! reader that move together leave the reading alone and move the stored
//! value. Either way the frozen text turns red under an unchanged
//! `SCHEMA_VERSION`.
//!
//! **Absolute units.** A reading names its unit: a length in px, a font size
//! in pt, a colour as `#rrggbbaa`. A block is named by its place in the tree,
//! one-based from the root, so the line says which block it is about.
//!
//! **What no reader reads.** A few registers are written and read by nothing
//! in this build. [`UNREAD`] names them, and their line says so. A reader
//! landing for one of them moves its line, which is the review it is owed.
//!
//! **What holds the freeze honest.** A stored value with no reading fails
//! [`every_stored_value_has_a_reading`], and a declared key the scenario does
//! not reach fails [`every_declared_key_has_a_reading`]. The scenario is the
//! shape belt's, so the two belts read the same document. Its values are
//! frozen here, so a command added to it lands with a raised version.

use crate::message::{DocChar, FootnoteCall};
use ambre_core::Rgba;
use ambre_core::crdt::CrdtName;
use ambre_core::index::{Len, Pos};
use ambre_core::{Ordinal, PrintLength, Pt};
use std::collections::BTreeSet;

use ambre_core::Uuid;
use ambre_core::schema::verdict;
use loro::{LoroValue, TreeID, TreeParentId};

use super::schema_shape::{
    ANY, ANY_BODY, declared_keys, declared_mark_roots, document_of_every_key, section_of,
};
use crate::logic::ProseState;
use crate::logic::document;
use crate::logic::document::mark::{MarkRoot, Script};
use crate::logic::document::schema::SCHEMA_VERSION;
use crate::logic::document::style::ResolvedStyle;
use crate::logic::layout::geometry::PageBox;
use crate::logic::layout::measure::EffectiveStyle;
use crate::logic::layout::pass::{cell_style, column_widths};
use crate::logic::outcome::block_id;
use crate::message::ParagraphStyle;
use ambre_core::Flag as _;

/// The frozen readings, one section per `SCHEMA_VERSION`.
const FROZEN: &str = include_str!("../../schema/readings.txt");

/// The stored paths no reader of this build reads. Each is written, kept and
/// merged, and nothing lays out or draws it yet.
const UNREAD: [&str; 2] = ["meta/page/orientation", "meta/pageless"];

/// One segment below a root: a map key, or a position in a list.
#[derive(Clone)]
enum Segment {
    Key(String),
    At(usize),
}

/// One stored value: the root it sits under, the segments down to it, and the
/// value. A mark is stored under its body, with the character it starts on.
struct Stored {
    root: String,
    segments: Vec<Segment>,
    value: LoroValue,
    offset: u32,
}

impl Stored {
    /// The map key at `depth`, if the segment there is one.
    fn key(&self, depth: usize) -> Option<&str> {
        match self.segments.get(depth)? {
            Segment::Key(key) => Some(key),
            Segment::At(_) => None,
        }
    }

    /// The list position at `depth`, if the segment there is one.
    fn at(&self, depth: usize) -> Option<usize> {
        match self.segments.get(depth)? {
            Segment::At(at) => Some(*at),
            Segment::Key(_) => None,
        }
    }

    /// The stored string, for a register that holds an id or a name.
    fn string(&self) -> Option<&str> {
        match &self.value {
            LoroValue::String(text) => Some(text),
            _ => None,
        }
    }
}

/// Every stored value of a document: the root registers walked to their
/// leaves, each block's metadata, each body, and the marks laid over it.
fn stored_values(state: &ProseState) -> Vec<Stored> {
    let mut found = Vec::new();
    let LoroValue::Map(roots) = state.doc.get_deep_value() else {
        return found;
    };
    for (root, value) in roots.iter() {
        if document::Root::parse(root) == Some(document::Root::Blocks) {
            continue;
        }
        walk(root, Vec::new(), value, &mut found);
        if let Some(block) = document::parse_body_key(root) {
            marks(state, root, &block, &mut found);
        }
    }
    let tree = document::blocks(&state.doc);
    for id in tree.nodes() {
        let Ok(meta) = tree.get_meta(id) else {
            continue;
        };
        let at = vec![Segment::Key(id.to_string())];
        walk(
            document::Root::Blocks.as_str(),
            at,
            &meta.get_deep_value(),
            &mut found,
        );
    }
    found
}

fn walk(root: &str, segments: Vec<Segment>, value: &LoroValue, found: &mut Vec<Stored>) {
    let below = |segment| {
        let mut path = segments.clone();
        path.push(segment);
        path
    };
    match value {
        LoroValue::Map(entries) if !entries.is_empty() => {
            for (key, child) in entries.iter() {
                walk(root, below(Segment::Key(key.clone())), child, found);
            }
        }
        LoroValue::List(items) if !items.is_empty() => {
            for (at, item) in items.iter().enumerate() {
                walk(root, below(Segment::At(at)), item, found);
            }
        }
        _ => found.push(Stored {
            root: root.to_owned(),
            segments,
            value: value.clone(),
            offset: 0,
        }),
    }
}

/// The marks laid over one body, one value per run and key, each with the
/// character its run starts on.
fn marks(state: &ProseState, root: &str, block: &TreeID, found: &mut Vec<Stored>) {
    let mut offset = 0_u32;
    for span in document::get_block_text(&state.doc, block).to_delta() {
        let loro::TextDelta::Insert { insert, attributes } = span else {
            continue;
        };
        for (key, value) in attributes.iter().flatten() {
            found.push(Stored {
                root: root.to_owned(),
                segments: vec![Segment::Key(format!("@{key}"))],
                value: value.clone(),
                offset,
            });
        }
        offset = offset.saturating_add(u32::try_from(insert.chars().count()).unwrap_or(0));
    }
}

/// A stored value in the one spelling the freeze uses.
fn stored_text(value: &LoroValue) -> String {
    match value {
        LoroValue::String(text) => format!("{:?}", text.as_str()),
        LoroValue::Binary(bytes) => bytes.iter().map(|b| format!("{b:02x}")).collect(),
        LoroValue::Double(n) => n.to_string(),
        LoroValue::I64(n) => n.to_string(),
        LoroValue::Bool(b) => b.to_string(),
        LoroValue::Map(entries) if entries.is_empty() => "{}".to_owned(),
        other => format!("{other:?}"),
    }
}

/// Whether a key names one entry, a block or an annotation, rather than a
/// schema word.
fn names_one(key: &str) -> bool {
    TreeID::try_from(key).is_ok() || Uuid::parse_str(key).is_ok()
}

/// The path a value is frozen under, as in the shape. A block, a body, an
/// annotation and a list position collapse to [`ANY`]. So does the thread a
/// comment or a suggestion mark carries.
fn frozen_path(stored: &Stored) -> String {
    let mut path = if document::parse_body_key(&stored.root).is_some() {
        ANY_BODY.to_owned()
    } else {
        stored.root.clone()
    };
    let mut parent: Option<&str> = None;
    for segment in &stored.segments {
        let word = match segment {
            Segment::Key(key) => match key.split_once(':') {
                // A style is keyed by its id, a value.
                _ if parent.is_none() && stored.root == document::Root::Styles.as_str() => {
                    ANY.to_owned()
                }
                Some((mark, id)) if Uuid::parse_str(id).is_ok() => format!("{mark}:{ANY}"),
                _ if names_one(key) => ANY.to_owned(),
                // A tab stop is keyed by its position, a value.
                _ if parent == Some("tb") && key.parse::<i64>().is_ok() => ANY.to_owned(),
                _ => key.clone(),
            },
            Segment::At(_) => ANY.to_owned(),
        };
        parent = match segment {
            Segment::Key(key) => Some(key.as_str()),
            Segment::At(_) => None,
        };
        path.push('/');
        path.push_str(&word);
    }
    path
}

/// A block, by its place in the tree: one-based, a dot per level.
fn block_name(state: &ProseState, id: &TreeID) -> String {
    let tree = document::blocks(&state.doc);
    let mut places = Vec::new();
    let mut current = *id;
    loop {
        let parent = tree.parent(current);
        let siblings = tree
            .children(parent.unwrap_or(TreeParentId::Root))
            .unwrap_or_default();
        let Some(at) = siblings.iter().position(|sibling| *sibling == current) else {
            return "a detached block".to_owned();
        };
        places.push((at + 1).to_string());
        match parent {
            Some(TreeParentId::Node(up)) => current = up,
            _ => break,
        }
    }
    places.reverse();
    format!("block {}", places.join("."))
}

/// A packed `0xRRGGBBAA` colour.
fn colour(rgba: Rgba) -> String {
    format!("#{:08x}", rgba.bits())
}

/// An author as it was stored: its text, or empty when the annotation carries
/// none. The frozen reading of an author stays the stored text.
fn author_text(author: Option<&ambre_core::Validated<ambre_core::DisplayName>>) -> &str {
    author.map_or("", ambre_core::Validated::as_str)
}

/// What `reader` reads a stored value as, or `None` when no reader of this
/// build resolves it.
fn reading(reader: &ProseState, stored: &Stored) -> Option<String> {
    if UNREAD.contains(&frozen_path(stored).as_str()) {
        return Some("read by no reader of this build".to_owned());
    }
    if let Some(block) = document::parse_body_key(&stored.root) {
        return match stored.key(0) {
            Some(mark) => mark_reading(reader, &block, mark.strip_prefix('@')?, stored),
            None => {
                let name = block_name(reader, &block);
                // A container keeps the body every block is given, and no
                // reader opens it.
                let tree = document::blocks(&reader.doc);
                if document::is_hidden(&tree, &block) {
                    return Some(format!(
                        "{name} hidden, so read by no reader until restored"
                    ));
                }
                let kind = document::block_type_of(&tree, &block)?;
                Some(match reader.text_of(&block_id(block)) {
                    Some(text) => format!("{name} reads {text:?}"),
                    None => format!("{name} is a {kind:?}, whose body no reader opens"),
                })
            }
        };
    }
    match document::Root::parse(&stored.root)? {
        document::Root::Meta => meta_reading(reader, stored),
        document::Root::Blocks => block_reading(reader, stored),
        document::Root::Annots => annotation_reading(reader, stored),
        document::Root::Styles => style_reading(reader, stored),
    }
}

/// The reading of one field of a style, through the sheet the cascade reads
/// (`PROSE-STYLE-080`).
fn style_reading(reader: &ProseState, stored: &Stored) -> Option<String> {
    use crate::logic::document::StyleKey;
    use crate::logic::document::sheet::read_sheet;
    let id = crate::message::StyleId::new(stored.key(0)?.to_owned());
    let sheet = read_sheet(&reader.doc, &reader.roots);
    let style = sheet.get(&id)?;
    let field = stored.key(1)?;
    let Some(key) = StyleKey::parse(field) else {
        return Some(format!("a style setting {:?}", style.paragraph));
    };
    Some(match key {
        StyleKey::Name => format!(
            "a style named {:?}",
            style.name.as_ref().map(|name| name.as_str())
        ),
        StyleKey::Kind => format!("a {:?} style", style.kind),
        StyleKey::BasedOn => format!(
            "a style based on {:?}",
            style.based_on.as_ref().map(|parent| parent.as_str())
        ),
        StyleKey::Overrides => format!("a style in the place of {:?}", style.overrides),
        StyleKey::Run => {
            let mark = stored.key(2)?;
            let value = style.marks.iter().find(|(key, _)| key.as_str() == mark);
            format!(
                "a style whose runs take {mark} {:?}",
                value.map(|(_, value)| value.as_str())
            )
        }
        StyleKey::Gone => format!("a {:?} style", style.life),
        StyleKey::Next => format!(
            "a style followed by {:?}",
            style.next.as_ref().map(|next| next.as_str())
        ),
        StyleKey::ListKind | StyleKey::ListOrder => {
            format!("a style numbered {:?}", style.numbering)
        }
    })
}

/// The reading of a document register, through the readers the layout and
/// the bands take.
fn meta_reading(reader: &ProseState, stored: &Stored) -> Option<String> {
    let document = &reader.doc;
    let roots = &reader.roots;
    let stored_key = stored.key(0)?;
    if ambre_core::schema::MetaKey::parse(stored_key)
        == Some(ambre_core::schema::MetaKey::SchemaVersion)
    {
        let LoroValue::I64(n) = stored.value else {
            return None;
        };
        let version =
            ambre_core::Version::<ambre_core::schema::Schema>::new(u32::try_from(n).ok()?);
        return Some(format!(
            "version {version}, {:?}",
            verdict(version, SCHEMA_VERSION)
        ));
    }
    let key = document::MetaKey::parse(stored_key)?;
    match key {
        document::MetaKey::Locale => Some(document::read_locale(document, roots).map_or_else(
            || "in no well-formed language".to_owned(),
            |tag| format!("in {:?}", tag.as_str()),
        )),
        document::MetaKey::UpdatedAt => {
            let date = crate::logic::document::band::civil_date(document::read_updated_at(
                document, roots,
            )?);
            Some(format!("last modified {date} UTC"))
        }
        document::MetaKey::Page => {
            let page = PageBox::from_mm(document::read_page_format(document, roots));
            let length = match document::PageKey::parse(stored.key(1)?)? {
                document::PageKey::WidthMm => page.page_width,
                document::PageKey::HeightMm => page.page_height,
                document::PageKey::MarginLeftMm => page.margin_left,
                document::PageKey::MarginTopMm => page.margin_top,
                document::PageKey::MarginRightMm => {
                    page.page_width - page.margin_left - page.content_width
                }
                document::PageKey::MarginBottomMm => {
                    page.page_height - page.margin_top - page.content_height
                }
                document::PageKey::Orientation => return None,
            };
            Some(format!("{} is {} px", stored.key(1)?, length.get()))
        }
        document::MetaKey::Defaults => {
            let defaults = document::read_defaults(document, roots);
            let style = EffectiveStyle::from_parts(
                &defaults,
                &ParagraphStyle::default(),
                ambre_core::Weight::Regular,
            );
            match document::DefaultsKey::parse(stored.key(1)?)? {
                document::DefaultsKey::FontFamily => {
                    Some(format!("body set in {:?}", style.font_family.label()))
                }
                document::DefaultsKey::FontSizePt => {
                    Some(format!("body set at {} px", style.font_size.get()))
                }
                document::DefaultsKey::LineHeight => {
                    Some(format!("body lines {:?}", style.line_height))
                }
                // Read through the cascade, so the reading names the face a
                // heading is set in, not the stored label alone.
                document::DefaultsKey::HeadingFontFamily => {
                    let heading = crate::logic::document::style::resolve(
                        &std::collections::BTreeMap::new(),
                        crate::logic::document::style::BlockContext {
                            block_type: crate::message::BlockType::Heading,
                            heading_level: Some(crate::message::HeadingLevel::H1),
                        },
                        &defaults,
                    );
                    Some(format!(
                        "headings set in {:?}",
                        heading.font_family.as_ref()?.label()
                    ))
                }
            }
        }
        document::MetaKey::DifferentFirstPage => Some(format!(
            "first page has its own bands {}",
            document::read_bands(document, roots)
                .different_first_page
                .has_own()
        )),
        document::MetaKey::Header
        | document::MetaKey::Footer
        | document::MetaKey::HeaderFirst
        | document::MetaKey::FooterFirst => {
            let bands = document::read_bands(document, roots);
            let (band, enabled) = match key {
                document::MetaKey::Header => (bands.header, Some(bands.header_enabled)),
                document::MetaKey::Footer => (bands.footer, Some(bands.footer_enabled)),
                document::MetaKey::HeaderFirst => (bands.header_first, None),
                _ => (bands.footer_first, None),
            };
            let key = key.as_str();
            match document::BandKey::parse(stored.key(1)?)? {
                document::BandKey::Enabled => Some(format!("{key} shown {}", enabled?.is_on())),
                document::BandKey::Block => Some(format!(
                    "{key} drawn from {}",
                    block_name(reader, &band.block?)
                )),
                document::BandKey::Align => Some(format!("{key} aligned {:?}", band.align)),
            }
        }
        _ => None,
    }
}

/// The reading of a value in one block's metadata, through the style the
/// layout measures the block with and the table the layout draws.
fn block_reading(reader: &ProseState, stored: &Stored) -> Option<String> {
    let document = &reader.doc;
    let roots = &reader.roots;
    let tree = document::blocks(document);
    let id = TreeID::try_from(stored.key(0)?).ok()?;
    let name = block_name(reader, &id);
    // A hidden block is skipped by every reader until an undo restores it.
    let field = document::NodeKey::parse(stored.key(1)?)?;
    if document::is_hidden(&tree, &id) && field != document::NodeKey::Hidden {
        return Some(format!(
            "{name} hidden, so read by no reader until restored"
        ));
    }
    let style = EffectiveStyle::resolve(
        &document::read_defaults(document, roots),
        &tree,
        &id,
        ambre_core::Weight::Regular,
    );
    let what = match field {
        document::NodeKey::Type => format!("is a {:?}", document::block_type_of(&tree, &id)?),
        document::NodeKey::Style => {
            format!("styled {:?}", document::style_of(&tree, &id)?.as_str())
        }
        document::NodeKey::Hidden => format!("hidden {}", document::is_hidden(&tree, &id)),
        document::NodeKey::Replaces => {
            format!("stands for {:?}", document::replaced(&tree, id))
        }
        document::NodeKey::Regrown => format!(
            "counted among the grown empty roots {}",
            document::grown_empty_roots(document, &tree).contains(&id)
        ),
        document::NodeKey::Band => format!("is a band {}", document::is_band(&tree, &id)),
        document::NodeKey::Note => format!("is a note {}", document::is_note(&tree, &id)),
        document::NodeKey::Align => format!("aligned {:?}", style.align),
        document::NodeKey::IndentFirst => {
            format!("first line indented {} px", style.indent_first.get())
        }
        document::NodeKey::IndentLeft => {
            format!("indented {} px on the left", style.indent_left.get())
        }
        document::NodeKey::IndentRight => {
            format!("indented {} px on the right", style.indent_right.get())
        }
        document::NodeKey::SpaceBefore => format!("{} px above", style.space_before.get()),
        document::NodeKey::SpaceAfter => format!("{} px below", style.space_after.get()),
        document::NodeKey::LineHeight => format!("lines {:?}", style.line_height),
        document::NodeKey::MarkLook => {
            let marks = document::read_mark_look(&tree, &id);
            let look: Vec<(&str, &str)> = marks
                .iter()
                .map(|(key, value)| (key.as_str(), value.as_str()))
                .collect();
            format!("its mark looks {look:?}")
        }
        document::NodeKey::KeepTogether => {
            format!("kept together {}", style.keep_together.as_bool())
        }
        document::NodeKey::KeepWithNext => {
            format!("kept with the next {}", style.keep_with_next.as_bool())
        }
        document::NodeKey::LoneLines => {
            format!("lets a line stand alone {}", style.lone_lines.as_bool())
        }
        document::NodeKey::CloseGap => {
            format!("closes to its own style {}", style.same_style_gap.as_bool())
        }
        document::NodeKey::ListMarker => format!(
            "its list marker is {:?}",
            document::read_paragraph_style(&tree, &id).list_marker
        ),
        document::NodeKey::DropCap
        | document::NodeKey::DropCapLines
        | document::NodeKey::DropCapFont
        | document::NodeKey::DropCapDistance => {
            format!("its drop cap is {:?}", document::read_drop_cap(&tree, &id))
        }
        document::NodeKey::Attrs => attribute_reading(reader, &id, stored)?,
        document::NodeKey::TabStops => {
            let key = stored.key(2)?;
            let stop = style
                .tab_stops
                .iter()
                .find(|stop| stop.key().to_string() == key)?;
            format!(
                "with a {:?} tab stop at {} pt, leader {:?}",
                stop.alignment,
                stop.position.get(),
                stop.leader
            )
        }
    };
    Some(format!("{name} {what}"))
}

/// The reading of one block attribute: a heading's level, a list's marker, a
/// table's grid, a cell's look.
fn attribute_reading(reader: &ProseState, id: &TreeID, stored: &Stored) -> Option<String> {
    let tree = document::blocks(&reader.doc);
    let cell = || cell_style(&tree, id);
    let picture = || crate::logic::document::picture::read_image(&tree, id);
    let edge = |pick: fn(&crate::logic::layout::run::CellBorderPx) -> f32| {
        cell().border.map_or(0.0, |border| pick(&border))
    };
    Some(match document::AttrKey::parse(stored.key(2)?)? {
        document::AttrKey::Level => format!("at level {}", document::heading_level_of(&tree, id)?),
        document::AttrKey::Lang => format!("in {:?}", reader.stored_lang(id)?.as_str()),
        document::AttrKey::Marker | document::AttrKey::Spelling | document::AttrKey::Ticked => {
            // The frozen reading prints the checkbox as its stored bool.
            match document::list_style_of(&tree, id)? {
                crate::message::ListStyle::Todo(mark) => {
                    format!("marked Todo({})", mark.is_done())
                }
                style => format!("marked {style:?}"),
            }
        }
        document::AttrKey::MaxLevel | document::AttrKey::Numbered => {
            let toc = reader.table_of_contents(&block_id(*id))?;
            format!(
                "lists headings to level {}, numbered {}",
                toc.max_level,
                toc.numbered.is_numbered()
            )
        }
        document::AttrKey::ColWidths => {
            let at = stored.at(3)?;
            let stored_widths = document::col_widths(&tree, id);
            let content = PageBox::from_mm(document::read_page_format(&reader.doc, &reader.roots))
                .content_width;
            let cols = Len::<ambre_bus::app::grid::Col>::of(stored_widths.len());
            let widths = column_widths(&stored_widths, cols, content);
            format!("column {} is {} px wide", at + 1, widths.get(at)?.get())
        }
        document::AttrKey::Merged => {
            let anchor = TreeID::try_from(stored.key(3)?).ok()?;
            let region = document::regions(&tree, id)
                .into_iter()
                .find(|region| region.anchor == anchor)?;
            match document::RegionKey::parse(stored.key(4)?)? {
                document::RegionKey::Extent => format!(
                    "merges {} through {}",
                    block_name(reader, &region.anchor),
                    block_name(reader, &region.extent)
                ),
                document::RegionKey::Stamp => format!("merge stamped {}", region.stamp),
            }
        }
        document::AttrKey::TablePlace => {
            format!("placed {:?}", document::table_place(&tree, id))
        }
        document::AttrKey::HeaderRows => {
            format!(
                "repeats {} header rows",
                document::header_rows(&tree, id).get()
            )
        }
        document::AttrKey::CellBg => format!("filled {}", colour(cell().fill?)),
        document::AttrKey::EdgePenTop
        | document::AttrKey::EdgePenBottom
        | document::AttrKey::EdgePenLeft
        | document::AttrKey::EdgePenRight => {
            let side = document::Side::ALL
                .into_iter()
                .find(|side| side.pen_key().as_str() == stored.key(2).unwrap_or_default())?;
            match side.of(&document::cell_edges(&tree, id)) {
                Some(e) => format!(
                    "{side:?} edge {} pt {:?} {}",
                    e.width.get(),
                    e.line,
                    colour(e.colour.to_rgba(ambre_core::Alpha::OPAQUE))
                ),
                None => format!("no {side:?} edge"),
            }
        }
        document::AttrKey::EdgeTop => format!("top edge {} px", edge(|b| b.top.get())),
        document::AttrKey::EdgeBottom => format!("bottom edge {} px", edge(|b| b.bottom.get())),
        document::AttrKey::EdgeLeft => format!("left edge {} px", edge(|b| b.left.get())),
        document::AttrKey::EdgeRight => format!("right edge {} px", edge(|b| b.right.get())),
        document::AttrKey::EdgeColor => format!("edged {}", colour(cell().border?.color?)),
        document::AttrKey::Padding => format!("padded {} px", cell().padding.get()),
        document::AttrKey::VAlign => format!("set {:?}", cell().valign),
        document::AttrKey::RowWhole => format!(
            "moves whole {}",
            ambre_core::Flag::as_bool(crate::logic::layout::pass::row_whole(&tree, id))
        ),
        document::AttrKey::RowHeight => format!(
            "at least {} pt high",
            crate::logic::layout::pass::row_min_height(&tree, id)?.get()
        ),
        document::AttrKey::ImageWidth => format!("{} px wide", picture()?.size.width.get()),
        document::AttrKey::ImageHeight => format!("{} px high", picture()?.size.height.get()),
        document::AttrKey::ImageAlt => format!("described {:?}", picture()?.alt.as_str()),
        document::AttrKey::ImageCaption => format!("captioned {:?}", picture()?.caption.as_str()),
        document::AttrKey::ImageAlign => format!("placed {:?}", picture()?.align),
        document::AttrKey::ImageWrap => format!("wrapped {:?}", picture()?.wrap),
        document::AttrKey::ImageDistance => {
            format!("{} pt from its text", picture()?.distance.get())
        }
        key @ (document::AttrKey::Sheet
        | document::AttrKey::MarginTop
        | document::AttrKey::MarginBottom
        | document::AttrKey::MarginLeft
        | document::AttrKey::MarginRight
        | document::AttrKey::OwnBands
        | document::AttrKey::OwnFirstPage
        | document::AttrKey::NumStart
        | document::AttrKey::Header
        | document::AttrKey::Footer
        | document::AttrKey::HeaderFirst
        | document::AttrKey::FooterFirst) => section_reading(reader, id, key, stored)?,
        document::AttrKey::ContentHash => match picture()?.address {
            Some(address) => format!("shows the picture at {}", address.as_str()),
            None => "shows no picture".to_owned(),
        },
    })
}

/// The reading of one setting of a section break, through the part it opens.
fn section_reading(
    reader: &ProseState,
    id: &TreeID,
    key: document::AttrKey,
    stored: &Stored,
) -> Option<String> {
    let part = reader
        .sections()
        .into_iter()
        .find(|part| part.opened_by == Some(*id))?;
    let bands = part.bands;
    let (band, enabled) = match key {
        document::AttrKey::Sheet => {
            return Some(format!(
                "a part on a sheet of {} by {} mm",
                part.page.width.get(),
                part.page.height.get()
            ));
        }
        document::AttrKey::MarginTop => {
            return Some(format!("{} mm above", part.page.margin_top.get()));
        }
        document::AttrKey::MarginBottom => {
            return Some(format!("{} mm below", part.page.margin_bottom.get()));
        }
        document::AttrKey::MarginLeft => {
            return Some(format!("{} mm on the left", part.page.margin_left.get()));
        }
        document::AttrKey::MarginRight => {
            return Some(format!("{} mm on the right", part.page.margin_right.get()));
        }
        document::AttrKey::OwnBands => return Some(format!("bands {:?}", part.source)),
        document::AttrKey::OwnFirstPage => {
            return Some(format!("first page {:?}", bands.different_first_page));
        }
        document::AttrKey::NumStart => return Some(format!("numbered {:?}", part.numbers)),
        document::AttrKey::Header => (bands.header, Some(bands.header_enabled)),
        document::AttrKey::Footer => (bands.footer, Some(bands.footer_enabled)),
        document::AttrKey::HeaderFirst => (bands.header_first, None),
        document::AttrKey::FooterFirst => (bands.footer_first, None),
        _ => return None,
    };
    let name = key.as_str();
    Some(match document::BandKey::parse(stored.key(3)?)? {
        document::BandKey::Enabled => format!("{name} shown {}", enabled?.is_on()),
        document::BandKey::Block => {
            format!("{name} drawn from {}", block_name(reader, &band.block?))
        }
        document::BandKey::Align => format!("{name} aligned {:?}", band.align),
    })
}

/// The reading of one annotation field, through the thread, the note or the
/// suggestion the view lists.
fn annotation_reading(reader: &ProseState, stored: &Stored) -> Option<String> {
    let id = Uuid::parse_str(stored.key(0)?).ok()?;
    let field = document::AnnotKey::parse(stored.key(1)?)?;
    if let Some(thread) = reader
        .comments()
        .into_iter()
        .find(|t| t.comment_id.uuid() == id)
    {
        let anchor = thread.anchor_block.map(crate::logic::outcome::tree_id);
        return Some(match field {
            document::AnnotKey::Kind => "a comment thread".to_owned(),
            document::AnnotKey::AnchorBlock => format!("on {}", block_name(reader, &anchor?)),
            document::AnnotKey::AnchorStart => {
                format!("from character {}", thread.anchor_start.get())
            }
            document::AnnotKey::AnchorEnd => format!("to character {}", thread.anchor_end.get()),
            document::AnnotKey::Resolved => format!("resolved {}", thread.resolved.is_resolved()),
            document::AnnotKey::Replies => {
                let at = stored.at(2)?;
                let reply = thread.replies.get(at)?;
                let what = match document::ReplyKey::parse(stored.key(3)?)? {
                    document::ReplyKey::Id => format!("is {}", reply.reply_id.to_hyphenated()),
                    document::ReplyKey::Author => {
                        format!("by {:?}", author_text(reply.author.as_ref()))
                    }
                    document::ReplyKey::User => format!("by user {}", reply.user_id),
                    document::ReplyKey::Created => format!("at {} ms", reply.created_at.get()),
                    document::ReplyKey::Edited => {
                        format!("corrected at {} ms", reply.edited_at?.get())
                    }
                    document::ReplyKey::Text => format!("reads {:?}", reply.text),
                };
                format!("reply {} {what}", at + 1)
            }
            _ => return None,
        });
    }
    if let Some(note) = reader
        .footnotes()
        .into_iter()
        .find(|n| n.footnote_id.uuid() == id)
    {
        return Some(match field {
            document::AnnotKey::Kind => format!(
                "footnote {:?}",
                note.ordinal.map(Ordinal::<FootnoteCall>::get)
            ),
            document::AnnotKey::NoteBlock => format!("note reads {:?}", note.text),
            _ => return None,
        });
    }
    let suggestion = reader
        .suggestions()
        .into_iter()
        .find(|s| s.suggestion_id.uuid() == id)?;
    Some(match field {
        document::AnnotKey::Kind => format!("a suggested {:?}", suggestion.change()),
        document::AnnotKey::Author => {
            format!("suggested by {:?}", author_text(suggestion.author.as_ref()))
        }
        document::AnnotKey::User => format!("suggested by user {}", suggestion.user_id),
        document::AnnotKey::NoteBlock => {
            let span = suggestion.spans.first()?;
            format!(
                "first span on {}",
                block_name(reader, &crate::logic::outcome::tree_id(span.block_id))
            )
        }
        _ => return None,
    })
}

/// What a formatting mark makes of the run it lies on, read from the run the
/// cascade resolved.
fn formatting(style: &ResolvedStyle, mark: &str) -> Option<String> {
    let ResolvedStyle {
        bold,
        italic,
        underline,
        strikethrough,
        script,
        code_inline,
        color,
        background,
        font_size,
        font_family,
        link,
    } = style;
    // The reading prints each flag as the bool it stores.
    Some(match mark {
        "b" => format!("bold {}", bold.as_bool()),
        "i" => format!("italic {}", italic.as_bool()),
        "u" => format!("underlined {}", underline.as_bool()),
        "s" => format!("struck {}", strikethrough.as_bool()),
        "sup" => format!("raised {}", *script == Script::Raised),
        "sub" => format!("lowered {}", *script == Script::Lowered),
        "c" => format!("inline code {}", code_inline.as_bool()),
        "fg" => format!("ink {}", colour((*color)?)),
        "bg" => format!("highlight {}", colour((*background)?)),
        "fs" => format!("{font_size} pt"),
        "ff" => format!("set in {:?}", font_family.as_ref()?.label()),
        "a" => format!("links to {:?}", link.as_ref()?.as_str()),
        _ => return None,
    })
}

/// The reading of one mark, from where it starts.
fn mark_reading(
    reader: &ProseState,
    block: &TreeID,
    mark: &str,
    stored: &Stored,
) -> Option<String> {
    let name = block_name(reader, block);
    let at = stored.offset;
    let what = if mark.starts_with("f:") {
        let pages = reader
            .full_layout()
            .map_or(Len::<crate::message::Page>::ONE, |layout| layout.page_count);
        format!(
            "band shows {:?} on page 1",
            crate::logic::document::band::resolve(
                &reader.doc,
                &reader.roots,
                &crate::logic::layout::ref_texts::RefTexts::default(),
                block,
                crate::logic::document::band::BandPage {
                    page: ambre_core::Rank::<crate::message::Page>::FIRST.next(),
                    count: pages,
                    name: reader.document_name.as_ref(),
                }
            )
            .text
        )
    } else if let Some(root) =
        MarkRoot::parse(mark).filter(|root| *root == MarkRoot::Caps || root.turns_off().is_some())
    {
        // The layout reads these: capitals drawn over the text as typed
        // (`PROSE-IO-164`), and the marks that turn off what a style gives
        // (`PROSE-FEAT-544`).
        let text = crate::logic::document::get_block_text(&reader.doc, block);
        let sheet = crate::logic::document::sheet::read_sheet(&reader.doc, &reader.roots);
        let (_, spans) = crate::logic::layout::marked::marked_text(&text, &sheet, None, &|_| None);
        let any = |read: &dyn Fn(&crate::logic::layout::marked::MarkedSpan) -> bool| {
            spans.iter().any(read)
        };
        match root {
            MarkRoot::Regular => {
                let regular = Some(ambre_core::Weight::Regular);
                format!("set regular {}", any(&|span| span.bold == regular))
            }
            MarkRoot::Upright => {
                let upright = Some(ambre_core::Slant::Upright);
                format!("set upright {}", any(&|span| span.italic == upright))
            }
            MarkRoot::NoUnderline => {
                let plain = Some(ambre_core::Underline::Plain);
                format!(
                    "drawn with no underline {}",
                    any(&|span| span.underline == plain)
                )
            }
            MarkRoot::NoStrike => {
                let plain = Some(ambre_core::Strikethrough::Plain);
                format!("drawn with no strike {}", any(&|span| span.strike == plain))
            }
            _ => {
                let capitals = ambre_core::Casing::Capitals;
                format!("drawn in capitals {}", any(&|span| span.casing == capitals))
            }
        }
    } else if mark == crate::logic::document::mark::MarkRoot::CharStyle.as_str() {
        // The run takes the marks of the character style its value names.
        let sheet = crate::logic::document::sheet::read_sheet(&reader.doc, &reader.roots);
        let id = crate::message::StyleId::new(stored.string()?.to_owned());
        format!(
            "styled by {:?}, which gives {} marks",
            id.as_str(),
            sheet.marks_of(&id).len()
        )
    } else if mark == crate::logic::document::mark::MarkRoot::Footnote.as_str() {
        let id = ambre_core::Id::<ambre_core::id::Footnote>::parse_str(stored.string()?).ok();
        match reader
            .footnotes()
            .into_iter()
            .find(|n| Some(n.footnote_id) == id)
        {
            Some(note) => format!(
                "calls note {:?}",
                note.ordinal.map(Ordinal::<FootnoteCall>::get)
            ),
            None => "calls no note".to_owned(),
        }
    } else if mark == crate::logic::document::mark::MarkRoot::CrossRef.as_str() {
        let resolved = crate::logic::document::xref::resolve_all(
            &reader.doc,
            &reader.roots,
            reader.full_layout(),
        );
        match resolved.into_iter().find(|r| {
            crate::logic::outcome::tree_id(r.block_id) == *block
                && r.offset == Pos::<DocChar>::new(at)
        }) {
            Some(found) => format!(
                "refers to {} showing {:?}",
                match found.target {
                    crate::message::CrossRefTarget::Block(block) => {
                        block_name(reader, &crate::logic::outcome::tree_id(block))
                    }
                    crate::message::CrossRefTarget::Note(_) => "a note".to_owned(),
                },
                found.shown
            ),
            None => "refers to nothing".to_owned(),
        }
    } else if let Some(thread) = mark.strip_prefix("cm:") {
        let id = ambre_core::Id::<ambre_core::id::Comment>::parse_str(thread).ok();
        match reader
            .comments()
            .into_iter()
            .find(|t| Some(t.comment_id) == id)
        {
            Some(thread) => format!(
                "anchors a thread over characters {}..{}",
                thread.anchor_start.get(),
                thread.anchor_end.get()
            ),
            None => "anchors no thread".to_owned(),
        }
    } else if let Some((kind, id)) = crate::logic::document::suggest::of_key(mark) {
        match reader
            .suggestions()
            .into_iter()
            .find(|s| s.suggestion_id == id)
        {
            Some(found) => format!(
                "suggests {kind:?} by {:?}",
                author_text(found.author.as_ref())
            ),
            None => "suggests nothing".to_owned(),
        }
    } else if matches!(mark, "cm" | "si" | "sd") {
        // The bare root carries no thread: a reader keys its anchors by one.
        "anchors nothing".to_owned()
    } else {
        let runs = reader.resolved_runs(&block_id(*block));
        let mut start = 0_u32;
        let mut covering = None;
        for (text, style) in &runs {
            let end = start.saturating_add(u32::try_from(text.chars().count()).unwrap_or(0));
            if (start..end).contains(&at) {
                covering = Some(style);
                break;
            }
            start = end;
        }
        formatting(covering?, mark)?
    };
    Some(format!("{name} from character {at}: {what}"))
}

/// A document opened from `state`'s snapshot, through the full-state read
/// every reload takes, and laid out once as the view would.
fn reopened(state: &ProseState) -> ProseState {
    let mut reader =
        ProseState::with_peer(ambre_core::PeerId::new(2)).expect("a document is built");
    // The reader knows the writer's peer as its user, as the Logic thread
    // does for each signed delta it accepts (`AUTHOR-039`).
    let nonce = ambre_core::FixedBytes::<ambre_core::SessionNonce>::from_array([0; 16]);
    reader.admit_signer(state.peer, state.my_user_id, nonce);
    reader
        .import_snapshot(&state.export_snapshot())
        .expect("a document this build wrote reopens");
    reader.paginate(&[]);
    reader
}

/// A document's readings, as one reader reads them.
#[derive(Default)]
struct Readings {
    /// The lines the freeze holds.
    lines: BTreeSet<String>,
    /// The stored values no reading resolved.
    unread: Vec<String>,
    /// The roots and the keys above a resolved value, which the coverage
    /// assertion answers from.
    keys: BTreeSet<String>,
}

/// The readings of a document as `reader` reads it.
fn readings_of(state: &ProseState, reader: &ProseState) -> Readings {
    let mut readings = Readings::default();
    for stored in stored_values(state) {
        let path = frozen_path(&stored);
        let value = stored_text(&stored.value);
        match reading(reader, &stored) {
            Some(read) => {
                readings.lines.insert(format!("{path} = {value} => {read}"));
                readings.keys.extend(
                    path.split('/')
                        .map(|segment| segment.trim_start_matches('@').to_owned()),
                );
            }
            None => readings.unread.push(format!("{path} = {value}")),
        }
    }
    readings
}

fn render(lines: &BTreeSet<String>) -> String {
    lines.iter().map(|line| format!("{line}\n")).collect()
}

#[test]
fn the_reading_a_build_makes_is_the_reading_frozen_for_its_version() {
    let state = document_of_every_key();
    let written = render(&readings_of(&state, &reopened(&state)).lines);
    let Some(frozen) = section_of(FROZEN, SCHEMA_VERSION) else {
        panic!(
            "`schema/readings.txt` carries no `== v{SCHEMA_VERSION}` section. \
             The version rose without a freeze; add the section below:\n{written}"
        );
    };
    assert_eq!(
        written, frozen,
        "what this build stores or reads is not what was frozen for \
         SCHEMA_VERSION {SCHEMA_VERSION}. A value moved its unit or its \
         meaning, and every document written before reads wrong. Raise \
         SCHEMA_VERSION and freeze the new reading as its own section \
         (`SCHEMA-017`)."
    );
}

#[test]
fn every_stored_value_has_a_reading() {
    let state = document_of_every_key();
    let unread = readings_of(&state, &reopened(&state)).unread;
    assert!(
        unread.is_empty(),
        "no reader of this build resolves these stored values, so the freeze \
         holds nothing of what they mean. Write their reading in \
         `schema_reading_tests.rs`, or name them in `UNREAD`:\n{}",
        unread.join("\n")
    );
}

#[test]
fn every_declared_key_has_a_reading() {
    let state = document_of_every_key();
    let keys = readings_of(&state, &reopened(&state)).keys;
    let mut declared = declared_keys();
    declared.extend(declared_mark_roots());
    for key in declared {
        let reached = keys.contains(&key)
            || keys
                .iter()
                .any(|seen| seen.split(':').next() == Some(key.as_str()));
        assert!(
            reached,
            "`{key}` is declared as a schema key and no reading carries it"
        );
    }
}

#[test]
fn a_stored_value_moving_moves_the_reading() {
    let state = document_of_every_key();
    let before = readings_of(&state, &reopened(&state)).lines;
    // The same indent written in pixels: the key and the type stay, so only
    // the value column can show it.
    let mut moved = document_of_every_key();
    let root = moved.root_blocks()[0];
    moved.handle_command(crate::message::ProseCommand::SetParagraphStyle {
        block_id: root,
        style: ParagraphStyle {
            indent_left: Some(PrintLength::<Pt>::new(2.0 * 96.0 / 72.0)),
            ..ParagraphStyle::default()
        },
    });
    let after = readings_of(&moved, &reopened(&moved)).lines;
    assert_ne!(render(&before), render(&after));
}

#[test]
fn a_reader_moving_moves_the_reading() {
    let state = document_of_every_key();
    let before = readings_of(&state, &reopened(&state)).lines;
    // A reader that takes the stored page as inches rather than millimetres.
    // The stored bytes are the same; only what this build makes of them moved.
    // The page box is read from the document, so the reader is moved by
    // rewriting what it reads, on the reader's copy alone.
    let misread = reopened(&state);
    let page = document::map_read(&document::meta(&misread.doc), document::MetaKey::Page)
        .map(document::Fields::new)
        .expect("the document carries a page");
    page.insert(document::PageKey::WidthMm, 210.0 * 25.4)
        .expect("the register takes a value");
    misread.doc.commit();
    let after = readings_of(&state, &misread).lines;
    assert_ne!(
        render(&before),
        render(&after),
        "a reader moving its unit has to move the reading, or the freeze \
         holds only the bytes"
    );
}
