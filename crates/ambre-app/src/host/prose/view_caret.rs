//! Who hears of the caret of the page view: the Logic thread, and through it
//! the peers, then a screen reader.

use ambre_prose::ui::state::send_request;

use super::ProseView;

impl ProseView {
    /// Tell the Logic thread where the caret is when it moved, once per frame
    /// at most (`PROSE-174`). A lossy command passes the edits the outbox
    /// holds, and the caret counts them, so it waits for them.
    pub(super) fn tell_caret(&mut self) {
        if self.fatal || self.outbox.is_busy() {
            return;
        }
        let (outbox, document_id) = (&self.outbox, self.document_id);
        self.state
            .tell_caret(&mut |command| send_request(outbox, document_id, command));
    }

    /// Announce the block the caret entered, or the object it selected
    /// (`CHROME-023`, `PROSE-UI-700`). A move inside the
    /// block says nothing. A block no layout carries yet is announced once one
    /// does, on a later frame.
    pub(super) fn announce_caret_block(&mut self) {
        // One live region takes one text, so a caret that enters a new block
        // on a misspelled word hears both in one announcement.
        let mut said: Vec<String> = Vec::new();
        let at = self.state.announced_block();
        if at != self.announced {
            match self.state.caret_announcement() {
                Some((block, text)) => {
                    said.push(text);
                    self.announced = Some(block);
                }
                None if at.is_none() => self.announced = None,
                None => {}
            }
        }
        // A caret that enters a misspelled word hears it as such, after its
        // block (`PROSE-UI-469`).
        let misspelled = self.state.misspelling_announcement();
        let word = misspelled.as_ref().map(|(word, _)| *word);
        if word != self.announced_misspelling {
            self.announced_misspelling = word;
            if let Some((_, text)) = misspelled {
                said.push(text);
            }
        }
        // A selection that rests says its count once (`PROSE-FEAT-520`).
        let counted = self.state.selection_announcement();
        let selection = counted.as_ref().map(|(selection, _)| *selection);
        if selection != self.announced_selection {
            self.announced_selection = selection;
            said.extend(counted.map(|(_, text)| text));
        }
        if !said.is_empty() {
            self.text_input.announce(&said.join(". "));
        }
    }
}
