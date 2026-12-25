//! The format of a text, taken and laid on another
//! (`features/ambre-spec-prose-inline-styles.md section 1.6`).
//!
//! The take reads values, never a place. A peer that deletes the source
//! between the two gestures therefore changes no lay (`PROSE-FEAT-466`).

use loro::{LoroTree, TreeID};

use crate::logic::document;
use crate::logic::document::BuiltInStyle;
use crate::logic::document::mark::{self, MarkRoot};
use crate::logic::document::sheet::{StyleKind, StyleMarks, StyleSheet};
use crate::logic::document::style::{BlockContext, StoredMarkValues, resolve};
use crate::logic::outcome::{ProseOutcome, tree_id};
use crate::message::{
    BlockId, BlockType, DocChar, FormatStep, ListStyle, ParagraphField, ParagraphKind,
    ParagraphStyle, StyleId, TabStop, TodoMark,
};
use ambre_core::crdt::CrdtName as _;
use ambre_core::index::Pos;
use ambre_core::{Opaque, Weight};

use super::ProseState;
use super::selection::type_of;
use super::styles::{fields_set, kind_of};

/// What a run shows, each default of its block made a mark.
struct Look {
    /// Every mark but the weight, whose two keys the reader skips.
    marks: StyleMarks,
    /// Apart, since the block can give it with no mark.
    weight: Weight,
}

impl Look {
    /// The value of `root` in the run, or `None` when it lacks it. `on` is
    /// the value of a mark that takes none.
    fn value<'a>(
        &'a self,
        root: MarkRoot,
        on: &'a Opaque<StoredMarkValues>,
    ) -> Option<&'a Opaque<StoredMarkValues>> {
        let weight = match root {
            MarkRoot::Bold => Weight::Bold,
            MarkRoot::Regular => Weight::Regular,
            _ => return self.marks.get(root.as_str()),
        };
        (self.weight == weight).then_some(on)
    }
}

/// The format a take read, with no reference to the text it came from.
pub(super) struct CopiedFormat {
    /// What the first character shows.
    look: Look,
    /// The character style the first character names.
    character: Option<StyleId>,
    /// The paragraph half, when the selection held a whole paragraph
    /// (`PROSE-FEAT-463`).
    paragraph: Option<CopiedParagraph>,
}

/// The paragraph half of a copied format.
struct CopiedParagraph {
    /// The kind. An item that its style numbers reads as body, since the
    /// style brings the numbering back.
    kind: ParagraphKind,
    /// The style of the document the paragraph names.
    named: Option<StyleId>,
    /// The settings the paragraph holds itself, over its style.
    own: ParagraphStyle,
    stops: Vec<TabStop>,
}

impl ProseState {
    /// Take the format of a selection, or lay the last one taken
    /// (`PROSE-FEAT-461`).
    pub(super) fn copy_format(
        &mut self,
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        step: FormatStep,
    ) -> ProseOutcome {
        match step {
            FormatStep::Take => {
                self.copied_format = self.format_at(anchor, focus);
                ProseOutcome::nothing()
            }
            FormatStep::Lay => {
                let Some(copied) = self.copied_format.take() else {
                    return ProseOutcome::nothing();
                };
                let written = self.lay_format(anchor, focus, &copied);
                // Kept: a second lay writes the same format.
                self.copied_format = Some(copied);
                match written {
                    Ok(()) => self.commit_with(Vec::new()),
                    Err(refused) => refused,
                }
            }
        }
    }

    /// The format of the first character a selection covers, or of the text
    /// a caret would extend (`PROSE-FEAT-462`).
    fn format_at(
        &self,
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
    ) -> Option<CopiedFormat> {
        let (block, span) = self.block_spans(anchor, focus).into_iter().next()?;
        let id = tree_id(block);
        let tree = document::blocks(&self.doc);
        let len = self.body_of(&id)?.len_unicode();
        let direct = if len == 0 {
            document::read_mark_look(&tree, &id)
        } else {
            self.first_char_marks(block, span)
        };
        let whole =
            !span.is_empty() && span.start == Pos::<DocChar>::ZERO && span.end.to_usize() >= len;
        let sheet = document::sheet::read_sheet(&self.doc, &self.roots);
        Some(CopiedFormat {
            look: self.look_of(&direct, &tree, &id, &sheet),
            character: document::sheet::character_style_of(&direct),
            paragraph: whole
                .then(|| self.paragraph_kind_of(&block))
                .flatten()
                .map(|kind| CopiedParagraph {
                    kind: match kind {
                        ParagraphKind::List(_)
                            if !document::sheet::has_own_list_kind(&tree, &id) =>
                        {
                            ParagraphKind::Body
                        }
                        // A copied item is a new thing to do.
                        ParagraphKind::List(ListStyle::Todo(_)) => {
                            ParagraphKind::List(ListStyle::Todo(TodoMark::Open))
                        }
                        kind => kind,
                    },
                    named: self
                        .style_of(&block)
                        .filter(|style| BuiltInStyle::of(style).is_none()),
                    own: document::read_paragraph_style(&tree, &id),
                    stops: document::read_tab_stops(&tree, &id),
                }),
        })
    }

    /// What a run that carries `direct` shows in block `id`, as marks. The
    /// size, the font and the weight of the block are named, so the look
    /// reads the same in a block of another kind.
    fn look_of(
        &self,
        direct: &StyleMarks,
        tree: &LoroTree,
        id: &TreeID,
        sheet: &StyleSheet,
    ) -> Look {
        let named = document::sheet::style_of_block(tree, id);
        let mut look = document::sheet::styled_marks(direct, named.as_ref(), sheet);
        let mut block_type = document::block_type_of(tree, id).unwrap_or(BlockType::Paragraph);
        if block_type == BlockType::CodeBlock {
            // The code mark brings the font of a code text with it.
            put(&mut look, MarkRoot::Code, Opaque::new(String::new()));
            block_type = BlockType::Paragraph;
        }
        let context = BlockContext {
            block_type,
            heading_level: document::heading_level_of(tree, id).map(document::StoredLevel::clamped),
        };
        let defaults = document::read_defaults(&self.doc, &self.roots);
        let shown = resolve(&look, context, &defaults);
        // A bold mark wins over a regular one, and a regular one over the
        // weight of the block (`PROSE-IO-161`).
        let regular = look.contains_key(MarkRoot::Regular.as_str())
            && !look.contains_key(MarkRoot::Bold.as_str());
        let weight = if regular { Weight::Regular } else { shown.bold };
        put(
            &mut look,
            MarkRoot::FontSize,
            Opaque::new(mark::canonical_number(shown.font_size)),
        );
        if let Some(family) = &shown.font_family {
            put(
                &mut look,
                MarkRoot::FontFamily,
                Opaque::new(family.label().to_owned()),
            );
        }
        Look {
            marks: look,
            weight,
        }
    }

    /// Write `copied` over each paragraph, heading and list item a selection
    /// covers. A code block, a picture and a table among them stay as they
    /// are (`PROSE-FEAT-465`). The caller commits.
    fn lay_format(
        &self,
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        copied: &CopiedFormat,
    ) -> Result<(), ProseOutcome> {
        let tree = document::blocks(&self.doc);
        let sheet = document::sheet::read_sheet(&self.doc, &self.roots);
        let targets = self.styled_blocks(anchor, focus);
        if let Some(paragraph) = &copied.paragraph {
            // A style deleted since the take is named no more. Its look
            // stays, through the marks.
            let named = paragraph
                .named
                .as_ref()
                .filter(|style| kind_of(&sheet, style) == Some(StyleKind::Paragraph));
            let numbering = named
                .filter(|_| paragraph.kind == ParagraphKind::Body)
                .and_then(|style| sheet.numbering_of(style));
            let kind = numbering.map_or(paragraph.kind, ParagraphKind::List);
            Self::check_nesting(&tree, &targets, type_of(kind))?;
            for (id, _) in &targets {
                Self::release_children(&tree, id, kind)
                    .and_then(|()| Self::write_kind(&tree, id, kind))
                    .and_then(|()| match named {
                        Some(style) => Self::write_style_kind(&tree, id, style, numbering),
                        None => Ok(()),
                    })
                    .and_then(|()| write_settings(&tree, id, paragraph))
                    .map_err(Self::err_write)?;
            }
        }
        let character = copied
            .character
            .as_ref()
            .filter(|style| kind_of(&sheet, style) == Some(StyleKind::Character))
            .map(|style| Opaque::new(style.as_str().to_owned()));
        let mut styled = StyleMarks::new();
        if let Some(style) = &character {
            put(&mut styled, MarkRoot::CharStyle, style.clone());
        }
        let on = Opaque::new(String::new());
        for (id, span) in targets {
            if span.is_empty() {
                continue;
            }
            // A mark says only what the block and its styles do not, so the
            // text follows a later edit of its style.
            let base = self.look_of(&styled, &tree, &id, &sheet);
            let writes: Vec<_> = mark::FORMATTING_KEYS
                .into_iter()
                .filter(|root| *root != MarkRoot::Link)
                .map(|root| {
                    let value = if root == MarkRoot::CharStyle {
                        character.as_ref()
                    } else {
                        let wanted = copied.look.value(root, &on);
                        wanted.filter(|_| wanted != base.value(root, &on))
                    };
                    (root, value)
                })
                .collect();
            self.write_span(&id, span, &writes)?;
        }
        Ok(())
    }
}

/// Name `value` under `root` in a look.
fn put(look: &mut StyleMarks, root: MarkRoot, value: Opaque<StoredMarkValues>) {
    look.insert(root.key(), value);
}

/// Give block `id` the settings and the tab stops of `paragraph`, and take
/// off each one it lacks.
fn write_settings(
    tree: &LoroTree,
    id: &TreeID,
    paragraph: &CopiedParagraph,
) -> Result<(), document::WriteError> {
    let node = document::node_of(tree, id).ok_or(document::WriteError::Refused(
        document::RefusalCause::BlockVanished,
    ))?;
    let own = &paragraph.own;
    let kept = fields_set(own);
    for field in ParagraphField::ALL {
        if !kept.contains(&field) {
            document::sheet::delete_key(&node, document::sheet::field_key(field))?;
        }
    }
    if own.list_marker.is_none() {
        document::sheet::delete_key(&node, document::NodeKey::ListMarker)?;
    }
    let held = document::read_paragraph_style(tree, id);
    document::write_paragraph_style(&node, &document::changed_paragraph_style(&held, own))?;
    let held = document::read_tab_stops(tree, id);
    for stop in held.iter().filter(|stop| !paragraph.stops.contains(stop)) {
        document::write_tab_stop(&node, Some(stop.position), None)?;
    }
    for stop in paragraph.stops.iter().filter(|stop| !held.contains(stop)) {
        document::write_tab_stop(&node, None, Some(*stop))?;
    }
    Ok(())
}

/// The unit tests of the `format_copy` module.
#[cfg(test)]
#[path = "format_copy_tests.rs"]
mod tests;
