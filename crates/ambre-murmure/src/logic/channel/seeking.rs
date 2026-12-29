//! The seek of a message through the older segments, when the channel does not
//! hold it. A copy names its root (`features/ambre-spec-murmure-threads.md section 3`).
//! A link names its message (`features/ambre-spec-murmure-message-links.md section 3`).
use super::threading::header_root;
use super::threading::{Pending, Seek, SeekStep, Sought, Trail, named_threads};
use super::{ChannelState, amending, message_map, segment_entries};
use crate::logic::delta::{self, Rules};
use crate::logic::document::schema::{self, DocumentKind};
use crate::logic::error::MurmureError;
use ambre_core::id::{Document, Id, Message, Segment};

impl ChannelState {
    /// The held segment whose root names `thread`, with that root.
    pub fn root_naming(&self, thread: Id<Document>) -> Option<(Id<Segment>, Id<Message>)> {
        self.held_segments().into_iter().find_map(|segment| {
            let mut named = named_threads(self.doc(segment.document_id())?);
            if let Some(amendments) = self.amendments.get(&segment) {
                named.extend(amending::recorded_threads(&amendments.doc));
            }
            named
                .into_iter()
                .find(|(_, id)| *id == thread)
                .map(|(root, _)| (segment, root))
        })
    }

    /// Look for the root of `thread`, which a copy names
    /// (the Murmure threads spec). A new seek replaces the last one.
    ///
    /// Returns the probe to open, `None` when none is to open: a held
    /// segment names the thread, or the thread is on its way already.
    pub fn seek_root(&mut self, thread: Id<Document>) -> Option<Id<Document>> {
        self.seek = Some(Seek {
            sought: Sought::Root(thread),
            target: None,
            asked: None,
            trail: Trail::Open,
        });
        // `is_thread` counts a thread still arriving, a probe among them.
        if self.root_naming(thread).is_some() || self.is_thread(thread) {
            return None;
        }
        self.threads_pending.insert(thread, Pending::probe());
        Some(thread)
    }

    /// Look for `message` of `segment`, which a link names (`MURMURE-351`). A
    /// new seek replaces the last one.
    ///
    /// A segment `meta` does not list, older than the first it lists, left the
    /// history. The seek then looks for the start of what remains. Any other
    /// segment `meta` does not list is out of reach.
    pub fn seek_message(&mut self, segment: Id<Segment>, message: Id<Message>) {
        let oldest = segment_entries(&self.meta.doc).first().map(|(id, _)| *id);
        let (sought, target, trail) = if self.listed_as(segment).is_some() {
            (
                Sought::Message(segment, message),
                Some(segment),
                Trail::Open,
            )
        } else if oldest.is_some_and(|oldest| segment.as_bytes() < oldest.as_bytes()) {
            (Sought::Start(segment, message), oldest, Trail::Open)
        } else {
            (Sought::Message(segment, message), None, Trail::Lost)
        };
        self.seek = Some(Seek {
            sought,
            target,
            asked: None,
            trail,
        });
    }

    /// The first message the held segments show.
    fn first_held(&self) -> Option<(Id<Segment>, Id<Message>)> {
        let held = self.held_segments();
        segment_entries(&self.meta.doc)
            .into_iter()
            .map(|(id, _)| id)
            .filter(|id| held.contains(id))
            .find_map(|id| Some((id, self.messages(id).ok()?.first()?.id)))
    }

    /// The step that ends a seek for `sought`, which nothing holds.
    fn lost(&self, sought: Sought) -> SeekStep {
        match sought {
            Sought::Root(thread) => SeekStep::Lost { thread },
            Sought::Message(segment, message) => SeekStep::Missed {
                segment,
                message,
                start: None,
            },
            Sought::Start(segment, message) => SeekStep::Missed {
                segment,
                message,
                start: self.first_held(),
            },
        }
    }

    /// The step that ends the seek once a held segment holds what it looks
    /// for.
    fn sought_step(&self, seek: &Seek) -> Option<SeekStep> {
        match seek.sought {
            Sought::Root(thread) => {
                self.root_naming(thread)
                    .map(|(segment, root)| SeekStep::Found {
                        thread,
                        segment,
                        root,
                    })
            }
            Sought::Message(segment, message) => self
                .doc(segment.document_id())
                .and_then(|doc| message_map(doc, message))
                .map(|_| SeekStep::Reached { segment, message }),
            Sought::Start(..) => {
                let target = seek.target?;
                self.held_segments()
                    .contains(&target)
                    .then(|| self.lost(seek.sought))
            }
        }
    }

    /// Whether `document_id` is a probe still arriving: a seek reads its
    /// header, and nothing holds it.
    pub fn is_probe(&self, document_id: Id<Document>) -> bool {
        self.threads_pending
            .get(&document_id)
            .is_some_and(|pending| pending.named.is_none())
    }

    /// The probe `document_id` has all its bytes: its header names the
    /// segment the seek loads down to. The probe is then dropped.
    ///
    /// # Errors
    /// [`MurmureError::NotHeld`] for no such probe, every refusal of the
    /// header check, and [`MurmureError::ForeignRoot`] for a header naming no
    /// segment `meta` lists. The next step of the seek is then lost.
    pub fn probe_ready(&mut self, document_id: Id<Document>) -> Result<(), MurmureError> {
        let read = self.read_probe(document_id);
        if let Some(seek) = self
            .seek
            .as_mut()
            .filter(|seek| seek.sought == Sought::Root(document_id))
        {
            match &read {
                Ok(segment) => seek.target = Some(*segment),
                Err(_) => seek.trail = Trail::Lost,
            }
        }
        read.map(|_| ())
    }

    fn read_probe(&mut self, document_id: Id<Document>) -> Result<Id<Segment>, MurmureError> {
        if !self.is_probe(document_id) {
            return Err(MurmureError::NotHeld(document_id));
        }
        let pending = self
            .threads_pending
            .remove(&document_id)
            .ok_or(MurmureError::NotHeld(document_id))?;
        self.sequences.remove(&document_id);
        let doc = schema::admit_with(DocumentKind::Thread, self.channel_id, document_id, |doc| {
            delta::import_arrivals(doc, pending.arrivals, document_id, Rules::Thread).map(|_| ())
        })?;
        header_root(&doc)
            .0
            .filter(|segment| self.listed_as(*segment).is_some())
            .ok_or(MurmureError::ForeignRoot(document_id))
    }

    /// The next move of the seek, `None` with no seek. What it found, or
    /// lost, ends it.
    ///
    /// It asks for one older segment at a time, so the list stays whole,
    /// and never one older than the segment to load down to. A segment
    /// that failed is not asked for twice.
    pub fn seek_step(&mut self) -> Option<SeekStep> {
        let seek = self.seek?;
        let step = if seek.trail == Trail::Lost {
            self.lost(seek.sought)
        } else if let Some(end) = self.sought_step(&seek) {
            end
        } else if let Some(target) = seek.target {
            self.seek_older(target, seek.asked)
                .unwrap_or_else(|| self.lost(seek.sought))
        } else {
            SeekStep::Wait
        };
        match step {
            SeekStep::Found { .. }
            | SeekStep::Lost { .. }
            | SeekStep::Reached { .. }
            | SeekStep::Missed { .. } => self.seek = None,
            SeekStep::Load(segment) => {
                if let Some(seek) = self.seek.as_mut() {
                    seek.asked = Some(segment);
                }
            }
            SeekStep::Wait => {}
        }
        Some(step)
    }

    /// The next older segment to load down to `target`. `None` when the
    /// root is out of reach.
    fn seek_older(&mut self, target: Id<Segment>, asked: Option<Id<Segment>>) -> Option<SeekStep> {
        if self.held_segments().contains(&target) {
            return None;
        }
        if !self.pending.is_empty() {
            return Some(SeekStep::Wait);
        }
        let oldest = self.oldest_held()?;
        let older = self
            .older_than(oldest)
            .filter(|older| Some(*older) != asked)?;
        self.request_older(oldest);
        Some(SeekStep::Load(older))
    }

    /// The thread `document_id` could not open: a seek still waiting on its
    /// probe is lost.
    pub(super) fn end_seek_of(&mut self, document_id: Id<Document>) {
        if let Some(seek) = self
            .seek
            .as_mut()
            .filter(|seek| seek.sought == Sought::Root(document_id) && seek.target.is_none())
        {
            seek.trail = Trail::Lost;
        }
    }

    /// The held segment `meta` lists first: the oldest the list shows.
    fn oldest_held(&self) -> Option<Id<Segment>> {
        let held = self.held_segments();
        segment_entries(&self.meta.doc)
            .into_iter()
            .map(|(id, _)| id)
            .find(|id| held.contains(id))
    }
}
