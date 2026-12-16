//! A thread the view shows on its root only once a receipt vouched for it
//! (`MURMURE-891`). Any member writes the `thread` field of a root. The
//! check that imports the delta cannot read the receipt beside it. The link
//! key lives in the Sync worker, and a verdict on it would split the
//! documents (`MURMURE-079`). So the delta lands, and the view shows the
//! root with no thread until the Sync worker vouched for one of its
//! receipts (`SYNC-372`). A thread no receipt proves stays hidden on this
//! client, and stays in the document.

use super::{Runtime, UiEvent};
use crate::message::{MessageView, MurmureEvent};
use ambre_bus::SyncCommand;
use ambre_core::id::{Channel, Document, Id, Message, Segment};

/// The roots shown with no thread, by their channel and their thread.
pub(super) type Unvouched =
    std::cell::RefCell<std::collections::HashMap<(Id<Channel>, Id<Document>), Hidden>>;

/// A root shown with no thread: the view it would show, and how many
/// receipts the last check carried.
#[derive(Debug)]
pub(super) struct Hidden {
    segment: Id<Segment>,
    view: MessageView,
    asked: usize,
}

impl<D> Runtime<D> {
    /// `event` with the thread of each root no receipt vouched for taken
    /// off, and a check asked for each. A check is asked again once the root
    /// holds more receipts than the last one carried.
    pub(super) fn vouch_threads(&self, event: UiEvent<D>) -> UiEvent<D> {
        let UiEvent::Channel {
            channel_id,
            event:
                MurmureEvent::Messages {
                    segment,
                    mut messages,
                },
        } = event
        else {
            return event;
        };
        for view in &mut messages {
            let Some(thread) = view.thread.as_ref().map(|head| head.document) else {
                continue;
            };
            if self.vouched.contains(&(channel_id, thread)) {
                continue;
            }
            let receipts = self
                .channels
                .get(&channel_id)
                .and_then(|channel| channel.root_proof(segment, view.id, thread))
                .map(|proof| proof.receipts)
                .unwrap_or_default();
            let mut unvouched = self.unvouched.borrow_mut();
            let asked = unvouched
                .get(&(channel_id, thread))
                .map_or(0, |hidden| hidden.asked);
            unvouched.insert(
                (channel_id, thread),
                Hidden {
                    segment,
                    view: view.clone(),
                    asked: asked.max(receipts.len()),
                },
            );
            drop(unvouched);
            if receipts.len() > asked {
                self.ask(SyncCommand::CheckThread {
                    channel_id,
                    root: view.id,
                    thread,
                    receipts,
                });
            }
            view.thread = None;
        }
        UiEvent::Channel {
            channel_id,
            event: MurmureEvent::Messages { segment, messages },
        }
    }

    /// A receipt vouched for `thread`, the thread of `root` (`SYNC-372`).
    /// The root shows it from now on, starting with the view it hid.
    pub fn thread_vouched(
        &mut self,
        channel_id: Id<Channel>,
        root: Id<Message>,
        thread: Id<Document>,
    ) {
        self.vouched.insert((channel_id, thread));
        let hidden = self.unvouched.borrow_mut().remove(&(channel_id, thread));
        if let Some(hidden) = hidden.filter(|hidden| hidden.view.id == root) {
            self.emit(UiEvent::Channel {
                channel_id,
                event: MurmureEvent::Messages {
                    segment: hidden.segment,
                    messages: vec![hidden.view],
                },
            });
        }
    }
}
