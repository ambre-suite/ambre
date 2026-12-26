//! The seek of a thread's root through the older segments, when the reply
//! names a root the channel does not hold (`features/ambre-spec-murmure-threads.md section 3`).
use super::threading::header_root;
use super::threading::{Pending, Seek, SeekStep, Trail, named_threads};
use super::{ChannelState, amending, segment_entries};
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
            thread,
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
        if let Some(seek) = self.seek.as_mut().filter(|seek| seek.thread == document_id) {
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

    /// The next move of the seek, `None` with no seek. A found root and a
    /// lost one end it.
    ///
    /// It asks for one older segment at a time, so the list stays whole,
    /// and never one older than the segment the header names. A segment
    /// that failed is not asked for twice.
    pub fn seek_step(&mut self) -> Option<SeekStep> {
        let seek = self.seek?;
        let thread = seek.thread;
        let step = if seek.trail == Trail::Lost {
            SeekStep::Lost { thread }
        } else if let Some((segment, root)) = self.root_naming(thread) {
            SeekStep::Found {
                thread,
                segment,
                root,
            }
        } else if let Some(target) = seek.target {
            self.seek_older(target, seek.asked)
                .unwrap_or(SeekStep::Lost { thread })
        } else {
            SeekStep::Wait
        };
        match step {
            SeekStep::Found { .. } | SeekStep::Lost { .. } => self.seek = None,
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
            .filter(|seek| seek.thread == document_id && seek.target.is_none())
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
