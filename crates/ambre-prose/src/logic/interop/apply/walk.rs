//! The walk: the document read into the intermediate form, once for every
//! writer (`PROSE-IO-046`).

use super::build::cell_styled;
use crate::logic::ProseState;
use crate::logic::document::mark::MarkRoot;
use crate::logic::document::{self, BuiltInStyle, StoredLevel};
use crate::logic::interop::{
    Banding, IrBlock, IrChange, IrComment, IrFootnote, IrListStyle, IrLook, IrMeta, IrOrderedStyle,
    IrReply, IrRun, IrSuggestion, IrTableCell, IrTableRow, IrThread, Merging, OwnStyle, Paging,
    ProseIr, Referencing,
};
use crate::logic::outcome::ProseOutcome;
use crate::logic::tables::Grid;
use crate::logic::text::{MarkedRun, body_span, marked_runs};
use crate::message::{AnchorState, ProseEvent, SuggestionKind};
use crate::message::{
    BlockType, ExportFormat, FootnoteCall, HeadingLevel, InteropError, ListStyle, OrderedStyle,
};
use crate::{logic::document::comment, logic::document::suggest};
use ambre_bus::interop::{Direction, InteropAnswer, Steps};
use ambre_core::Flag as _;
use ambre_core::crdt::CrdtName as _;
use ambre_core::id::{Comment, Footnote, Id, Suggestion};
use ambre_core::index::Pos;
use ambre_core::{Count, Ordinal};
use loro::{LoroValue, TreeID};
use std::collections::HashMap;

/// The document's alignment for the form's.
pub(in crate::logic) const fn image_align(
    align: ambre_prose_form::IrImageAlign,
) -> crate::message::ImageAlign {
    match align {
        ambre_prose_form::IrImageAlign::Block => crate::message::ImageAlign::Block,
        ambre_prose_form::IrImageAlign::Left => crate::message::ImageAlign::Left,
        ambre_prose_form::IrImageAlign::Right => crate::message::ImageAlign::Right,
        ambre_prose_form::IrImageAlign::Center => crate::message::ImageAlign::Center,
    }
}

/// The form's alignment for the document's.
pub(in crate::logic) const fn form_align(
    align: crate::message::ImageAlign,
) -> ambre_prose_form::IrImageAlign {
    match align {
        crate::message::ImageAlign::Block => ambre_prose_form::IrImageAlign::Block,
        crate::message::ImageAlign::Left => ambre_prose_form::IrImageAlign::Left,
        crate::message::ImageAlign::Right => ambre_prose_form::IrImageAlign::Right,
        crate::message::ImageAlign::Center => ambre_prose_form::IrImageAlign::Center,
    }
}

/// The Word page of the document's page format (`PROSE-IO-155`), to the
/// twentieth of a point Word counts in. A page read from a file leaves as the
/// file gave it, not as its millimetres round back.
fn page_setup(page: &document::PageFormat) -> ambre_prose_form::style_model::PageSetup {
    let pt = |length: ambre_core::PrintLength<ambre_core::Mm>| {
        let twips = (length.in_unit::<ambre_core::Pt>().get() * 20.0).round();
        ambre_core::PrintLength::<ambre_core::Pt>::new(twips / 20.0)
    };
    ambre_prose_form::style_model::PageSetup {
        width: pt(page.width),
        height: pt(page.height),
        margins: ambre_prose_form::style_model::Margins {
            top: pt(page.margin_top),
            bottom: pt(page.margin_bottom),
            left: pt(page.margin_left),
            right: pt(page.margin_right),
        },
        orientation: if page.width > page.height {
            ambre_prose_form::style_model::Orientation::Landscape
        } else {
            ambre_prose_form::style_model::Orientation::Portrait
        },
    }
}

/// A picture of the document as the form holds it, with the bytes the
/// export fetched. One the media flow did not answer goes out without, and
/// the writer puts a placeholder in its place (`PROSE-IO-008`).
fn ir_image(
    record: &crate::logic::document::picture::ImageRecord,
    maps: &WalkMaps,
    paragraph: &crate::message::ParagraphStyle,
) -> ambre_prose_form::IrImage {
    let pt = |px: ambre_core::Px<ambre_core::Doc>| {
        ambre_core::PrintLength::<ambre_core::Pt>::new(px.get() * 72.0 / 96.0)
    };
    let bytes = record
        .address
        .as_ref()
        .and_then(|address| maps.pictures.get(address))
        .and_then(|data| {
            Some(ambre_prose_form::IrImageBytes {
                format: crate::logic::document::picture::file_format(data)?,
                data: data.clone().into_role(),
            })
        });
    ambre_prose_form::IrImage {
        alt: record.alt.clone(),
        caption: record.caption.clone(),
        align: form_align(record.align),
        wrap: form_wrap(record),
        width: pt(record.size.width),
        height: pt(record.size.height),
        address: record.address.clone(),
        bytes,
        indent: paragraph.indent_left.unwrap_or_default(),
        // The room above the picture, which its line set (`PROSE-IO-163`).
        room: paragraph.space_before.unwrap_or_default(),
    }
}

/// The text beside a picture, as the form carries it.
pub(in crate::logic) fn form_wrap(
    record: &crate::logic::document::picture::ImageRecord,
) -> ambre_prose_form::IrImageWrap {
    match record.wrap {
        Some(crate::message::ImageWrap::Alone) => ambre_prose_form::IrImageWrap::Alone,
        Some(crate::message::ImageWrap::Side) => {
            ambre_prose_form::IrImageWrap::Beside(record.distance)
        }
        None => ambre_prose_form::IrImageWrap::Unknown,
    }
}

/// The deepest nesting of list items and table cells an export writes. A
/// peer can nest blocks to any depth. The walk, each writer of the form and
/// the drop of the form recurse once per level. A block nested deeper is
/// left out of the file (`PROSE-147`, audit `W462`). Word nests nine list
/// levels, so the bound leaves room for any document a person writes.
pub(in crate::logic) const EXPORT_MAX_DEPTH: Count<ExportDepth> = Count::<ExportDepth>::new(32);

/// How deep a block of an export nests under its top-level block.
pub(in crate::logic) enum ExportDepth {}

impl ambre_core::NarrowCount for ExportDepth {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ExportDepth");
}

fn ir_list_style(style: ListStyle) -> IrListStyle {
    match style {
        ListStyle::Bullet => IrListStyle::Bullet,
        ListStyle::Todo(done) => IrListStyle::Todo(done),
        ListStyle::Ordered(ordered) => IrListStyle::Ordered(match ordered {
            OrderedStyle::Decimal => IrOrderedStyle::Decimal,
            OrderedStyle::LowerAlpha => IrOrderedStyle::LowerAlpha,
            OrderedStyle::UpperAlpha => IrOrderedStyle::UpperAlpha,
            OrderedStyle::LowerRoman => IrOrderedStyle::LowerRoman,
            OrderedStyle::UpperRoman => IrOrderedStyle::UpperRoman,
        }),
    }
}

/// What the walk reads beside a run: the ordinal of each footnote, and the
/// place of each thread and each suggestion in the form.
#[derive(Default)]
pub(in crate::logic) struct WalkMaps {
    /// The bytes of each picture the export asked the media flow for, by
    /// address (`PROSE-IO-007`).
    pub(in crate::logic) pictures: HashMap<
        ambre_core::Validated<ambre_core::ContentHash>,
        ambre_core::Payload<ambre_core::MediaBytes>,
    >,
    notes: HashMap<Id<Footnote>, Ordinal<FootnoteCall>>,
    threads: HashMap<Id<Comment>, Pos<IrThread>>,
    suggestions: HashMap<(SuggestionKind, Id<Suggestion>), Pos<IrChange>>,
    /// The named styles the document holds, which a run's character style
    /// and a block's style name (`PROSE-FEAT-020`).
    sheet: document::sheet::StyleSheet,
}

/// A walk of the document into the form, between two slices of an export
/// (`PROSE-IO-048`). Nothing writes the document while it runs
/// (`PROSE-IO-100`), so the top-level blocks read at its start stay the ones
/// it walks.
pub(in crate::logic) struct Walk {
    /// The form so far: every block walked, and all but the blocks.
    pub(in crate::logic) ir: ProseIr,
    pub(in crate::logic) maps: WalkMaps,
    /// The top-level blocks left to walk, in document order.
    roots: std::vec::IntoIter<TreeID>,
    /// How many top-level blocks the walk read.
    walked: Count<Steps>,
}

impl Walk {
    /// How many top-level blocks the walk read.
    pub(in crate::logic) const fn walked(&self) -> Count<Steps> {
        self.walked
    }

    /// How many top-level blocks the walk reads in all.
    pub(in crate::logic) fn total(&self) -> Count<Steps> {
        self.walked.plus(Count::<Steps>::of(self.roots.len()))
    }
}

/// Read the stored value of the look mark `root` into `look`. Answers
/// whether it read.
fn read_look(look: &mut IrLook, root: MarkRoot, value: &LoroValue) -> bool {
    let LoroValue::String(raw) = value else {
        return false;
    };
    let raw = raw.as_str();
    match root {
        MarkRoot::Ink => look.color = crate::logic::document::mark::parse_color(raw).ok(),
        MarkRoot::Highlight => {
            look.background = crate::logic::document::mark::parse_color(raw).ok()
        }
        MarkRoot::FontSize => look.font_size = crate::logic::document::mark::read_font_size(raw),
        MarkRoot::FontFamily => look.font_family = Some(ambre_core::FontFamily::from_label(raw)),
        _ => return false,
    }
    match root {
        MarkRoot::Ink => look.color.is_some(),
        MarkRoot::Highlight => look.background.is_some(),
        MarkRoot::FontSize => look.font_size.is_some(),
        _ => true,
    }
}

/// The format an item leaves with: its own, and the indents that place it.
///
/// A file puts the step of the level over the indents of a named style. It
/// also takes the indent an item does not name from its level. So the item
/// writes both as soon as it or its style names one (`PROSE-IO-210`).
fn item_format(
    tree: &loro::LoroTree,
    sheet: &document::sheet::StyleSheet,
    id: &TreeID,
) -> ambre_prose_form::style_model::ParagraphFormat {
    let own = document::read_paragraph_style(tree, id);
    let styled = document::sheet::style_of_block(tree, id)
        .map(|style| sheet.paragraph_of(&style))
        .unwrap_or_default();
    let left = own.indent_left.or(styled.indent_left);
    let first = own.indent_first.or(styled.indent_first);
    let mut format = super::styles::format_of(&own);
    if left.is_some() || first.is_some() {
        format.indent_left = Some(left.unwrap_or_default());
        format.indent_first = Some(first.unwrap_or_default());
    }
    format
}

/// The stored style the block `id` names, as the form names it. A deleted
/// style leaves as the live style it resolves to (`PROSE-STYLE-077`,
/// `PROSE-STYLE-078`). An entry in the place of a built-in leaves under
/// the id of its role. A body paragraph stores no name, and leaves under Body
/// when the document sets it (`PROSE-IO-196`). A file reads the values of
/// Body off that name alone.
fn named_style(
    tree: &loro::LoroTree,
    id: &TreeID,
    maps: &WalkMaps,
) -> Option<ambre_core::Redacted<String>> {
    let named = document::style_of(tree, id);
    // An item stores no name, and leaves under List when the document sets
    // it (`PROSE-IO-208`).
    if named.is_none()
        && document::block_type_of(tree, id) == Some(BlockType::ListItem)
        && maps.sheet.override_of(BuiltInStyle::List).is_some()
    {
        return super::export_styles::file_id(
            &maps.sheet,
            &crate::message::StyleId::new(BuiltInStyle::List.name().to_owned()),
        )
        .map(ambre_core::Redacted::new);
    }
    let of_body = named
        .as_ref()
        .is_none_or(|style| BuiltInStyle::of(style) == Some(BuiltInStyle::Body))
        && document::block_type_of(tree, id) != Some(BlockType::Heading)
        && maps.sheet.override_of(BuiltInStyle::Body).is_some();
    if of_body {
        return super::export_styles::file_id(
            &maps.sheet,
            &crate::message::StyleId::new(BuiltInStyle::Body.name().to_owned()),
        )
        .map(ambre_core::Redacted::new);
    }
    named
        .filter(|style| BuiltInStyle::of(style).is_none())
        .and_then(|style| super::export_styles::file_id(&maps.sheet, &style))
        .map(ambre_core::Redacted::new)
}

/// The paragraph defaults of the document as a Word file sets them. A file
/// that sets no line spacing reads as single (`PROSE-IO-170`), so a single
/// line is left unwritten. With no style of its own in `named`, the file takes
/// those of the writer, which space the paragraphs. The page then shows no
/// such space, so the zero is written (`PROSE-IO-213`).
fn default_paragraph(
    named: &[ambre_prose_form::style_model::WordStyle],
    doc: &loro::LoroDoc,
    roots: &crate::logic::Roots,
) -> ambre_prose_form::style_model::ParagraphFormat {
    let line = document::read_defaults(doc, roots).line_height;
    ambre_prose_form::style_model::ParagraphFormat {
        line: (line.get() != 1.0)
            .then(|| super::styles::line_spacing_of(crate::message::LineHeight::Multiple(line))),
        space_after: named.is_empty().then_some(ambre_core::PrintLength::ZERO),
        ..Default::default()
    }
}

/// A run of the document as the form holds it.
pub(super) fn ir_run(run: MarkedRun, maps: &WalkMaps) -> IrRun {
    let MarkedRun { text, mut marks } = run;
    let mut out = IrRun::plain(text);
    // A run under a character style names it. It carries the flags the
    // style sets as marks of its own, so a format with no styles keeps the
    // weight and the slant. An import of the file sheds them again
    // (`PROSE-IO-134`). The size, the colours and the family stay with the
    // style, so a writer that names it loses none of them.
    let character = marks.iter().find_map(|(key, value)| match value {
        LoroValue::String(id) if key.as_str() == MarkRoot::CharStyle.as_str() => {
            Some(crate::message::StyleId::new(id.to_string()))
        }
        _ => None,
    });
    if let Some(id) = character.and_then(|id| maps.sheet.live_of(&id)) {
        let flags = [
            MarkRoot::Bold,
            MarkRoot::Regular,
            MarkRoot::Italic,
            MarkRoot::Underline,
            MarkRoot::Strike,
            MarkRoot::Upright,
            MarkRoot::NoUnderline,
            MarkRoot::NoStrike,
            MarkRoot::Caps,
            MarkRoot::Superscript,
            MarkRoot::Subscript,
        ];
        // A mark of the run hides its opposite in the style
        // (`PROSE-FEAT-544`).
        let own: Vec<_> = marks.iter().map(|(key, _)| key.clone()).collect();
        for (key, value) in maps.sheet.marks_of(&id) {
            let flag = flags.iter().any(|root| key.as_str() == root.as_str());
            let other = MarkRoot::exactly(&key).and_then(MarkRoot::opposite);
            let held = own
                .iter()
                .any(|held| *held == key || other.is_some_and(|other| *held == other.key()));
            if flag && !held {
                marks.push((key, LoroValue::from(value.as_str())));
            }
        }
        out.style = Some(ambre_core::Redacted::new(id.as_str().to_owned()));
    }
    for (key, value) in marks {
        if let Some((kind, id)) = suggest::of_key(key.as_str()) {
            let at = maps.suggestions.get(&(kind, id)).copied();
            match kind {
                SuggestionKind::Insertion => out.insertion = out.insertion.or(at),
                SuggestionKind::Deletion => out.deletion = out.deletion.or(at),
            }
            continue;
        }
        let on = !matches!(value, LoroValue::Null | LoroValue::Bool(false));
        if !on {
            continue;
        }
        match key.root() {
            // The mark that turns a property on wins over the one that turns it
            // off, on the same text (`PROSE-IO-161`).
            "b" => out.bold = Some(ambre_core::Weight::Bold),
            "rg" => out.bold = out.bold.or(Some(ambre_core::Weight::Regular)),
            "i" => out.italic = Some(ambre_core::Slant::Italic),
            "ni" => out.italic = out.italic.or(Some(ambre_core::Slant::Upright)),
            "u" => out.underline = Some(ambre_core::Underline::Underlined),
            "nu" => out.underline = out.underline.or(Some(ambre_core::Underline::Plain)),
            "s" => out.strikethrough = Some(ambre_core::Strikethrough::Struck),
            "ns" => {
                out.strikethrough = out.strikethrough.or(Some(ambre_core::Strikethrough::Plain));
            }
            "cp" => out.casing = ambre_core::Casing::Capitals,
            "sup" => out.superscript = crate::logic::document::mark::Superscript::Raised,
            "sub" => out.subscript = crate::logic::document::mark::Subscript::Lowered,
            "c" => out.code = crate::logic::document::mark::InlineCode::Code,
            "a" => {
                if let LoroValue::String(url) = value {
                    out.link = Some(ambre_core::LinkUrl::new(url.to_string()));
                }
            }
            "fg" | "bg" | "fs" | "ff" => {
                // A value the walk cannot read is a look the form flags
                // and carries no value of (`PROSE-IO-087`).
                if !MarkRoot::of(&key).is_some_and(|root| read_look(&mut out.look, root, &value)) {
                    out.styled = OwnStyle::Styled;
                }
            }
            "cm" => {
                if let LoroValue::String(id) = value
                    && let Ok(id) = Id::<Comment>::parse_str(&id)
                    && let Some(at) = maps.threads.get(&id)
                    && !out.comments.contains(at)
                {
                    out.comments.push(*at);
                }
            }
            "ref" => out.cross_ref = Referencing::Reference,
            "fn" => {
                if let LoroValue::String(id) = value
                    && let Ok(id) = Id::<Footnote>::parse_str(&id)
                {
                    out.footnote_ref = maps.notes.get(&id).copied();
                }
            }
            _ => {}
        }
    }
    // The carrier of a footnote call is the call alone: a writer writes the
    // call, never the carrier as text (`PROSE-IO-169`).
    if out.footnote_ref.is_some() {
        out.text.retain(|c| c != document::CARRIER);
    }
    out
}

impl ProseState {
    /// The document as the intermediate form, the one walk every writer
    /// reads (`PROSE-IO-046`). It writes nothing (`PROSE-IO-017`). An export
    /// runs the same walk one slice per pass, through [`Self::walk_start`]
    /// and [`Self::walk_roots`] (`PROSE-IO-048`).
    #[cfg(test)]
    pub(crate) fn walk(&self) -> ProseIr {
        let mut walk = self.walk_start();
        let left = walk.total().minus(walk.walked());
        self.walk_roots(&mut walk, left);
        walk.ir
    }

    /// Start the walk: the annotations, the footnotes and the meta, then the
    /// top-level blocks left to walk.
    /// The line of a band as the form carries it, with the height Prose
    /// draws it at. A Word export gives that height back to the margin
    /// (`PROSE-IO-166`).
    fn walked_band(
        &self,
        shown: crate::message::BandState,
        band: &document::Band,
    ) -> Option<ambre_prose_form::IrBand> {
        let mut ir =
            document::band::ir_band(&self.doc, &self.roots, band, self.document_name.as_ref())
                .filter(|_| shown == crate::message::BandState::On)?;
        if let Some(id) = &band.block {
            ir.height = self.band_line(id);
        }
        Some(ir)
    }

    pub(in crate::logic) fn walk_start(&self) -> Walk {
        let tree = document::blocks(&self.doc);
        let (comments, suggestions, mut maps) = self.walk_annotations();
        maps.sheet = document::sheet::read_sheet(&self.doc, &self.roots);
        maps.notes = crate::logic::document::note::ordinals(&self.doc, &self.roots)
            .into_iter()
            .collect();
        let bands = document::read_bands(&self.doc, &self.roots);
        let mut footnotes = Vec::new();
        for (id, ordinal) in crate::logic::document::note::ordinals(&self.doc, &self.roots) {
            if let Some(body) = crate::logic::document::note::body(&self.doc, &self.roots, &id) {
                let runs = marked_runs(&body, body_span(&body))
                    .into_iter()
                    .map(|run| ir_run(run, &maps))
                    .collect();
                footnotes.push(IrFootnote {
                    ordinal,
                    runs,
                    format: ambre_prose_form::style_model::ParagraphFormat::default(),
                });
            }
        }
        let roots = document::roots(&tree);
        let named = super::export_styles::word_styles(&maps.sheet);
        Walk {
            ir: ProseIr {
                meta: IrMeta {
                    title: self.title(),
                    paged: Paging::Paged,
                    bands: Banding::from_bool(
                        bands.header_enabled.is_on() || bands.footer_enabled.is_on(),
                    ),
                    page: Some(page_setup(&document::read_page_format(
                        &self.doc,
                        &self.roots,
                    ))),
                    // The line of each side that shows (`PROSE-IO-165`).
                    header: self.walked_band(bands.header_enabled, &bands.header),
                    footer: self.walked_band(bands.footer_enabled, &bands.footer),
                },
                blocks: Vec::with_capacity(roots.len()),
                footnotes,
                comments,
                suggestions,
                styles: ambre_prose_form::IrStyles {
                    default_paragraph: default_paragraph(&named, &self.doc, &self.roots),
                    named,
                    // A file that names styles and gives no size reads in
                    // Word at 10 points (`PROSE-IO-198`).
                    default_run: ambre_prose_form::style_model::RunFormat {
                        size: Some(document::read_defaults(&self.doc, &self.roots).font_size),
                        ..Default::default()
                    },
                },
            },
            maps,
            roots: roots.into_iter(),
            walked: Count::ZERO,
        }
    }

    /// Walk at most `room` top-level blocks of `walk`, each with what it
    /// nests. Answers how many it walked.
    pub(in crate::logic) fn walk_roots(&self, walk: &mut Walk, room: Count<Steps>) -> Count<Steps> {
        let tree = document::blocks(&self.doc);
        let Walk {
            ir,
            maps,
            roots,
            walked,
        } = walk;
        let ids: Vec<TreeID> = roots.by_ref().take(room.get() as usize).collect();
        ir.blocks.extend(
            ids.iter()
                .filter_map(|id| self.walk_block(&tree, *id, maps, Count::ZERO)),
        );
        let taken = Count::<Steps>::of(ids.len());
        *walked = walked.plus(taken);
        taken
    }

    /// The threads a mark still anchors, and the pending suggestions, as the
    /// form lists them, and the place of each by its id. An orphaned thread
    /// anchors on no text, so no format could place it.
    fn walk_annotations(&self) -> (Vec<IrComment>, Vec<IrSuggestion>, WalkMaps) {
        let mut maps = WalkMaps::default();
        let comments = comment::threads(&self.doc, &self.roots, &self.binder())
            .into_iter()
            .filter(|thread| thread.orphaned == AnchorState::Anchored)
            .enumerate()
            .map(|(at, thread)| {
                maps.threads
                    .insert(thread.comment_id, Pos::<IrThread>::from_usize(at));
                IrComment {
                    resolved: thread.resolved,
                    replies: thread
                        .replies
                        .into_iter()
                        .map(|reply| IrReply {
                            author: reply.author,
                            created_at: Some(reply.created_at),
                            text: reply.text,
                        })
                        .collect(),
                }
            })
            .collect();
        // A file holds one change per kind, so a replacement writes two
        // (`PROSE-IO-192`).
        let mut suggestions: Vec<IrSuggestion> = Vec::new();
        for suggestion in suggest::pending(&self.doc, &self.roots, &self.binder()) {
            for span in &suggestion.spans {
                maps.suggestions
                    .entry((span.kind, suggestion.suggestion_id))
                    .or_insert_with(|| {
                        let at = Pos::<IrChange>::from_usize(suggestions.len());
                        suggestions.push(IrSuggestion {
                            kind: span.kind,
                            author: suggestion.author.clone(),
                            date: None,
                        });
                        at
                    });
            }
        }
        (comments, suggestions, maps)
    }

    /// The blocks under `parent`, walked one level below `depth`. Past
    /// [`EXPORT_MAX_DEPTH`] nothing is walked: the walk, every writer that
    /// reads the form and its drop each recurse once per level (`PROSE-147`).
    fn walk_children(
        &self,
        tree: &loro::LoroTree,
        parent: Option<TreeID>,
        maps: &WalkMaps,
        depth: Count<ExportDepth>,
    ) -> Vec<IrBlock> {
        if depth >= EXPORT_MAX_DEPTH {
            return Vec::new();
        }
        let ids = match parent {
            None => document::roots(tree),
            Some(parent) => document::children_of(tree, Some(parent)),
        };
        let below = depth.plus(Count::new(1));
        ids.into_iter()
            .filter_map(|id| self.walk_block(tree, id, maps, below))
            .collect()
    }

    fn walk_block(
        &self,
        tree: &loro::LoroTree,
        id: TreeID,
        maps: &WalkMaps,
        depth: Count<ExportDepth>,
    ) -> Option<IrBlock> {
        let runs = || -> Vec<IrRun> {
            self.body_of(&id)
                .map(|body| {
                    marked_runs(&body, body_span(&body))
                        .into_iter()
                        .map(|run| ir_run(run, maps))
                        .collect()
                })
                .unwrap_or_default()
        };
        Some(match document::block_type_of(tree, &id)? {
            // A stored style leaves named; a built-in one other than the
            // body is a look the form flags. The paragraph's own properties
            // leave as its format.
            BlockType::Paragraph => IrBlock::Paragraph {
                style: named_style(tree, &id, maps),
                styled: OwnStyle::from_bool(
                    document::style_of(tree, &id)
                        .and_then(|style| document::BuiltInStyle::of(&style))
                        .is_some_and(|style| style != document::BuiltInStyle::Body),
                ),
                runs: runs(),
                tabs: document::read_tab_stops(tree, &id),
                format: super::styles::format_of(&document::read_paragraph_style(tree, &id)),
                drop_cap: document::read_drop_cap(tree, &id),
            },
            // The stored level, unclamped (`PROSE-FEAT-091`).
            BlockType::Heading => IrBlock::Heading {
                style: named_style(tree, &id, maps),
                level: document::heading_level_of(tree, &id)
                    .unwrap_or(StoredLevel::of(HeadingLevel::H1)),
                runs: runs(),
                format: super::styles::format_of(&document::read_paragraph_style(tree, &id)),
            },
            BlockType::ListItem => IrBlock::ListItem {
                style: ir_list_style(
                    document::list_style_of(tree, &id).unwrap_or(ListStyle::Bullet),
                ),
                runs: runs(),
                children: self.walk_children(tree, Some(id), maps, depth),
                format: item_format(tree, &maps.sheet, &id),
                marker: document::read_paragraph_style(tree, &id).list_marker,
                // A stored style leaves named, as a paragraph's does
                // (`PROSE-STYLE-082`).
                paragraph_style: named_style(tree, &id, maps),
            },
            BlockType::CodeBlock => IrBlock::CodeBlock {
                lang: self.code_lang_of(&crate::logic::outcome::block_id(id)),
                text: self.body_of(&id).map(|b| b.to_string()).unwrap_or_default(),
            },
            BlockType::Table => {
                let grid = Grid::read(tree, &id)?;
                // A table whose every cell stores a border of no width draws
                // no lines, and leaves as such (`PROSE-IO-154`).
                let bare = grid.cells.iter().flatten().all(|cell| {
                    crate::logic::layout::pass::cell_style(tree, cell)
                        .border
                        .is_some_and(|border| {
                            [border.top, border.bottom, border.left, border.right]
                                .iter()
                                .all(|edge| edge.get() == 0.0)
                        })
                });
                let rules = if bare {
                    ambre_prose_form::TableRules::Hidden
                } else {
                    ambre_prose_form::TableRules::Drawn
                };
                // The header rows and the place leave with the table
                // (`PROSE-IO-182`, `PROSE-IO-183`).
                let headers = document::header_rows(tree, &id).to_usize();
                let place = match document::table_place(tree, &id) {
                    crate::message::TablePlace::Left => ambre_prose_form::TablePlace::Left,
                    crate::message::TablePlace::Centre => ambre_prose_form::TablePlace::Centre,
                    crate::message::TablePlace::Right => ambre_prose_form::TablePlace::Right,
                };
                IrBlock::Table {
                    columns: document::col_widths(tree, &id),
                    rules,
                    place,
                    merged: Merging::from_bool(!document::regions(tree, &id).is_empty()),
                    rows: grid
                        .cells
                        .iter()
                        .zip(&grid.rows)
                        .enumerate()
                        .map(|(at, (cells, row))| IrTableRow {
                            role: if at < headers {
                                ambre_prose_form::RowRole::Header
                            } else {
                                ambre_prose_form::RowRole::Body
                            },
                            min_height: crate::logic::layout::pass::row_min_height(tree, row),
                            cant_split: crate::logic::layout::pass::row_whole(tree, row),
                            cells: cells
                                .iter()
                                .map(|cell| IrTableCell {
                                    styled: OwnStyle::from_bool(cell_styled(tree, cell)),
                                    fill: crate::logic::layout::pass::cell_style(tree, cell)
                                        .fill
                                        .map(|fill| fill.rgb()),
                                    border: cell_border(tree, cell, rules),
                                    blocks: self.walk_children(tree, Some(*cell), maps, depth),
                                })
                                .collect(),
                        })
                        .collect(),
                }
            }
            BlockType::TableRow | BlockType::TableCell => return None,
            BlockType::Image => IrBlock::Image(Box::new(ir_image(
                &crate::logic::document::picture::read_image(tree, &id)?,
                maps,
                &document::read_paragraph_style(tree, &id),
            ))),
            BlockType::PageBreak => IrBlock::PageBreak,
            // The form holds no part yet: the pages after it start where they
            // did, in the format of the first.
            BlockType::SectionBreak if document::section::opens_part(tree, &id) => {
                IrBlock::PageBreak
            }
            BlockType::SectionBreak => return None,
            BlockType::HRule => IrBlock::HRule,
            BlockType::Toc => IrBlock::Toc,
        })
    }

    /// An export that reaches the view command path. Each format a module
    /// writes runs in [`Self::handle_conversion`] once the Logic dispatcher
    /// loaded its module, so one that arrives here had none.
    pub(in crate::logic) fn export_document(&self, format: ExportFormat) -> ProseOutcome {
        match format {
            // The native file is the Logic dispatcher's (`PROSE-IO-028`).
            ExportFormat::Ambre => Self::err_write(document::WriteError::Refused(
                document::RefusalCause::FileByLogic,
            )),
            ExportFormat::Markdown
            | ExportFormat::Html(_)
            | ExportFormat::Word(_)
            | ExportFormat::OpenDocument(_)
            | ExportFormat::Pdf(_) => {
                ProseOutcome::display_only(vec![ProseEvent::Interop(InteropAnswer::failed(
                    Direction::Export,
                    InteropError::Stopped(ambre_core::StopCause::ConverterUnavailable),
                ))])
            }
        }
    }
}

/// The edges a cell of a table that draws lines stores, each with its width,
/// its line and its colour (`PROSE-IO-180`). A cell that stores none leaves
/// with none, so the table's own lines draw it.
fn cell_border(
    tree: &loro::LoroTree,
    cell: &TreeID,
    rules: ambre_prose_form::TableRules,
) -> Option<ambre_prose_form::CellBorder> {
    if rules == ambre_prose_form::TableRules::Hidden
        || crate::logic::layout::pass::cell_style(tree, cell)
            .border
            .is_none()
    {
        return None;
    }
    let edges = document::cell_edges(tree, cell);
    let edge = |edge: Option<crate::message::CellEdge>| {
        edge.map(|edge| ambre_prose_form::CellEdge {
            width: edge.width,
            line: edge.line,
            color: Some(edge.colour),
        })
    };
    Some(ambre_prose_form::CellBorder {
        top: edge(edges.top),
        left: edge(edges.left),
        bottom: edge(edges.bottom),
        right: edge(edges.right),
    })
}
