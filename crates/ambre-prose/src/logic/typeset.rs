//! The typographic form that takes the place of characters just typed
//! (`features/ambre-spec-prose-typographic-punctuation.md section 3`).

use loro::TreeID;

use crate::logic::document::{self, suggest};
use crate::logic::layout::effective::EffectiveStyle;
use crate::logic::layout::marked::{TextKind, kind_after, marked_text};
use crate::logic::outcome::{ProseOutcome, tree_id};
use crate::message::{DocChar, Typeset};
use ambre_core::index::{Pos, Span};

use super::ProseState;

impl ProseState {
    /// Put the form in place of the typed characters, in one undo step of its
    /// own (`PROSE-FEAT-479`).
    ///
    /// The view decides on the text it shows. The document may hold another
    /// text by now, or the place may be code. The typed characters then stay,
    /// and the view takes its drawing back. The person asked for no command,
    /// so there is none to refuse.
    pub(super) fn typeset(&mut self, typeset: &Typeset) -> ProseOutcome {
        let id = tree_id(typeset.block_id);
        let Some(body) = self.body_of(&id) else {
            return ProseOutcome::nothing();
        };
        let span = typeset.span();
        if span.is_empty() || !self.may_replace(&id, typeset) {
            return ProseOutcome::nothing();
        }
        if self.is_suggesting() {
            let proposed = self
                .propose_insert(&id, span.end, typeset.form)
                .and_then(|()| self.propose_delete((id, span.start), (id, span.end)));
            return match proposed {
                Ok(()) => self.commit_with(Vec::new()),
                Err(outcome) => outcome,
            };
        }
        let form = Span::<DocChar>::from_len(
            span.end,
            ambre_core::char_len(typeset.form).as_axis::<DocChar>(),
        );
        let written = body
            .insert(form.start.to_usize(), typeset.form)
            .map_err(document::WriteError::from)
            .and_then(|()| suggest::strip_inherited(&body, form))
            .and_then(|()| {
                let typed = span.to_usize_range();
                Ok(body.delete(typed.start, typed.len())?)
            });
        match written {
            Ok(()) => self.commit_with(Vec::new()),
            Err(e) => Self::err_write(e),
        }
    }

    /// Whether the text still holds the typed characters, outside code. Their
    /// block, their named style or a mark on the last of them makes them code.
    fn may_replace(&self, id: &TreeID, typeset: &Typeset) -> bool {
        let defaults = document::read_defaults(&self.doc, &self.roots);
        let tree = document::blocks(&self.doc);
        let style = EffectiveStyle::resolve(&defaults, &tree, id, ambre_core::Weight::Regular);
        let (text, marks) = marked_text(
            &document::get_block_text(&self.doc, id),
            &defaults.styles,
            None,
            &|_| None,
        );
        let byte =
            |at: Pos<DocChar>| ambre_core::char_to_byte(&text, at.as_axis::<ambre_core::Char>());
        let span = typeset.span();
        let (start, end) = (byte(span.start), byte(span.end));
        style.text_kind == TextKind::Prose
            && text.get(start.to_usize()..end.to_usize()) == Some(typeset.typed.as_str())
            && kind_after(&marks, end) == TextKind::Prose
    }
}

/// The unit tests of the `typeset` module.
#[cfg(test)]
#[path = "typeset_tests.rs"]
mod tests;
