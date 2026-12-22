//! The write path of the inline mark registry
//! (`ambre-spec-prose-schema.md section 3`).
//!
//! A handler never states an expansion policy. The document was configured from
//! [`crate::logic::document::mark::expand_type_for`] at construction, so the policy has one
//! author and one place (`PROSE-007`). A key the registry does not declare is
//! refused here rather than left to the CRDT engine, so the refusal names the
//! registry.

use crate::message::{DocChar, MarkKey};
use ambre_core::Opaque;
use ambre_core::index::{Len, Pos, Span};
use std::collections::BTreeMap;

use loro::TreeID;

use loro::LoroValue;

use crate::logic::document;
use crate::logic::document::mark::{self, MarkRoot};
use crate::logic::document::style::{BlockContext, ResolvedStyle, StoredMarkValues, resolve};
use crate::logic::outcome::{ProseOutcome, tree_id};
use crate::message::SelectionValues;
use crate::message::{ActiveMarks, BlockId, BlockType, ProseEvent, ProseRefusal, TriState};
use ambre_commands::Reading;
use ambre_core::{PrintLength, Pt};

use super::ProseState;
use ambre_core::crdt::CrdtName as _;

impl ProseState {
    /// Mark a range under one registered key.
    ///
    /// The value reaches the document in its canonical spelling. Two peers writing
    /// the same size therefore produce the same bytes. The merge then holds one
    /// value rather than a choice between two spellings (`PROSE-008`,
    /// `PROSE-091`). A key whose presence alone is the value is stored as the
    /// empty string, which is the one spelling of "present".
    pub(super) fn apply_mark(
        &mut self,
        id: &TreeID,
        range: Span<DocChar>,
        key: &MarkKey,
        value: Option<&str>,
    ) -> ProseOutcome {
        let Some(body) = self.body_of(id) else {
            return Self::err_no_block(id);
        };
        if mark::is_owned_anchor(key) {
            return ProseOutcome::refused(ProseRefusal::AnchorKey(key.clone()));
        }
        let span = ordered(range);
        let (start, end) = (span.start.to_usize(), span.end.to_usize());
        if end > body.len_unicode() || start == end {
            return Self::err_bad_range();
        }
        // The grammar of the key is checked before the document is touched, so
        // no unparseable value ever reaches the format (`PROSE-FEAT-022`).
        let stored = match mark::validate_value(key, value) {
            Ok(canonical) => canonical,
            Err(refusal) => return ProseOutcome::refused(refused_as(key, value, &refusal)),
        };
        if let Err(e) = body.mark(start..end, key.as_str(), stored.as_str()) {
            return Self::err_write(e);
        }
        self.commit_with(self.links_touched(Some(key)))
    }

    /// The link list, when the command touched links: a mark under the link
    /// key, or a clear, which takes links along. Nothing otherwise.
    fn links_touched(&self, key: Option<&MarkKey>) -> Vec<ProseEvent> {
        if key.is_some_and(|key| key.as_str() != MarkRoot::Link.as_str()) {
            return Vec::new();
        }
        vec![ProseEvent::LinksUpdated {
            links: crate::logic::document::link::links(&self.doc, &self.roots),
        }]
    }

    /// Remove one mark from a range.
    pub(super) fn remove_mark(
        &mut self,
        id: &TreeID,
        range: Span<DocChar>,
        key: &MarkKey,
    ) -> ProseOutcome {
        let Some(body) = self.body_of(id) else {
            return Self::err_no_block(id);
        };
        if !mark::is_registered(key) {
            return ProseOutcome::refused(ProseRefusal::UnknownMark(key.clone()));
        }
        if mark::is_owned_anchor(key) {
            return ProseOutcome::refused(ProseRefusal::AnchorKey(key.clone()));
        }
        let span = ordered(range);
        let (start, end) = (span.start.to_usize(), span.end.to_usize());
        if end > body.len_unicode() || start == end {
            return Self::err_bad_range();
        }
        if let Err(e) = body.unmark(start..end, key.as_str()) {
            return Self::err_write(e);
        }
        self.commit_with(self.links_touched(Some(key)))
    }

    /// Remove every formatting mark from a range.
    ///
    /// The formatting keys alone (`ambre-spec-prose-schema.md section 3`). A
    /// comment, a suggestion, a footnote and a cross reference are anchors
    /// rather than formatting, and each has a feature that owns its removal.
    pub(super) fn clear_inline_marks(&mut self, id: &TreeID, range: Span<DocChar>) -> ProseOutcome {
        let Some(body) = self.body_of(id) else {
            return Self::err_no_block(id);
        };
        let span = ordered(range);
        let (start, end) = (span.start.to_usize(), span.end.to_usize());
        if end > body.len_unicode() || start == end {
            return Self::err_bad_range();
        }
        for root in mark::FORMATTING_KEYS {
            let key = root.as_str();
            if let Err(e) = body.unmark(start..end, key) {
                tracing::warn!("Prose: the text refused to clear the mark {key}: {e:?}");
            }
        }
        self.commit_with(self.links_touched(None))
    }

    /// One block's text, run by run, each with the style the cascade resolves
    /// for it (`PROSE-FEAT-311`).
    ///
    /// The read the view draws from, and the one a test asserts on. It writes
    /// nothing: the resolution is a read of the marks, the block and the
    /// document defaults.
    #[must_use]
    pub fn resolved_runs(&self, id: &BlockId) -> Vec<(String, ResolvedStyle)> {
        let tree = document::blocks(&self.doc);
        let context = BlockContext {
            block_type: document::block_type_of(&tree, &tree_id(*id))
                .unwrap_or(BlockType::Paragraph),
            heading_level: document::heading_level_of(&tree, &tree_id(*id))
                .map(document::StoredLevel::clamped),
        };
        let defaults = document::read_defaults(&self.doc, &self.roots);
        let named = document::sheet::style_of_block(&tree, &tree_id(*id));
        let Some(LoroValue::List(runs)) = self.marks_of(id) else {
            return Vec::new();
        };
        runs.iter()
            .filter_map(|run| {
                let LoroValue::Map(fields) = run else {
                    return None;
                };
                let Some(LoroValue::String(text)) = fields.get(RUN_TEXT) else {
                    return None;
                };
                Some((
                    text.to_string(),
                    resolve(
                        &document::sheet::styled_marks(
                            &marks_of_run(run),
                            named.as_ref(),
                            &defaults.styles,
                        ),
                        context,
                        &defaults,
                    ),
                ))
            })
            .collect()
    }

    /// The marks a range carries, as the rich-text value Loro answers with.
    /// A read for a test and for the toolbar's own state.
    #[must_use]
    pub fn marks_of(&self, id: &BlockId) -> Option<loro::LoroValue> {
        self.body_of(&tree_id(*id))
            .map(|body| body.get_richtext_value())
    }
}

impl ProseState {
    /// The marks a selection carries, one state per control of the format
    /// bar (`PROSE-UI-054`). It writes nothing (`PROSE-UI-099`).
    ///
    /// A key carried by some of the selected text and not all of it is
    /// mixed, whichever end carries it (`PROSE-UI-096`).
    pub(super) fn read_marks(
        &self,
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
    ) -> ProseOutcome {
        let mut fold = MarkFold::default();
        let sheet = document::sheet::read_sheet(&self.doc, &self.roots);
        let defaults = document::read_defaults(&self.doc, &self.roots);
        let tree = document::blocks(&self.doc);
        for (block, span) in self.block_spans(anchor, focus) {
            // The paragraph's own setting, else its named style's
            // (`PROSE-164`).
            let lone_lines = crate::logic::layout::effective::EffectiveStyle::resolve(
                &defaults,
                &tree,
                &tree_id(block),
                ambre_core::Weight::Regular,
            )
            .lone_lines;
            fold.take_drop_cap(self.drop_cap_of(&block));
            fold.take_block(
                &self.paragraph_style_of(&block),
                lone_lines,
                self.paragraph_kind_of(&block),
                self.style_of(&block)
                    .filter(|style| sheet.get(style).is_some()),
            );
            let Some(LoroValue::List(runs)) = self.marks_of(&block) else {
                continue;
            };
            // An empty block names the look of its paragraph mark.
            if runs.is_empty() {
                let look = document::read_mark_look(&document::blocks(&self.doc), &tree_id(block));
                if !look.is_empty() {
                    fold.take(&look);
                }
                continue;
            }
            let mut at = Pos::<DocChar>::ZERO;
            for run in runs.iter() {
                let LoroValue::Map(fields) = run else {
                    continue;
                };
                let Some(LoroValue::String(text)) = fields.get(RUN_TEXT) else {
                    continue;
                };
                let len = ambre_core::char_len(text).as_axis::<DocChar>();
                let covered = span.end.min(at + len).len_from(span.start.max(at));
                // A caret reads the run before it, or the first run at the
                // start of the block, as typing there would extend it.
                let caret = span.is_empty()
                    && !len.is_zero()
                    && ((span.start > at && span.start <= at + len)
                        || (span.start == Pos::<DocChar>::ZERO && at == Pos::<DocChar>::ZERO));
                if !covered.is_zero() || caret {
                    fold.take(&marks_of_run(run));
                }
                at += len;
            }
        }
        let mut marks = fold.finish();
        marks.values.styles = style_choices(&sheet);
        (marks.values.used_inks, marks.values.used_highlights) = self.used_colours();
        (marks.values.used_bullets, marks.values.used_numberings) = self.used_markers();
        let mut outcome = ProseOutcome::nothing();
        outcome.display.push(ProseEvent::SelectionMarks {
            anchor,
            focus,
            marks: Box::new(marks),
        });
        outcome
    }

    /// The text colours and the highlights the document holds, each in the
    /// order the text first shows it. Each list fills a row of the picker at
    /// most.
    fn used_colours(&self) -> (Vec<ambre_core::Rgba>, Vec<ambre_core::Rgba>) {
        /// The colours of one row of the picker.
        const ROW: usize = 10;
        let (mut inks, mut highlights) = (Vec::new(), Vec::new());
        let keep = |list: &mut Vec<ambre_core::Rgba>, raw: Option<&LoroValue>| {
            if let Some(LoroValue::String(raw)) = raw
                && let Ok(colour) = mark::parse_color(raw)
                && list.len() < ROW
                && !list.contains(&colour)
            {
                list.push(colour);
            }
        };
        for id in self.document_order() {
            let Some(body) = self.body_of(&id) else {
                continue;
            };
            let LoroValue::List(runs) = body.get_richtext_value() else {
                continue;
            };
            for run in runs.iter() {
                let LoroValue::Map(fields) = run else {
                    continue;
                };
                let Some(LoroValue::Map(marks)) = fields.get(RUN_MARKS) else {
                    continue;
                };
                keep(&mut inks, marks.get(MarkRoot::Ink.as_str()));
                keep(&mut highlights, marks.get(MarkRoot::Highlight.as_str()));
            }
            if inks.len() >= ROW && highlights.len() >= ROW {
                break;
            }
        }
        (inks, highlights)
    }

    /// The bullets and the numberings the document's list items draw, each
    /// once, in the order of the text. Each list fills a row of the marker
    /// menus at most.
    fn used_markers(
        &self,
    ) -> (
        Vec<crate::message::ListMarker>,
        Vec<(crate::message::OrderedStyle, crate::message::ListMarker)>,
    ) {
        const ROW: usize = 5;
        let tree = document::blocks(&self.doc);
        let (mut bullets, mut numberings) = (Vec::new(), Vec::new());
        for id in self.document_order() {
            let Some(style) = document::list_style_of(&tree, &id) else {
                continue;
            };
            let marker = document::read_paragraph_style(&tree, &id)
                .list_marker
                .unwrap_or_default();
            match style {
                crate::message::ListStyle::Bullet => {
                    let bullet = crate::message::ListMarker {
                        before: Some(marker.before.unwrap_or('\u{2022}')),
                        after: None,
                    };
                    if bullets.len() < ROW && !bullets.contains(&bullet) {
                        bullets.push(bullet);
                    }
                }
                crate::message::ListStyle::Ordered(ordered) => {
                    let marker = if marker == crate::message::ListMarker::default() {
                        crate::message::ListMarker {
                            before: None,
                            after: Some('.'),
                        }
                    } else {
                        marker
                    };
                    if numberings.len() < ROW && !numberings.contains(&(ordered, marker)) {
                        numberings.push((ordered, marker));
                    }
                }
                crate::message::ListStyle::Todo(_) => {}
            }
            if bullets.len() >= ROW && numberings.len() >= ROW {
                break;
            }
        }
        (bullets, numberings)
    }

    /// What the paragraph style control names a block, or `None` for a
    /// block it does not name: a code block, a table.
    fn paragraph_kind_of(&self, block: &BlockId) -> Option<crate::message::ParagraphKind> {
        use crate::message::ParagraphKind;
        Some(match self.block_type_of(block)? {
            BlockType::Heading => ParagraphKind::Heading(self.heading_level_of(block).map_or(
                crate::message::HeadingLevel::H1,
                document::StoredLevel::clamped,
            )),
            BlockType::ListItem => ParagraphKind::List(self.list_style_of(block)?),
            BlockType::Paragraph => {
                if self
                    .style_of(block)
                    .and_then(|s| document::BuiltInStyle::of(&s))
                    == Some(document::BuiltInStyle::Quote)
                {
                    ParagraphKind::Quote
                } else {
                    ParagraphKind::Body
                }
            }
            _ => return None,
        })
    }

    /// Apply or remove one mark over every block a selection covers, in one
    /// commit: one gesture is one undo item. A key the bar does not name is
    /// refused, since only a presence mark needs no value.
    pub(super) fn format_selection(
        &mut self,
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        key: &MarkKey,
        action: crate::message::MarkAction,
    ) -> ProseOutcome {
        // The whole key, not its root: `b:x` names no control of the bar.
        if !mark::MarkRoot::exactly(key).is_some_and(|root| BAR_KEYS.contains(&root)) {
            return ProseOutcome::refused(ProseRefusal::UnknownMark(key.clone()));
        }
        let spans: Vec<_> = self
            .selected_spans(anchor, focus)
            .into_iter()
            .filter(|(_, span)| !span.is_empty())
            .collect();
        if spans.is_empty() {
            return Self::err_bad_range();
        }
        for (block, range) in spans {
            let span = ordered(range);
            let (start, end) = (span.start.to_usize(), span.end.to_usize());
            let Some(body) = self.body_of(&tree_id(block)) else {
                return Self::err_no_block(&tree_id(block));
            };
            if end > body.len_unicode() {
                return Self::err_bad_range();
            }
            let written = match action {
                crate::message::MarkAction::Apply => body.mark(start..end, key.as_str(), ""),
                crate::message::MarkAction::Remove => body.unmark(start..end, key.as_str()),
            };
            if let Err(e) = written {
                return Self::err_write(e);
            }
        }
        self.commit_with(Vec::new())
    }

    /// Remove every formatting mark over every block a selection covers, in
    /// one commit: one gesture is one undo item (`PROSE-UI-254`).
    pub(super) fn clear_selection_marks(
        &mut self,
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
    ) -> ProseOutcome {
        let spans: Vec<_> = self
            .selected_spans(anchor, focus)
            .into_iter()
            .filter(|(_, span)| !span.is_empty())
            .collect();
        if spans.is_empty() {
            return Self::err_bad_range();
        }
        for (block, range) in spans {
            let span = ordered(range);
            let (start, end) = (span.start.to_usize(), span.end.to_usize());
            let Some(body) = self.body_of(&tree_id(block)) else {
                return Self::err_no_block(&tree_id(block));
            };
            if end > body.len_unicode() {
                return Self::err_bad_range();
            }
            for root in mark::FORMATTING_KEYS {
                if let Err(e) = body.unmark(start..end, root.as_str()) {
                    return Self::err_write(e);
                }
            }
        }
        self.commit_with(self.links_touched(None))
    }

    /// The spans of the blocks a block property reaches, in document order.
    ///
    /// A selection that ends at the start of a block selects no character of
    /// it, so that block is left out. A selection with no character at all
    /// keeps the block of its caret.
    pub(super) fn block_spans(
        &self,
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
    ) -> Vec<(BlockId, Span<DocChar>)> {
        let spans = self.selected_spans(anchor, focus);
        let any_text = spans.iter().any(|(_, span)| !span.is_empty());
        spans
            .into_iter()
            .filter(|(_, span)| !any_text || !span.is_empty())
            .collect()
    }

    pub(super) fn selected_spans(
        &self,
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
    ) -> Vec<(BlockId, Span<DocChar>)> {
        if anchor.0 == focus.0 {
            let (a, b) = (anchor.1.min(focus.1), anchor.1.max(focus.1));
            return vec![(anchor.0, Span::<DocChar>::new(a, b))];
        }
        let order = self.document_order();
        let at = |spot: (BlockId, Pos<DocChar>)| order.iter().position(|id| *id == tree_id(spot.0));
        let (Some(a), Some(f)) = (at(anchor), at(focus)) else {
            return Vec::new();
        };
        let ((head, head_at), (tail, tail_at)) = if a <= f {
            ((anchor, a), (focus, f))
        } else {
            ((focus, f), (anchor, a))
        };
        order
            .get(head_at..=tail_at)
            .unwrap_or_default()
            .iter()
            .filter_map(|id| {
                let len = Len::<DocChar>::of(self.body_of(id)?.len_unicode()).as_end();
                let block = crate::logic::outcome::block_id(*id);
                let start = if block == head.0 {
                    head.1
                } else {
                    Pos::<DocChar>::ZERO
                };
                let end = if block == tail.0 { tail.1 } else { len };
                Some((block, Span::<DocChar>::new(start, end.min(len))))
            })
            .collect()
    }
}

/// The paragraph styles of `sheet`, as the paragraph style list offers
/// them: each under its name, or its id when it has none (`PROSE-UI-397`).
fn style_choices(sheet: &document::sheet::StyleSheet) -> Vec<crate::message::StyleChoice> {
    sheet
        .iter()
        .filter(|(_, style)| style.kind == document::sheet::StyleKind::Paragraph)
        .map(|(id, style)| crate::message::StyleChoice {
            id: id.clone(),
            name: ambre_core::Redacted::new(
                style
                    .name
                    .as_ref()
                    .map_or_else(|| id.as_str().to_owned(), |name| name.as_str().to_owned()),
            ),
        })
        .collect()
}

/// The seven on-or-off keys of the format bar and the context panel, in the
/// order of [`ActiveMarks`].
const BAR_KEYS: [MarkRoot; 7] = [
    MarkRoot::Bold,
    MarkRoot::Italic,
    MarkRoot::Underline,
    MarkRoot::Strike,
    MarkRoot::Code,
    MarkRoot::Superscript,
    MarkRoot::Subscript,
];

/// What the values folded so far say of one property: none yet, one, or
/// two that disagree.
#[derive(Clone, Debug, Default, PartialEq)]
enum Fold<T> {
    #[default]
    Unseen,
    One(T),
    Mixed,
}

impl<T: PartialEq> Fold<T> {
    /// The fold once one more value is taken in.
    fn with(self, value: T) -> Self {
        match self {
            Self::Unseen => Self::One(value),
            Self::One(held) if held == value => Self::One(held),
            _ => Self::Mixed,
        }
    }

    /// The reading the panel shows. A fold that saw nothing reads `empty`.
    fn reading(self, empty: T) -> Reading<T> {
        match self {
            Self::Unseen => Reading::Uniform(empty),
            Self::One(value) => Reading::Uniform(value),
            Self::Mixed => Reading::Mixed,
        }
    }
}

/// The value of each property over the selected runs and blocks.
#[derive(Default)]
struct ValueFold {
    font_family: Fold<Option<ambre_core::FontFamily>>,
    font_size: Fold<Option<ambre_core::FontSize>>,
    color: Fold<Option<ambre_core::Rgba>>,
    highlight: Fold<Option<ambre_core::Rgba>>,
    align: Fold<crate::message::Align>,
    line_height: Fold<Option<crate::message::LineHeight>>,
    indent_left: Fold<PrintLength<Pt>>,
    indent_first: Fold<PrintLength<Pt>>,
    lone_lines: Fold<crate::message::LoneLines>,
    kind: Fold<Option<crate::message::ParagraphKind>>,
    named: Fold<Option<crate::message::StyleId>>,
    list_marker: Fold<Option<crate::message::ListMarker>>,
    drop_cap: Fold<Option<crate::message::DropCap>>,
}

impl ValueFold {
    fn finish(self) -> SelectionValues {
        let empty = SelectionValues::default();
        SelectionValues {
            font_family: self.font_family.reading(None),
            font_size: self.font_size.reading(None),
            color: self.color.reading(None),
            highlight: self.highlight.reading(None),
            align: self.align.reading(crate::message::Align::Left),
            line_height: self.line_height.reading(None),
            indent_left: self.indent_left.reading(PrintLength::<Pt>::ZERO),
            indent_first: self.indent_first.reading(PrintLength::<Pt>::ZERO),
            lone_lines: self.lone_lines.reading(crate::message::LoneLines::Guarded),
            kind: match self.kind {
                Fold::Unseen => empty.kind,
                other => other.reading(None),
            },
            named: self.named.reading(None),
            styles: Vec::new(),
            used_inks: Vec::new(),
            used_highlights: Vec::new(),
            list_marker: self.list_marker.reading(None),
            used_bullets: Vec::new(),
            used_numberings: Vec::new(),
            drop_cap: self.drop_cap.reading(None),
        }
    }
}

/// What the runs folded so far say of one bar key. The bar reads whether
/// some run carries the key and whether some run lacks it, never how many.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum KeySeen {
    /// No run folded yet.
    #[default]
    Unseen,
    /// Every run folded carries the key.
    AllOn,
    /// No run folded carries the key.
    AllOff,
    /// Some runs carry the key and some lack it.
    Mixed,
}

impl KeySeen {
    /// What the fold says once one more run, which carries the key or not,
    /// is folded in.
    fn with(self, carried: bool) -> Self {
        match (self, carried) {
            (Self::Unseen | Self::AllOn, true) => Self::AllOn,
            (Self::Unseen | Self::AllOff, false) => Self::AllOff,
            _ => Self::Mixed,
        }
    }

    /// The state the bar shows for the key.
    fn state(self) -> TriState {
        match self {
            Self::Unseen | Self::AllOff => TriState::Off,
            Self::AllOn => TriState::On,
            Self::Mixed => TriState::Mixed,
        }
    }
}

/// What the selected runs carry, run by run.
#[derive(Default)]
struct MarkFold {
    /// Per bar key: whether the runs carry it.
    seen: [KeySeen; 7],
    /// The link every run carries so far: `None` before the first run, and
    /// `Some(None)` once two runs disagree or one carries none.
    link: Option<Option<ambre_core::LinkUrl>>,
    /// The value of each property the context panel edits.
    values: ValueFold,
}

impl MarkFold {
    /// Take in one block of the selection: its paragraph properties and
    /// its kind.
    fn take_block(
        &mut self,
        paragraph: &crate::message::ParagraphStyle,
        lone_lines: crate::message::LoneLines,
        kind: Option<crate::message::ParagraphKind>,
        named: Option<crate::message::StyleId>,
    ) {
        let v = &mut self.values;
        v.lone_lines = std::mem::take(&mut v.lone_lines).with(lone_lines);
        v.named = std::mem::take(&mut v.named).with(named);
        v.align = std::mem::take(&mut v.align)
            .with(paragraph.align.unwrap_or(crate::message::Align::Left));
        v.line_height = std::mem::take(&mut v.line_height).with(paragraph.line_height);
        v.indent_left = std::mem::take(&mut v.indent_left)
            .with(paragraph.indent_left.unwrap_or(PrintLength::<Pt>::ZERO));
        v.indent_first = std::mem::take(&mut v.indent_first)
            .with(paragraph.indent_first.unwrap_or(PrintLength::<Pt>::ZERO));
        v.kind = std::mem::take(&mut v.kind).with(kind);
        v.list_marker = std::mem::take(&mut v.list_marker).with(paragraph.list_marker);
    }

    /// Take in the drop cap of one block of the selection
    /// (`PROSE-UI-447`).
    fn take_drop_cap(&mut self, cap: Option<crate::message::DropCap>) {
        let v = &mut self.values;
        v.drop_cap = std::mem::take(&mut v.drop_cap).with(cap);
    }

    fn take(&mut self, marks: &BTreeMap<MarkKey, Opaque<StoredMarkValues>>) {
        let get = |root: MarkRoot| marks.get(root.as_str()).map(Opaque::as_str);
        let v = &mut self.values;
        v.font_family = std::mem::take(&mut v.font_family).with(
            get(MarkRoot::FontFamily)
                .filter(|family| !family.is_empty())
                .map(ambre_core::FontFamily::from_label),
        );
        v.font_size = std::mem::take(&mut v.font_size)
            .with(get(MarkRoot::FontSize).and_then(mark::read_font_size));
        v.color = std::mem::take(&mut v.color)
            .with(get(MarkRoot::Ink).and_then(|raw| mark::parse_color(raw).ok()));
        v.highlight = std::mem::take(&mut v.highlight)
            .with(get(MarkRoot::Highlight).and_then(|raw| mark::parse_color(raw).ok()));
        for (key, seen) in BAR_KEYS.iter().zip(self.seen.iter_mut()) {
            *seen = seen.with(marks.contains_key(key.as_str()));
        }
        let this = marks
            .get(MarkRoot::Link.as_str())
            .map(|value| ambre_core::LinkUrl::new(value.as_str().to_owned()));
        self.link = match self.link.take() {
            None => Some(this),
            Some(held) if held == this => Some(held),
            Some(_) => Some(None),
        };
    }

    fn finish(self) -> ActiveMarks {
        let [
            bold,
            italic,
            underline,
            strikethrough,
            code,
            superscript,
            subscript,
        ] = self.seen.map(KeySeen::state);
        ActiveMarks {
            bold,
            italic,
            underline,
            strikethrough,
            code,
            superscript,
            subscript,
            link: self.link.flatten(),
            values: self.values.finish(),
        }
    }
}

/// The field Loro nests a run's marks under. Its naming, not the schema's.
const RUN_MARKS: &str = "attributes";

/// The field Loro carries a run's characters under.
const RUN_TEXT: &str = "insert";

/// The refusal a value error is reported as.
///
/// The engine's refusal set is what the view reads, and the value error is the
/// reason behind one of its variants.
fn refused_as(key: &MarkKey, value: Option<&str>, error: &mark::MarkValueError) -> ProseRefusal {
    match error {
        mark::MarkValueError::UnknownKey(key) => ProseRefusal::UnknownMark(key.clone()),
        _ => ProseRefusal::BadMarkValue {
            key: key.clone(),
            value: value.unwrap_or_default().to_owned(),
        },
    }
}

/// One run's marks, as the cascade reads them.
///
/// A run Loro carries no mark field for carries no mark, which is an empty set
/// rather than a missing one.
fn marks_of_run(fields: &LoroValue) -> BTreeMap<MarkKey, Opaque<StoredMarkValues>> {
    let LoroValue::Map(fields) = fields else {
        return BTreeMap::new();
    };
    let Some(LoroValue::Map(marks)) = fields.get(RUN_MARKS) else {
        return BTreeMap::new();
    };
    // One insert per mark, not `collect`. A collect into a map sorts
    // the pairs first, and that stable sort is one more large function in Main
    // (`ambre-spec-budgets.md section 5`).
    let mut out = BTreeMap::new();
    for (key, value) in marks.iter() {
        let stored = match value {
            LoroValue::String(text) => Opaque::<StoredMarkValues>::new(text.to_string()),
            _ => Opaque::<StoredMarkValues>::default(),
        };
        out.insert(MarkKey::new(key.clone()), stored);
    }
    out
}

/// The two ends of a range, smaller first.
fn ordered(range: Span<DocChar>) -> Span<DocChar> {
    let (a, b) = (range.start, range.end);
    if a <= b {
        range
    } else {
        Span::<DocChar>::new(b, a)
    }
}

/// The unit tests of the `marks` module.
#[cfg(test)]
#[path = "marks_tests.rs"]
pub(crate) mod tests;
