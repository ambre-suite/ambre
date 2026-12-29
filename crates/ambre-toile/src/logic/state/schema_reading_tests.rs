//! The schema reading belt: what each stored value means, frozen per
//! `SCHEMA_VERSION` (`SCHEMA-017`).
//!
//! The shape belt freezes the keys and the types. A position stored in world
//! units and read in screen pixels keeps both, so the shape stays green while
//! every older board is drawn wrong. This belt freezes the other half: one line
//! per stored value, carrying the value as stored and what this build reads it
//! as.
//!
//! **Two columns, two drifts.** A line reads `path = stored => reading`. A
//! second board that opened the first one's snapshot takes the reading,
//! through the readers the view uses. A reader that moves its
//! unit moves the reading. A writer and a reader that move together leave the
//! reading alone and move the stored value. Either way the frozen text turns
//! red under an unchanged `SCHEMA_VERSION`.
//!
//! **Absolute units.** A reading names its unit: a length in world px, an
//! angle in degrees, a duration in ms, a colour as `#rrggbbaa`. A position in
//! a list is one-based.
//!
//! **What no reader reads.** A few registers are written and read by nothing
//! in this build. [`UNREAD`] names them, and their line says so. A reader
//! landing for one of them moves its line, which is the review it is owed.
//!
//! **What holds the freeze honest.** A stored value with no reading fails
//! [`every_stored_value_has_a_reading`], and a declared key the scenario does
//! not reach fails [`every_declared_key_has_a_reading`]. The scenario is the
//! shape belt's, so the two belts read the same board. Its values are frozen
//! here, so a command added to it lands with a raised version, like a new key.

use ambre_core::Rgba;
use ambre_core::crdt::CrdtName;
use std::collections::BTreeSet;

use ambre_core::schema::verdict;
use kurbo::ParamCurve;
use loro::LoroValue;

use crate::message::Body;

use super::schema_shape::{
    ANY, KEY_SOURCES, board_of_every_key, declared_keys, id_segment, keys_are_schema_words,
    marks_of, schema_names, section_of,
};
use super::{
    BoardKey, ConfigKey, ConnectorKey, ElementKey, MediaKey, MessageKey, Root, ThreadKey,
    ToileState,
};
use crate::logic::autolayout::AutoLayout;
use crate::logic::command::{CommentAnchor, DisplayGeom};
use crate::logic::document::body_marks::MarkKey;
use crate::logic::document::layout_keys::LayoutKey;
use crate::logic::document::schema::SCHEMA_VERSION;
use crate::logic::document::style_keys::StyleKey;
use crate::logic::document::values::{ElementStyle, FontSpec, LinkTarget, NodeId, Shadow};
use ambre_core::Flag as _;
use ambre_core::id::{Connector, Element, Frame, Id, Thread};

/// The frozen readings, one section per `SCHEMA_VERSION`.
const FROZEN: &str = include_str!("../../../schema/readings.txt");

/// The stored paths no reader of this build reads. Each is written, kept and
/// merged, and nothing draws or plays it yet.
const UNREAD: [&str; 7] = [
    "board/bg_color",
    "board/grid_snap",
    "presentation_config/autoplay",
    "presentation_config/loop",
    "media/*/h",
    "media/*/mime",
    "media/*/w",
];

/// One segment below a root: a map key, or a position in a list.
#[derive(Clone)]
enum Segment {
    Key(String),
    At(usize),
}

/// One stored value: the root it sits under, the segments down to it, and the
/// value.
struct Stored {
    root: String,
    segments: Vec<Segment>,
    value: LoroValue,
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

    /// The stored string, for a register that holds an id.
    fn string(&self) -> Option<&str> {
        match &self.value {
            LoroValue::String(text) => Some(text),
            _ => None,
        }
    }
}

/// Every stored value of a board, maps walked to their leaves and lists read
/// item by item.
fn stored_values(value: &LoroValue) -> Vec<Stored> {
    let mut found = Vec::new();
    let LoroValue::Map(roots) = value else {
        return found;
    };
    for (root, value) in roots.iter() {
        walk(root, Vec::new(), value, &mut found);
    }
    found
}

/// The marks laid over the bodies, each stored under the body it is on.
fn stored_marks(state: &ToileState) -> Vec<Stored> {
    let mut found = Vec::new();
    for id in state.debug_viewport().nodes.iter().filter_map(|n| match n {
        crate::logic::command::DisplayNode::Element(e) => Some(&e.id),
        crate::logic::command::DisplayNode::Connector(_) => None,
    }) {
        let Some(text) = state
            .element_map(id)
            .and_then(|em| super::codec::body_text_or_seed(&em))
        else {
            continue;
        };
        for (key, value) in marks_of(&text) {
            let segments = [id.as_str(), ElementKey::Body.as_str(), &format!("@{key}")]
                .map(|key| Segment::Key(key.to_owned()))
                .to_vec();
            found.push(Stored {
                root: Root::Elements.as_str().to_owned(),
                segments,
                value,
            });
        }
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
        LoroValue::Map(entries) => {
            for (key, child) in entries.iter() {
                walk(root, below(Segment::Key(key.clone())), child, found);
            }
        }
        LoroValue::List(items) => {
            for (at, item) in items.iter().enumerate() {
                walk(root, below(Segment::At(at)), item, found);
            }
        }
        _ => found.push(Stored {
            root: root.to_owned(),
            segments,
            value: value.clone(),
        }),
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
        other => format!("{other:?}"),
    }
}

/// The path a value is frozen under, as in the shape. An id key and a list
/// position collapse to [`ANY`]; the reading names the entry.
fn frozen_path(stored: &Stored) -> String {
    let mut path = stored.root.clone();
    let mut schema_words = keys_are_schema_words(&stored.root);
    for segment in &stored.segments {
        let word = match segment {
            Segment::Key(key) if schema_words && !key.contains('/') => key.clone(),
            Segment::Key(key) => id_segment(key),
            _ => ANY.to_owned(),
        };
        path.push('/');
        path.push_str(&word);
        schema_words = true;
    }
    path
}

/// A packed `0xRRGGBBAA` colour.
fn colour(rgba: Rgba) -> String {
    rgba.to_string()
}

/// A colour that may be absent, which the painter reads as none.
fn maybe_colour(rgba: Option<Rgba>) -> String {
    rgba.map_or_else(|| "none".to_owned(), colour)
}

/// What the style register of a board older than version 5 holds. A field
/// stored beside it hides that part of it on the board.
fn register_reading(stored: &Stored) -> Option<String> {
    match &stored.value {
        LoroValue::Binary(bytes) => Some(format!(
            "the base: {}",
            style_reading(&ElementStyle::try_from_bytes(bytes)?)
        )),
        _ => None,
    }
}

/// What one stored field of a style sets, in its unit.
fn field_reading(style: &ElementStyle, key: StyleKey) -> Option<String> {
    let font = &style.font;
    Some(match key {
        StyleKey::Fill => format!("fill {}", maybe_colour(style.fill)),
        StyleKey::Stroke => format!("stroke {}", maybe_colour(style.stroke)),
        StyleKey::StrokeWidth => format!("stroke {} px", style.stroke_w.get()),
        StyleKey::Opacity => format!("opacity {}", style.opacity),
        StyleKey::Corner => format!("corner {} px", style.corner.get()),
        StyleKey::Family => format!("font {:?}", font.family.as_ref()?.label()),
        StyleKey::Size => format!("{} pt", f32::from(font.size)),
        StyleKey::Weight => format!("weight {}", font.weight),
        StyleKey::Italic => format!("{:?}", font.italic),
        StyleKey::Underline => format!("{:?}", font.underline),
        StyleKey::Strike => format!("{:?}", font.strikethrough),
        StyleKey::Shadow => {
            let Shadow {
                color,
                dx,
                dy,
                blur,
            } = style.shadow?;
            format!(
                "shadow {} at ({dx}, {dy}) px, blur {blur} px",
                colour(color)
            )
        }
        StyleKey::Ink => format!("ink {}", maybe_colour(style.text_color)),
        StyleKey::Align => format!("aligned {:?}", style.align?),
        StyleKey::Place => format!("text at the {:?}", style.place?),
    })
}

/// What a decoded style sets, field by field, each in its unit.
///
/// The records are destructured whole: a field added to one fails to compile
/// here until its reading is written.
fn style_reading(style: &ElementStyle) -> String {
    let ElementStyle {
        fill,
        stroke,
        stroke_w,
        opacity,
        corner,
        font,
        shadow,
        text_color,
        align,
        place,
    } = style;
    let FontSpec {
        family,
        size,
        weight,
        italic,
        underline,
        strikethrough,
    } = font;
    // The stored points, zero for an automatic size.
    let size = f32::from(*size);
    let mut parts = vec![
        format!("fill {}", maybe_colour(*fill)),
        format!("stroke {} {} px", maybe_colour(*stroke), stroke_w.get()),
        format!("opacity {opacity}"),
        format!("corner {} px", corner.get()),
        // A style that names no family reads apart from one that names Sans.
        match family {
            Some(family) => format!("font {:?} {size} pt weight {weight}", family.label()),
            None => format!("font default {size} pt weight {weight}"),
        },
    ];
    for (set, name) in [
        (italic.as_bool(), "italic"),
        (underline.as_bool(), "underlined"),
        (strikethrough.as_bool(), "struck"),
    ] {
        if set {
            parts.push(name.to_owned());
        }
    }
    if let Some(Shadow {
        color,
        dx,
        dy,
        blur,
    }) = shadow
    {
        parts.push(format!(
            "shadow {} offset ({}, {}) px blur {} px",
            colour(*color),
            dx.get(),
            dy.get(),
            blur.get()
        ));
    }
    parts.push(format!("ink {}", maybe_colour(*text_color)));
    if let Some(align) = align {
        parts.push(format!("aligned {align:?}"));
    }
    if let Some(place) = place {
        parts.push(format!("text at the {place:?}"));
    }
    parts.join(", ")
}

/// Where a link leads.
fn link_reading(link: &LinkTarget) -> String {
    match link {
        LinkTarget::Url(url) => format!("links to {:?}", url.as_str()),
        LinkTarget::Frame(frame) => format!("links to frame {}", frame.as_str()),
        LinkTarget::Document {
            document_id,
            doc_type,
        } => format!("links to {doc_type} document {document_id}"),
    }
}

/// What one stored field of a layout rule sets, in its unit.
fn layout_reading(rule: &AutoLayout, key: LayoutKey) -> String {
    match key {
        LayoutKey::Direction => format!("flows {:?}", rule.direction),
        LayoutKey::Gap => format!("gap {} px", rule.gap.get()),
        LayoutKey::Padding => {
            let pad = rule.padding;
            let sides = [pad.top, pad.right, pad.bottom, pad.left].map(|side| side.get());
            format!("padding {sides:?} px")
        }
        LayoutKey::Align => format!("aligned {:?}", rule.align),
        LayoutKey::Cross => format!("across at the {:?}", rule.cross),
        LayoutKey::Sizing => format!("sized {:?}", rule.sizing),
    }
}

/// One-based place of `item` in `list`.
fn place<T: PartialEq>(list: &[T], item: &T) -> Option<usize> {
    list.iter().position(|at| at == item).map(|at| at + 1)
}

/// What `reader` reads a stored value as, or `None` when no reader of this
/// build resolves it.
fn reading(reader: &ToileState, stored: &Stored) -> Option<String> {
    if UNREAD.contains(&frozen_path(stored).as_str()) {
        return Some("read by no reader of this build".to_owned());
    }
    match Root::parse(&stored.root)? {
        Root::Meta if stored.key(0)? == ambre_core::schema::MetaKey::SchemaVersion.as_str() => {
            let LoroValue::I64(n) = stored.value else {
                return None;
            };
            let version =
                ambre_core::Version::<ambre_core::schema::Schema>::new(u32::try_from(n).ok()?);
            Some(format!(
                "version {version}, {:?}",
                verdict(version, SCHEMA_VERSION)
            ))
        }
        Root::Meta if stored.key(0)? == ambre_core::schema::MetaKey::Locale.as_str() => {
            let LoroValue::String(tag) = &stored.value else {
                return None;
            };
            let locale = ambre_client_core::DocumentLocale::from_register(Some(tag.as_str()));
            Some(format!("in {:?}", locale.as_str()?))
        }
        Root::Board if BoardKey::parse(stored.key(0)?) == Some(BoardKey::GridSize) => {
            Some(format!(
                "grid unit {} world px",
                reader.debug_viewport().grid_unit.get()
            ))
        }
        Root::PresentationConfig
            if ConfigKey::parse(stored.key(0)?) == Some(ConfigKey::TransitionMs) =>
        {
            Some(format!(
                "slides change over {} ms",
                reader.transition_length().get()
            ))
        }
        Root::PresentationOrder => {
            let frame = Id::<Frame>::from_text(stored.string()?.to_owned());
            Some(format!("slide {}", place(&reader.slide_order(), &frame)?))
        }
        Root::Layers => {
            let node = NodeId::decode(stored.string()?)?;
            Some(format!(
                "painted {} of {}",
                place(reader.layer_order(), &node)?,
                reader.layer_order().len()
            ))
        }
        Root::Elements => element_reading(reader, stored),
        Root::Connectors => connector_reading(reader, stored),
        Root::Comments => comment_reading(reader, stored),
        Root::Reactions => {
            let (target, _user) = stored.key(0)?.split_once('/')?;
            let counts = reader.reaction_counts(&Id::<Element>::from_text(target.to_owned()));
            let emoji: Vec<(&str, u32)> = counts
                .emoji
                .iter()
                .map(|(emoji, count)| (emoji.as_str(), count.get()))
                .collect();
            Some(format!(
                "counts {emoji:?}, {} votes summing {}",
                counts.vote_count, counts.vote_total
            ))
        }
        Root::Media if MediaKey::parse(stored.key(1)?) == Some(MediaKey::Thumb) => {
            let size = reader
                .decoded_thumbnail(
                    &ambre_core::Validated::<ambre_core::ContentHash>::parse(stored.key(0)?)
                        .ok()?,
                )?
                .size;
            Some(format!("thumbnail {}x{} px", size.width, size.height))
        }
        _ => None,
    }
}

/// The reading of a value under one element, through the element the display
/// paints and the frame readers.
fn element_reading(reader: &ToileState, stored: &Stored) -> Option<String> {
    let id = Id::<Element>::from_text(stored.key(0)?.to_owned());
    let shown = reader.display_element(&id)?;
    if let Some(key) = StyleKey::parse(stored.key(1)?) {
        return field_reading(&shown.style, key);
    }
    if let Some(key) = LayoutKey::parse(stored.key(1)?) {
        let rule = reader.auto_layout(&reader.frame(&id)?)?;
        return Some(layout_reading(&rule, key));
    }
    if matches!(shown.geom, DisplayGeom::Chart(_)) {
        let keys: Vec<&str> = stored
            .segments
            .iter()
            .skip(1)
            .filter_map(|segment| match segment {
                Segment::Key(key) => Some(key.as_str()),
                Segment::At(_) => None,
            })
            .collect();
        let read = super::schema_chart::chart_reading(reader, &id, &keys, &stored.value);
        if read.is_some() {
            return read;
        }
    }
    let field = ElementKey::parse(stored.key(1)?)?;
    let bounds = shown.bounds;
    match (field, &shown.geom) {
        (ElementKey::Type | ElementKey::Shape, _) => Some(format!("kind {:?}", shown.kind)),
        (ElementKey::X, _) => Some(format!("left edge at {} px", bounds.x0)),
        (ElementKey::Y, _) => Some(format!("top edge at {} px", bounds.y0)),
        (ElementKey::W, _) => Some(format!("{} px wide", bounds.width())),
        (ElementKey::H, _) => Some(format!("{} px tall", bounds.height())),
        (ElementKey::Rot, _) => {
            let [a, b, ..] = shown.transform.as_coeffs();
            Some(format!("turned {} degrees", b.atan2(a).to_degrees()))
        }
        (ElementKey::Style, _) => Some(register_reading(stored)?),
        (ElementKey::Link, _) => Some(link_reading(shown.link.as_ref()?)),
        (ElementKey::Locked, _) => Some(
            if shown.locked == crate::message::LockState::Locked {
                "locked"
            } else {
                "unlocked"
            }
            .to_owned(),
        ),
        (ElementKey::Body, geom) if stored.key(2).is_some() => {
            let key = MarkKey::parse(stored.key(2)?.strip_prefix('@')?)?;
            let body = geom.body()?;
            let run = body.run_at(ambre_core::index::Pos::ZERO).0;
            let paragraph = body.paragraph(ambre_core::index::Pos::ZERO);
            Some(match key {
                MarkKey::Bold => format!("a run {:?}", run.weight?),
                MarkKey::Italic => format!("a run {:?}", run.slant?),
                MarkKey::Underline => format!("a run {:?}", run.underline?),
                MarkKey::Strike => format!("a run {:?}", run.strike?),
                MarkKey::Ink => format!("a run in {}", colour(run.ink?)),
                MarkKey::Size => format!("a run at {} pt", run.size?.points()),
                MarkKey::Family => format!("a run in {:?}", run.family.as_ref()?.label()),
                MarkKey::Align => format!("a paragraph aligned {:?}", paragraph.align?),
                MarkKey::List => {
                    let item = paragraph.list?;
                    format!("an item {:?} at level {}", item.kind, item.level)
                }
            })
        }
        (ElementKey::List, geom) => {
            let item = geom.body()?.empty_list()?;
            Some(format!(
                "an empty item {:?} at level {}",
                item.kind, item.level
            ))
        }
        (ElementKey::Body, geom) if geom.body().is_some() => {
            Some(format!("shows {:?}", geom.body().map_or("", Body::text)))
        }
        (ElementKey::Name, DisplayGeom::Frame(name)) => Some(format!("titled {name:?}")),
        (ElementKey::Hash, DisplayGeom::Image(Some(hash))) => {
            Some(format!("draws media {:?}", hash.as_str()))
        }
        (ElementKey::Hash, DisplayGeom::Image(None)) => Some("draws no media".to_owned()),
        (ElementKey::Url, DisplayGeom::Embed(Some(url))) => {
            Some(format!("embeds {:?}", url.as_str()))
        }
        (ElementKey::Url, DisplayGeom::Embed(None)) => Some("embeds no safe address".to_owned()),
        (
            ElementKey::DocId | ElementKey::DocType,
            DisplayGeom::DocEmbed {
                document_id,
                doc_type,
                ..
            },
        ) => Some(format!("embeds {doc_type} document {document_id}")),
        (ElementKey::Path, DisplayGeom::Path(path)) => Some(format!("outline {}", path.to_svg())),
        (ElementKey::Points, DisplayGeom::Stroke(points)) => {
            let (first, last) = (points.first()?, points.last()?);
            Some(format!(
                "stroke of {} points from ({}, {}) to ({}, {}) px",
                points.len(),
                first.x,
                first.y,
                last.x,
                last.y
            ))
        }
        (ElementKey::Children, _) => {
            let child = Id::<Element>::from_text(stored.string()?.to_owned());
            let members = reader.membership_of(&id);
            Some(format!(
                "member {} of {}",
                place(&members, &child)?,
                members.len()
            ))
        }
        (ElementKey::Notes, _) => Some(format!(
            "speaker notes {:?}",
            reader
                .frame(&id)
                .and_then(|frame| reader.notes(&frame))
                .unwrap_or_default()
        )),
        _ => None,
    }
}

/// The reading of a value under one connector, through the arrow the display
/// paints along the route the cull takes.
fn connector_reading(reader: &ToileState, stored: &Stored) -> Option<String> {
    let id = Id::<Connector>::from_text(stored.key(0)?.to_owned());
    let connector = reader.connector_of(&id)?;
    let route = connector.route(connector.ends(reader.standing())?);
    let shown = reader.display_connector(&id, route.clone())?;
    let ends = route.segments().map(|s| (s.start(), s.end()));
    let start = ends.clone().next()?.0;
    let end = ends.last()?.1;
    if let Some(key) = StyleKey::parse(stored.key(1)?) {
        return field_reading(&shown.style, key);
    }
    match ConnectorKey::parse(stored.key(1)?)? {
        ConnectorKey::From => Some(format!("starts at ({}, {}) px", start.x, start.y)),
        ConnectorKey::To => Some(format!("ends at ({}, {}) px", end.x, end.y)),
        ConnectorKey::FromAnch => Some(format!("leaves by {:?}", connector.from_anch)),
        ConnectorKey::ToAnch => Some(format!("arrives by {:?}", connector.to_anch)),
        ConnectorKey::PathType => Some(format!(
            "routed {:?} as {}",
            connector.path_type,
            route.to_svg()
        )),
        ConnectorKey::ArrowStart => Some(format!(
            "arrowhead at start {}",
            shown.arrows.start.as_bool()
        )),
        ConnectorKey::ArrowEnd => Some(format!("arrowhead at end {}", shown.arrows.end.as_bool())),
        ConnectorKey::Style => Some(register_reading(stored)?),
        ConnectorKey::Label => Some(format!("captioned {:?}", shown.label)),
    }
}

/// The reading of a value under one comment thread, through the thread a
/// reader opens.
fn comment_reading(reader: &ToileState, stored: &Stored) -> Option<String> {
    let thread = reader.comment_thread(&Id::<Thread>::from_text(stored.key(0)?.to_owned()))?;
    match ThreadKey::parse(stored.key(1)?)? {
        ThreadKey::Anchor => Some(match &thread.anchor {
            CommentAnchor::Element(element) => format!("pinned to element {}", element.as_str()),
            CommentAnchor::Point(at) => format!("pinned at ({}, {}) px", at.x, at.y),
        }),
        ThreadKey::Resolved => Some(
            if thread.resolved == ambre_core::ThreadState::Resolved {
                "resolved"
            } else {
                "open"
            }
            .to_owned(),
        ),
        ThreadKey::Messages => {
            let at = stored.at(2)?;
            let message = thread.messages.get(at)?;
            let what = match MessageKey::parse(stored.key(3)?)? {
                MessageKey::Author => format!("by {}", message.author),
                MessageKey::Ts => format!("stamped {}", message.ts),
                MessageKey::Body => format!("reads {:?}", message.body),
                MessageKey::Edited => format!("edited {}", message.edited?),
            };
            Some(format!("message {} {what}", at + 1))
        }
    }
}

/// A board opened from `state`'s snapshot, through the full-state read every
/// reload takes.
fn reopened(state: &ToileState) -> ToileState {
    let mut reader = ToileState::with_peer(ambre_core::PeerId::new(2));
    reader
        .import_snapshot(&state.export_snapshot())
        .expect("a board this build wrote reopens");
    // The writer's PeerID resolves to its user, as Sync vouches for each
    // signed delta, so the authored maps bind (`AUTHOR-039`).
    reader.admit_signer(
        ambre_core::PeerId::new(state.doc.peer_id()),
        state.my_user_id,
        ambre_core::FixedBytes::<ambre_core::SessionNonce>::from_array([0; 16]),
    );
    reader
}

/// A board's readings, as one reader reads them.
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

/// The readings of a board as `reader` reads it.
fn readings_of(state: &ToileState, reader: &ToileState) -> Readings {
    let mut readings = Readings::default();
    let mut stored = stored_values(&state.doc.get_deep_value());
    stored.extend(stored_marks(state));
    for stored in stored {
        let path = frozen_path(&stored);
        let value = stored_text(&stored.value);
        match reading(reader, &stored) {
            Some(read) => {
                readings.lines.insert(format!("{path} = {value} => {read}"));
                readings.keys.insert(stored.root.clone());
                readings
                    .keys
                    .extend(stored.segments.iter().filter_map(|s| match s {
                        Segment::Key(key) if key.contains('/') => Some(id_segment(key)),
                        Segment::Key(key) => Some(key.clone()),
                        Segment::At(_) => None,
                    }));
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
    let state = board_of_every_key();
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
         meaning, and every board written before reads wrong. Raise \
         SCHEMA_VERSION and freeze the new reading as its own section \
         (`SCHEMA-017`)."
    );
}

#[test]
fn every_stored_value_has_a_reading() {
    let state = board_of_every_key();
    let unread = readings_of(&state, &reopened(&state)).unread;
    assert!(
        unread.is_empty(),
        "no reader of this build resolves these stored values, so the freeze \
         holds nothing of what they mean. Write their reading in \
         `schema_reading.rs`, or name them in `UNREAD`:\n{}",
        unread.join("\n")
    );
}

#[test]
fn every_declared_key_has_a_reading() {
    let state = board_of_every_key();
    let keys = readings_of(&state, &reopened(&state)).keys;
    let declared = KEY_SOURCES.iter().flat_map(|source| declared_keys(source));
    for key in declared.chain(schema_names()) {
        {
            assert!(
                keys.contains(&key),
                "`{key}` is declared as a schema key and no reading carries it"
            );
        }
    }
}

#[test]
fn a_stored_value_moving_moves_the_reading() {
    let state = board_of_every_key();
    let before = readings_of(&state, &reopened(&state)).lines;
    // The same length written in seconds: the key and the type stay, so only
    // the value column can show it.
    let mut moved = board_of_every_key();
    moved.set_transition_ms_for_test(0.3);
    let after = readings_of(&moved, &reopened(&moved)).lines;
    assert_ne!(render(&before), render(&after));
}

#[test]
fn a_reader_moving_moves_the_reading() {
    let state = board_of_every_key();
    let before = readings_of(&state, &reopened(&state)).lines;
    // A reader that takes the stored lengths as points: the stored bytes are
    // the same, only what this build makes of them moved.
    let mut misread = reopened(&state);
    for bounds in misread.bounds.values_mut() {
        *bounds = kurbo::Rect::new(
            bounds.x0 * 96.0 / 72.0,
            bounds.y0 * 96.0 / 72.0,
            bounds.x1 * 96.0 / 72.0,
            bounds.y1 * 96.0 / 72.0,
        );
    }
    let after = readings_of(&state, &misread).lines;
    assert_ne!(
        render(&before),
        render(&after),
        "a reader moving its unit has to move the reading, or the freeze \
         holds only the bytes"
    );
}
