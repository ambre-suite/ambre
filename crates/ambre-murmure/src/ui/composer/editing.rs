//! The draft the field holds: the edit of a sent message, the shelf of the
//! drafts of each channel, and the text written in.
use super::history::SealAfter;
use super::state::After;
use super::{
    Composer, Composing, Composition, DraftOf, Editing, Focus, History, Marks, Typing, body_style,
};
use crate::message::{MessageDraft, ReplyEcho};
use crate::ui::commands::PendingEdit;
use crate::ui::drafts::{DraftShelf, Loss};
use crate::ui::markers;
use crate::ui::read_aloud::Say;
use ambre_canvas::TextEditor;
use ambre_draw::Color;

impl Composer {
    /// Load the message of `edit` into the composer of its channel, or of
    /// its thread for a reply, with the caret at its end. The draft there and
    /// its history wait for the edit to end. A second edit replaces the first
    /// and keeps the same draft.
    pub fn start_edit(&mut self, edit: PendingEdit) {
        let of = DraftOf::of_edit(&edit);
        let kept = match self.editing.remove(&of) {
            Some(open) => open.kept,
            None => self.drafts.remove(&of).map(|editor| {
                let history = self.histories.remove(&of).unwrap_or_default();
                (editor, history, self.marks.remove(&of))
            }),
        };
        let editor = TextEditor::new(&edit.text, body_style(Color::BLACK));
        self.drafts.insert(of, editor);
        let history = History {
            last: edit.text.clone(),
            ..History::default()
        };
        self.histories.insert(of, history);
        let marks = Marks {
            text: edit.text.clone(),
            mentions: edit.mentions,
            styles: edit.styles.clone(),
        };
        self.marks.insert(of, marks);
        self.editing.insert(
            of,
            Editing {
                at: edit.at,
                message: edit.message,
                original: edit.text,
                original_styles: edit.styles,
                kept,
            },
        );
        self.focus = Focus::Composer;
    }

    /// Give back a draft its author did not send, with its mentions and the
    /// box of its thread, and the caret at its end. A composer that holds a
    /// draft typed since keeps it (`MURMURE-558`). Answers whether it took it.
    pub fn restore(&mut self, of: DraftOf, draft: MessageDraft, echo: ReplyEcho) -> bool {
        if !self.blank(of) {
            return false;
        }
        self.load(of, draft, echo);
        self.focus = Focus::Composer;
        true
    }

    /// Hold `draft` as the draft `of`, the caret at its end.
    fn load(&mut self, of: DraftOf, draft: MessageDraft, echo: ReplyEcho) {
        let editor = TextEditor::new(&draft.text, body_style(Color::BLACK));
        self.drafts.insert(of, editor);
        let history = History {
            last: draft.text.clone(),
            ..History::default()
        };
        self.histories.insert(of, history);
        let marks = Marks {
            text: draft.text,
            mentions: draft.mentions,
            styles: draft.styles,
        };
        self.marks.insert(of, marks);
        if (echo == ReplyEcho::AlsoInChannel) && matches!(of, DraftOf::Thread(..)) {
            self.also.insert(of);
        }
    }

    /// Read the shelf before a paint of the draft `shown`. Drop what the
    /// shelf lost since the last read. Then take the draft it keeps for
    /// `shown` into a blank composer, the keys left where they are
    /// (`MURMURE-210`).
    pub fn unshelve(&mut self, shown: Option<DraftOf>, shelf: &DraftShelf) {
        let (losses, seen) = shelf.losses_since(self.losses_seen);
        self.losses_seen = seen;
        for loss in losses {
            let lost = |of: &DraftOf| match loss {
                Loss::Channel(channel) => of.channel() == channel,
                Loss::All => true,
            };
            self.drafts.retain(|of, _| !lost(of));
            self.histories.retain(|of, _| !lost(of));
            self.editing.retain(|of, _| !lost(of));
            self.marks.retain(|of, _| !lost(of));
            self.also.retain(|of| !lost(of));
            self.sent.retain(|of| !lost(of));
            self.waiting.retain(|(of, _)| !lost(of));
            self.after.retain(|(of, _)| !lost(of));
            self.uploads.forget(lost);
        }
        // The files come back with the text, once: a file taken off since
        // stays off (`MURMURE-931`).
        if let Some(of) = shown {
            self.uploads.unshelve(of, shelf);
        }
        if let Some(of) = shown
            && self.blank(of)
            && let Some(draft) = shelf.get(of)
        {
            self.load(of, draft, ReplyEcho::ThreadOnly);
        }
    }

    /// Hand the shelf the drafts after a paint. That is each one held, and
    /// the one an edit put aside in place of the edit. The ones sent go
    /// (`MURMURE-212`). A draft this composer never held stays as the shelf
    /// keeps it, so another region's is safe.
    pub fn shelve(&mut self, shelf: &DraftShelf) {
        for of in std::mem::take(&mut self.sent) {
            if !self.drafts.contains_key(&of) {
                shelf.put(of, None);
            }
            shelf.put_files(of, &[]);
        }
        for (of, files) in self.uploads.drafts() {
            shelf.put_files(of, files);
        }
        for (of, editor) in &self.drafts {
            let kept = match self.editing.get(of) {
                Some(open) => open
                    .kept
                    .as_ref()
                    .map(|(editor, _, marks)| (editor.text(), marks.clone().unwrap_or_default())),
                None => Some((
                    editor.text(),
                    self.marks.get(of).cloned().unwrap_or_default(),
                )),
            };
            let draft = kept
                .filter(|(text, _)| !text.is_empty())
                .map(|(text, mut marks)| marks.draft(text));
            shelf.put(*of, draft);
        }
    }

    /// Whether the composer `of` a channel or a thread holds an edit.
    pub fn editing(&self, of: impl Into<DraftOf>) -> bool {
        self.editing.contains_key(&of.into())
    }

    /// End the edit `of`: the draft put aside comes back with its history,
    /// and the edited text goes (`MURMURE-204`).
    pub(super) fn end_edit(&mut self, of: DraftOf) {
        let Some(open) = self.editing.remove(&of) else {
            return;
        };
        self.drafts.remove(&of);
        self.histories.remove(&of);
        self.marks.remove(&of);
        if let Some((editor, history, marks)) = open.kept {
            self.drafts.insert(of, editor);
            self.histories.insert(of, history);
            if let Some(marks) = marks {
                self.marks.insert(of, marks);
            }
        }
    }

    /// Text the pipe committed: a typed key, a paste, a word an input
    /// method chose. A paste is a step of its own, and a space ends a word's.
    pub fn text(&mut self, of: DraftOf, text: &str) {
        if !text.is_empty() {
            self.typed = Typing::Typed;
        }
        if self.holds_back() {
            self.focus = Focus::Composer;
            self.after.push((of, After::Text(text.to_owned())));
            return;
        }
        // The screen reader echoes a typed key itself.
        self.saying = None;
        let history = self.history(of);
        if text.chars().count() > 1 {
            history.apart();
        }
        history.edit();
        if text.ends_with(char::is_whitespace) {
            history.seal_after = SealAfter::Seal;
        }
        // A paste is text, whatever its last char (`MURMURE-197`).
        if markers::closes(text) {
            self.closing = Some(of);
        }
        self.editor(of).insert(text);
    }

    /// The preview of an input method, or its final word once it ends.
    pub fn compose(&mut self, of: DraftOf, text: &str, stage: Composition) {
        let end = stage == Composition::Final;
        self.composing = if end || text.is_empty() {
            Composing::Idle
        } else {
            Composing::Preview
        };
        if !text.is_empty() {
            self.typed = Typing::Typed;
        }
        if self.holds_back() {
            self.focus = Focus::Composer;
            self.after
                .push((of, After::Compose(text.to_owned(), stage)));
            return;
        }
        self.history(of).edit();
        let editor = self.editor(of);
        if end {
            editor.commit_compose(text);
        } else {
            editor.set_compose(text);
        }
    }

    /// Cut the selection of the draft `of`, and answer its text.
    pub fn cut(&mut self, of: DraftOf) -> Option<String> {
        // The draft that leaves is sent whole (`MURMURE-960`), and a pick
        // lands on the text it was made over (`MURMURE-1020`).
        if self.send == Some(of) || self.picked.is_some_and(|(picked, _)| picked == of) {
            return None;
        }
        let editor = self.drafts.get_mut(&of)?;
        let text = editor.selected_text()?;
        editor.delete_selection();
        self.typed = Typing::Typed;
        self.saying = Some((of, Say::Removed));
        self.history(of).apart();
        Some(text)
    }
}
