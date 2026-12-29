//! What a run of text shows: its marks, over those of its styles, over what
//! its block gives (`features/ambre-spec-prose-toolbar.md section 3`).
//!
//! The panel reads it, and a press on Bold writes against it. Over a style
//! that gives the bold, the regular weight is a mark of its own.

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
fn completed(
    mut marks: StyleMarks,
    context: BlockContext,
    built_in: Option<BuiltInStyle>,
    defaults: &DocDefaults,
) -> StyleMarks {
    let shown = resolve(&marks, context, defaults);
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
    // The quote is italic by its built-in, not by a mark (`PROSE-UI-263`).
    if shown.italic == Slant::Italic || built_in == Some(BuiltInStyle::Quote) {
        put(MarkRoot::Italic, String::new());
    }
    marks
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

/// The two marks of the weight. A text carries one at most, and none while its
/// styles give the weight it shows (`PROSE-FEAT-544`).
const WEIGHTS: [MarkRoot; 2] = [MarkRoot::Bold, MarkRoot::Regular];

/// Neighbouring runs that need the same mark of the weight.
struct Weighed {
    span: Span<DocChar>,
    /// The mark that shows the weight wanted, or none when the styles do.
    wanted: Option<MarkRoot>,
    /// The marks of the weight some run of them carries.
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
        if root == MarkRoot::Bold {
            return self.write_weight(id, span, action);
        }
        let on = Opaque::default();
        let value = (action == MarkAction::Apply).then_some(&on);
        self.write_span(id, span, &[(root, value)])
    }

    /// Set the weight of `span`, against what its styles and its block give.
    /// Bold off in a heading is a mark of its own, and bold back on takes
    /// that mark off (`PROSE-FEAT-544`).
    fn write_weight(
        &self,
        id: &TreeID,
        span: Span<DocChar>,
        action: MarkAction,
    ) -> Result<(), ProseOutcome> {
        let Some(body) = self.body_of(id) else {
            return Err(Self::err_no_block(id));
        };
        let (weight, mark) = match action {
            MarkAction::Apply => (Weight::Bold, MarkRoot::Bold),
            MarkAction::Remove => (Weight::Regular, MarkRoot::Regular),
        };
        let tree = document::blocks(&self.doc);
        let defaults = document::read_defaults(&self.doc, &self.roots);
        let span = super::marks::ordered(span);
        let mut at = span.start;
        let mut runs: Vec<Weighed> = Vec::new();
        for run in super::text::marked_runs(&body, span) {
            let end = at + ambre_core::char_len(&run.text).as_axis::<DocChar>();
            let mut direct = run.stored_marks();
            let carried: Vec<MarkRoot> = WEIGHTS
                .into_iter()
                .filter(|root| direct.remove(&root.key()).is_some())
                .collect();
            let given = marks_of_run(&direct, &tree, id, &defaults);
            let given = Weight::from_bool(given.contains_key(MarkRoot::Bold.as_str()));
            let wanted = (given != weight).then_some(mark);
            match runs.last_mut().filter(|last| last.wanted == wanted) {
                Some(last) => {
                    last.span.end = end;
                    last.carried.extend(carried);
                }
                None => runs.push(Weighed {
                    span: Span::<DocChar>::new(at, end),
                    wanted,
                    carried,
                }),
            }
            at = end;
        }
        let on = Opaque::default();
        for run in runs {
            let writes: Vec<_> = WEIGHTS
                .into_iter()
                .filter(|root| run.wanted == Some(*root) || run.carried.contains(root))
                .map(|root| (root, (run.wanted == Some(root)).then_some(&on)))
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
