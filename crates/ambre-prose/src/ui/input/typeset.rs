//! The punctuation that takes its typographic form as it is typed
//! (`features/ambre-spec-prose-typographic-punctuation.md section 3`).
//!
//! The view chooses the form from the text it shows, so it draws the form in
//! the same frame as the key. The Logic thread checks the text it holds.

use crate::logic::layout::marked::{TextKind, kind_after};
use crate::logic::typography::{Before, Form, Key};
use crate::message::MarkAction;
use crate::message::ProseCommand;
use crate::message::mark::MarkRoot;
use crate::ui::caret::Spot;
use crate::ui::state::{ProseUiState, SendResult};
use ambre_core::Flag as _;
use ambre_core::index::Pos;
use ambre_draw::Consumed;

impl ProseUiState {
    /// Type a run, and put each mark of it in its form (`PROSE-UI-546`).
    ///
    /// The run is cut after each mark. The characters are typed first, so
    /// they are in the history and one undo of the form gives them back
    /// (`PROSE-FEAT-479`).
    pub(super) fn type_formed(
        &mut self,
        text: &str,
        send: &mut dyn FnMut(ProseCommand) -> SendResult,
    ) -> Consumed {
        let forms = self
            .shaped
            .typography
            .filter(|_| text.chars().any(|c| Key::of(c).is_some()));
        // Typing takes the place of the selection, so it starts there.
        let Some((forms, spot)) = forms.zip(self.taken_caret()) else {
            return self.type_into_menu(text, send);
        };
        let mut before = self.text_before(spot);
        if self.kind_typed(spot, Before::new(&before)) == TextKind::Code {
            return self.type_into_menu(text, send);
        }
        let mut colon = self.typed_colon == Some(spot);
        let mut consumed = Consumed::No;
        let mut run = String::new();
        for c in text
            .chars()
            .filter(|&c| crate::logic::document::body_keeps(c))
        {
            let key = Key::of(c);
            // Another colon came from a paste, a file or a peer.
            let foreign = key == Some(Key::Space) && before.ends_with(':') && !colon;
            let form = key
                .filter(|_| !foreign)
                .and_then(|key| forms.form(Before::new(&before), key));
            colon = key == Some(Key::Colon) && form.is_none();
            run.push(c);
            before.push(c);
            if let Some(form) = form {
                consumed = self.type_into_menu(&std::mem::take(&mut run), send);
                self.put_form(spot, &mut before, form, send);
            }
        }
        self.typed_colon = colon.then(|| (spot.0, Before::new(&before).end()));
        if run.is_empty() && consumed.is_yes() {
            return consumed;
        }
        self.type_into_menu(&run, send)
    }

    /// Give a colon at the end of the paragraph its space, once Enter says
    /// that nothing follows it (`PROSE-FEAT-475`).
    pub(super) fn form_at_break(&mut self, send: &mut dyn FnMut(ProseCommand) -> SendResult) {
        let Some((forms, caret)) = self.shaped.typography.zip(self.cursor) else {
            return;
        };
        let spot = (caret.block_id, caret.offset);
        if self.typed_colon != Some(spot) {
            return;
        }
        let mut before = self.text_before(spot);
        if let Some(form) = forms.at_break(Before::new(&before))
            && self.kind_typed(spot, Before::new(&before)) == TextKind::Prose
        {
            self.put_form(spot, &mut before, form, send);
        }
    }

    /// Forget the colon typed once the caret stands elsewhere.
    pub(super) fn forget_colon(&mut self) {
        let caret = self.cursor.map(|caret| (caret.block_id, caret.offset));
        self.typed_colon = self.typed_colon.filter(|&colon| caret == Some(colon));
    }

    /// Put `form` at the end of `before`, which stands before the caret.
    fn put_form(
        &mut self,
        (block, _): Spot,
        before: &mut String,
        form: Form,
        send: &mut dyn FnMut(ProseCommand) -> SendResult,
    ) {
        // The keys of a query belong to the menu. A caret elsewhere tells that
        // the channel dropped the typing.
        let caret = self.cursor.map(|caret| (caret.block_id, caret.offset));
        if self.slash.is_some() || caret != Some((block, Before::new(before).end())) {
            return;
        }
        let typed = before.clone();
        if send(ProseCommand::Typeset(form.replace(block, before))).accepted() {
            self.set_caret((block, Before::new(before).end()));
            self.reveal_caret();
        } else {
            *before = typed;
        }
    }

    /// The text of a block the view shows before `spot`. A block a split just
    /// opened is in no layout: the draft holds all that was typed into it.
    pub(super) fn text_before(&self, (block, at): Spot) -> String {
        if at == Pos::ZERO {
            return String::new();
        }
        let shown = self
            .shown_text(block)
            .unwrap_or_else(|| self.draft.text_of(block, ""));
        shown.chars().take(at.to_usize()).collect()
    }

    /// The kind of the text typed after `before`. It is code in a code block,
    /// or after a character that carries the code mark (`PROSE-FEAT-480`).
    fn kind_typed(&self, (block, _): Spot, before: Before<'_>) -> TextKind {
        let Some(run) = self.run_of(block) else {
            return TextKind::Prose;
        };
        let held = self.held_marks().of(MarkRoot::Code);
        if let Some(style) = run.style()
            && style.text_kind == TextKind::Code
        {
            return TextKind::Code;
        }
        // The mark pressed at the caret says it first (`PROSE-FEAT-523`).
        if let Some(action) = held {
            return TextKind::from_bool(action == MarkAction::Apply);
        }
        if self.provisional_run(block).is_some() {
            kind_after(run.marks(), before.end_byte())
        } else {
            let marks = self.draft.marks_of(block, run.text(), run.marks());
            kind_after(&marks, before.end_byte())
        }
    }
}
