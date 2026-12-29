//! The input of a page while its document opens: what is held, and what is
//! told lost (`ambre-spec-launcher.md`, the loading screen).

use super::frame::FrameHost;
use super::*;
use crate::creating::{self, Letters};
use crate::input_gate::{Held, Typed};

impl FrameHost {
    /// The document of the view opens: stop every input (`CHROME-675`). The
    /// letters held for a document left before it opened are lost, and said so.
    pub(super) fn close_input(&mut self, typed: Typed) {
        if typed == Typed::Dropped || self.gate.letters() == Held::Some {
            self.drop_input();
        }
        self.gate.close(typed);
    }

    /// Let the input through once the view shows its document, first what a
    /// new document held (`CHROME-676`). Answers whether it does. The page
    /// of a dead thread shows its own message, so it waits for nothing.
    pub(super) fn open_input(&mut self) -> bool {
        if !self.view.shows_content() && fatal_message().is_none() {
            return false;
        }
        self.view.start_caret();
        for ev in self.gate.open().into_iter().flatten() {
            let _ = self.view.handle_input(&ev);
        }
        // What the page before this one lost is told now (`CHROME-751`).
        self.tell_lost(Held::None);
        true
    }

    /// The open failed, or the user left: say so if letters were typed for it (`CHROME-677`).
    pub(super) fn drop_input(&mut self) {
        let held = self.gate.give_up();
        self.tell_lost(held);
    }

    fn tell_lost(&self, held: Held) {
        if creating::take_letters() == Letters::Lost || held == Held::Some {
            self.notices.publish(ambre_chrome::commands::tr!(
                "What you typed while the document opened was not kept."
            ));
        }
    }
}
