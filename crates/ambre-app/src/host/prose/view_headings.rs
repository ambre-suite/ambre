//! The headings list beside the page. The view shows the headings, the one the
//! reader is in and where the list goes, and acts on what a press asked for
//! (`features/ambre-spec-prose-viewport.md section 2`).

use ambre_prose::ui::headings::HeadingAsk;

use super::{ProseInput, ProseView};

impl ProseView {
    /// Act on a press of the list, then show it as it stands. An ask waits
    /// behind a busy outbox for a later frame.
    pub(super) fn sync_headings(&mut self) {
        let list = self.annotations.headings_list;
        self.headings.listen(list);
        if !self.fatal
            && !self.outbox.is_busy()
            && let Some(ask) = self.headings.ask.take()
        {
            match ask {
                HeadingAsk::Show(heading) => {
                    self.state.go_to_heading(heading);
                    self.dirty = true;
                }
                HeadingAsk::Go(heading) => {
                    self.ask(&ProseInput::Heading(heading));
                    self.text_input.focus();
                }
                HeadingAsk::Page => self.text_input.focus(),
            }
        }
        let here = self.state.heading_in_view();
        let dock = self.state.headings_dock(self.headings.dock);
        let pipe = &self.text_input;
        let body = || {
            let page = pipe.element().owner_document()?;
            page.query_selector(".ambre-body").ok()?
        };
        let shown = (self.state.headings.entries.as_slice(), here);
        self.headings.show(body, list, shown, dock);
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "view_headings_tests.rs"]
mod tests;
