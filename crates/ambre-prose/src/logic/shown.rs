//! What a run of text shows: its marks, over those of its styles, over what
//! its block gives (`features/ambre-spec-prose-toolbar.md section 3`).
//!
//! The panel reads it, and a press on Bold, Italic, Underline or Strike writes
//! against it. Over a style that gives one of them, off is a mark of its own.

use ambre_core::crdt::CrdtName as _;
use ambre_core::index::Span;
use ambre_core::{Flag as _, Opaque, Slant, Weight};
use loro::{LoroTree, TreeID};

use crate::logic::document::mark::{self, MarkRoot};
use crate::logic::document::sheet::{StyleMarks, StyleSheet, style_of_block, styled_marks};
use crate::logic::document::style::{BlockContext, resolve};
use crate::logic::document::{self, BuiltInStyle, DocDefaults};
use crate::logic::outcome::ProseOutcome;
use crate::message::{BlockType, DocChar, MarkAction, StyleId};

use super::ProseState;

/// `marks` with each value the block or the document gives named as a mark:
/// the size, the font, the weight and the slant (`PROSE-UI-747`).
pub(super) fn completed(
    mut marks: StyleMarks,
    context: BlockContext,
    built_in: Option<BuiltInStyle>,
    defaults: &DocDefaults,
) -> StyleMarks {
    let shown = resolve(&marks, context, defaults);
    let slant = slant_of(&marks, built_in);
    let mut put = |root: MarkRoot, value: String| {
        marks.insert(root.key(), Opaque::new(value));
    };
    put(MarkRoot::FontSize, mark::canonical_number(shown.font_size));
    if let Some(family) = &shown.font_family {
        put(MarkRoot::FontFamily, family.label().to_owned());
    }
    if shown.bold == Weight::Bold {
        put(MarkRoot::Bold, String::new());
    }
    if slant == Slant::Italic {
        put(MarkRoot::Italic, String::new());
    }
    marks
}

/// The slant a text of `marks` draws in. The quote is italic by its built-in,
/// not by a mark (`PROSE-UI-263`), so a mark turns it off
/// (`PROSE-FEAT-544`).
pub(super) fn slant_of(marks: &StyleMarks, built_in: Option<BuiltInStyle>) -> Slant {
    let has = |root: MarkRoot| marks.contains_key(root.as_str());
    let given = built_in == Some(BuiltInStyle::Quote) && !has(MarkRoot::Upright);
    Slant::from_bool(has(MarkRoot::Italic) || given)
}

/// What a text of style `style` shows, for the edit view of the style.
pub(super) fn marks_of_style(
    style: &StyleId,
    sheet: &StyleSheet,
    defaults: &DocDefaults,
) -> StyleMarks {
    let built_in = BuiltInStyle::of(style);
    let context = BlockContext::of_built_in(built_in);
    completed(sheet.marks_of(style), context, built_in, defaults)
}

/// What a run of block `id` that carries `direct` shows (`PROSE-UI-747`).
pub(super) fn marks_of_run(
    direct: &StyleMarks,
    tree: &LoroTree,
    id: &TreeID,
    defaults: &DocDefaults,
) -> StyleMarks {
    let named = style_of_block(tree, id);
    let context = BlockContext {
        block_type: document::block_type_of(tree, id).unwrap_or(BlockType::Paragraph),
        heading_level: document::heading_level_of(tree, id).map(document::StoredLevel::clamped),
    };
    completed(
        styled_marks(direct, named.as_ref(), &defaults.styles),
        context,
        document::style_of(tree, id).and_then(|style| BuiltInStyle::of(&style)),
        defaults,
    )
}

/// Neighbouring runs that need the same mark of one property.
struct Turned {
    span: Span<DocChar>,
    /// The mark that shows what is wanted, or none when the styles do.
    wanted: Option<MarkRoot>,
    /// The marks of the property some run of them carries.
    carried: Vec<MarkRoot>,
}

impl ProseState {
    /// Put one on-or-off mark over `span` of block `id`, or take it off. The
    /// caller commits.
    pub(super) fn write_flag(
        &self,
        id: &TreeID,
        span: Span<DocChar>,
        root: MarkRoot,
        action: MarkAction,
    ) -> Result<(), ProseOutcome> {
        if let Some(off) = root.off() {
            return self.write_turned(id, span, [root, off], action);
        }
        let on = Opaque::default();
        let value = (action == MarkAction::Apply).then_some(&on);
        self.write_span(id, span, &[(root, value)])
    }

    /// Turn the property of `pair` on or off over `span`, against what its
    /// styles and its block give. `pair` holds the mark that turns it on, then
    /// the one that turns it off. A text carries one of the two at most, and
    /// neither where its styles give what it shows. Bold off in a heading is a
    /// mark, and bold back on takes that mark off (`PROSE-FEAT-544`).
    fn write_turned(
        &self,
        id: &TreeID,
        span: Span<DocChar>,
        pair: [MarkRoot; 2],
        action: MarkAction,
    ) -> Result<(), ProseOutcome> {
        let Some(body) = self.body_of(id) else {
            return Err(Self::err_no_block(id));
        };
        let [on, off] = pair;
        let mark = match action {
            MarkAction::Apply => on,
            MarkAction::Remove => off,
        };
        let tree = document::blocks(&self.doc);
        let defaults = document::read_defaults(&self.doc, &self.roots);
        let span = super::marks::ordered(span);
        let mut at = span.start;
        let mut runs: Vec<Turned> = Vec::new();
        for run in super::text::marked_runs(&body, span) {
            let end = at + ambre_core::char_len(&run.text).as_axis::<DocChar>();
            let mut direct = run.stored_marks();
            let carried: Vec<MarkRoot> = pair
                .into_iter()
                .filter(|root| direct.remove(&root.key()).is_some())
                .collect();
            let given = marks_of_run(&direct, &tree, id, &defaults).contains_key(on.as_str());
            let wanted = (given != (mark == on)).then_some(mark);
            match runs.last_mut().filter(|last| last.wanted == wanted) {
                Some(last) => {
                    last.span.end = end;
                    last.carried.extend(carried);
                }
                None => runs.push(Turned {
                    span: Span::<DocChar>::new(at, end),
                    wanted,
                    carried,
                }),
            }
            at = end;
        }
        let present = Opaque::default();
        for run in runs {
            let writes: Vec<_> = pair
                .into_iter()
                .filter(|root| run.wanted == Some(*root) || run.carried.contains(root))
                .map(|root| (root, (run.wanted == Some(root)).then_some(&present)))
                .collect();
            self.write_span(id, run.span, &writes)?;
        }
        Ok(())
    }
}

/// The unit tests of the `shown` module.
#[cfg(test)]
#[path = "shown_tests.rs"]
mod tests;
