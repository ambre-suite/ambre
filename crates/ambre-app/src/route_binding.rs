//! The SPA route binding, polled each frame on the main thread.
//!
//! The `!Send` canvas handle lives on this thread, so the binding stays out
//! of the Leptos tree. The client URL is the single source of truth:
//! `leptos_router` pushState navigations and browser back/forward both land
//! here. On a change the binding closes the previous document, opens the
//! next, and points the persistent canvas at it. It then gates the rAF
//! render: paint the document, or freeze it behind the landing overlay. It
//! publishes the active document, so every command trigger targets it.

use ambre_bus::DocType;
use ambre_core::id::{Document, Id};
use ambre_logic::app::LogicCommand;
use leptos::prelude::*;

use crate::chrome_status::Shows;
use crate::creating;
use crate::host::DocSwitcher;
use crate::input_gate::Typed;
use crate::kept::{KeptInviters, KeptPins, OpenPin};
use crate::outbox::ShellOutbox;
use crate::route::{self, Route};
use crate::{ChromeStatus, Hydration, Slot};

/// The route binding: what a route change drives, and the route last bound.
pub(crate) struct RouteBinding {
    /// The canvas document-swap handle, filled once the canvas boots.
    switcher: Slot<DocSwitcher>,
    to_logic: ShellOutbox,
    raf: ambre_canvas::RafControl,
    current_doc: RwSignal<Option<Id<Document>>>,
    /// The inviters earlier opens proved, read back from the local store
    /// (`SYNC-238`).
    kept: KeptInviters,
    /// The commands of a Murmure boot, held until the kept pins go ahead of
    /// them (`SYNC-243`).
    owed: Vec<LogicCommand>,
    chrome_status: RwSignal<ChromeStatus>,
    prev: Option<Route>,
    gate: Gate,
}

/// What the input gate of the view waits for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Gate {
    /// Nothing: the view shows its document.
    Open,
    /// The content of this document, or no document while the home shows.
    Closed(Option<Id<Document>>),
}

impl RouteBinding {
    /// A binding that has bound no route yet, so the first poll binds one.
    pub(crate) fn new(
        switcher: Slot<DocSwitcher>,
        to_logic: ShellOutbox,
        raf: ambre_canvas::RafControl,
        current_doc: RwSignal<Option<Id<Document>>>,
        chrome_status: RwSignal<ChromeStatus>,
        kept: KeptInviters,
    ) -> Self {
        Self {
            switcher,
            to_logic,
            raf,
            current_doc,
            kept,
            owed: Vec::new(),
            chrome_status,
            prev: None,
            gate: Gate::Open,
        }
    }

    /// Send `commands`, the boot of a Murmure session, once the local store
    /// answered with its kept pins. Every kept pin goes ahead of them, since
    /// a Murmure page names no document (`SYNC-243`). A later poll sends
    /// what the store held back.
    pub(crate) fn after_kept_pins(&mut self, commands: impl IntoIterator<Item = LogicCommand>) {
        self.owed.extend(commands);
        self.send_owed();
    }

    /// The owed boot, once the store answered.
    fn send_owed(&mut self) {
        if self.owed.is_empty() {
            return;
        }
        let KeptPins::Ready(pins) = self.kept.every() else {
            return;
        };
        for (document_id, inviter) in pins {
            self.to_logic.send(LogicCommand::PinInviter {
                document_id,
                inviter,
            });
        }
        for command in self.owed.drain(..) {
            self.to_logic.send(command);
        }
    }

    /// Read the client URL, bind a changed route, and answer the routed
    /// document, or `None` on the landing route.
    pub(crate) fn poll(&mut self) -> Option<(DocType, Id<Document>)> {
        self.send_owed();
        let cur_route = route::current();
        let cur_doc = cur_route.doc();
        if let Some(step) = route::step(self.prev.as_ref(), &cur_route) {
            // The page takes no input until the new document shows, from
            // before the wait below: no letter reaches the one that leaves.
            if step.open.is_some() || step.close.is_some() {
                self.close_gate(step.open);
            }
            // The open waits for the pins the local store kept, so it checks
            // the kept one (`SYNC-240`). The step runs again next frame.
            let pin = match step.open {
                Some((_, document_id)) => {
                    match self.kept.pin(document_id, route::current_inviter()) {
                        OpenPin::Waiting => return cur_doc,
                        OpenPin::Ready(pin) => pin,
                    }
                }
                None => None,
            };
            // A Murmure link pins its inviter for every Murmure open of the
            // session, ahead of the spaces the page asks for (`SYNC-236`).
            if let Some(inviter) = route::murmure_inviter(&cur_route, route::current_inviter()) {
                self.to_logic
                    .send(LogicCommand::PinMurmureInviter { inviter });
            }
            if let Some(document_id) = step.close {
                self.to_logic
                    .send(LogicCommand::CloseDocument { document_id });
            }
            if let Some((doc_type, document_id)) = step.open {
                // An invite link pins its inviter before the open it drives,
                // so the Sync worker checks that open against it (`SYNC-209`).
                // A pin the local store kept wins over it (`SYNC-239`).
                if let Some(inviter) = pin {
                    self.to_logic.send(LogicCommand::PinInviter {
                        document_id,
                        inviter,
                    });
                }
                self.to_logic.send(LogicCommand::OpenDocument {
                    document_id,
                    doc_type,
                });
            }
            if step.close.is_some() || step.open.is_some() {
                self.current_doc.set(step.show);
                // Arm the loading overlay when entering a document; clear it on
                // the landing route. The switchboard clears `hydrating` on the
                // matching `DocumentReady`.
                self.chrome_status.update(|s| {
                    s.gone = None;
                    s.refused = None;
                    s.saves = crate::chrome_status::Saves::Kept;
                    s.hydrating = if cur_doc.is_some() {
                        Hydration::Hydrating
                    } else {
                        Hydration::Idle
                    };
                    if cur_doc.is_none() {
                        s.connected = ambre_core::LinkState::Disconnected;
                    }
                });
            }
            if let Some(sw) = self.switcher.borrow().as_ref() {
                if let Some(document_id) = step.show {
                    sw.set_document(document_id);
                } else if step.close.is_some() {
                    sw.leave_document();
                }
                // The open waited for the kept pins, and the view may have
                // asked for its window before it. The Logic thread dropped
                // that request, as one for no live document, so the view
                // asks again after the open.
                if step.open.is_some() {
                    sw.document_opened();
                }
            }
            self.raf.set_cover(route::cover(&cur_route));
            self.prev = Some(cur_route);
        }
        // A gate closed for a document the page still goes to stays closed:
        // the view shows the one that leaves.
        let shown = cur_doc.map(|(_, id)| id);
        if shown.is_some() && self.chrome_status.with_untracked(|s| s.shows()) == Shows::Card {
            self.shut(shown);
        } else if shown.is_some() && (self.gate == Gate::Open || self.gate == Gate::Closed(shown)) {
            self.settle();
        }
        cur_doc
    }

    /// A document was just created, and the page goes to it. Its letters are
    /// held from now on (`CHROME-676`): the address changes before the next
    /// poll reads it.
    pub(crate) fn expect_new(&mut self, doc_type: DocType, document_id: Id<Document>) {
        if creating::typed_into(doc_type, document_id) == Typed::Kept {
            self.close_gate(Some((doc_type, document_id)));
        }
    }

    /// The document `shown` waits in the trash: its card covers the view,
    /// which takes no key until a restore (`CHROME-685`).
    fn shut(&mut self, shown: Option<Id<Document>>) {
        let closed = Gate::Closed(shown);
        if self.gate != closed
            && let Some(sw) = self.switcher.borrow().as_ref()
        {
            sw.close_input(Typed::Dropped);
            self.gate = closed;
        }
    }

    /// Close the input gate of the view, once per document that opens. A
    /// step runs again while it waits, and must not drop the letters held.
    fn close_gate(&mut self, open: Option<(DocType, Id<Document>)>) {
        let closed = Gate::Closed(open.map(|(_, id)| id));
        if self.gate == closed {
            return;
        }
        if let Some(sw) = self.switcher.borrow().as_ref() {
            sw.close_input(open.map_or(Typed::Dropped, |(doc_type, id)| {
                creating::typed_into(doc_type, id)
            }));
            self.gate = closed;
        }
    }

    /// Lower the loading screen once the content landed and the view shows
    /// it (`CHROME-673`). An open that failed drops the letters it held.
    fn settle(&mut self) {
        let hydrating = self.chrome_status.get_untracked().hydrating;
        let waits = match hydrating {
            Hydration::Hydrating => false,
            Hydration::Settling => true,
            Hydration::Idle => self.gate != Gate::Open,
        };
        if !waits {
            return;
        }
        // Without a canvas yet, the next frame asks again.
        if let Some(sw) = self.switcher.borrow().as_ref() {
            if sw.open_input() {
                self.gate = Gate::Open;
                if hydrating == Hydration::Settling {
                    self.chrome_status.update(|s| s.hydrating = Hydration::Idle);
                }
            } else if hydrating == Hydration::Idle {
                sw.drop_input();
            }
        }
    }
}
