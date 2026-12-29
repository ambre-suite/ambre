//! A document of the channel open for one read alone.
//!
//! A removal reads each segment for the threads it names (`SYNC-321`), and the
//! list of pins reads the segment of each pin (`MURMURE-345`). The view never
//! hears of such a document, so the list of messages keeps no hole. It closes
//! once read, and each reader holds one at a time.

use ambre_core::id::{Document, Id, Segment};
use loro::LoroDoc;

use super::ChannelState;
use crate::logic::delta::{self, Arrival, Rules};
use crate::logic::document::schema::{self, DocumentKind, HeaderKey};
use crate::logic::error::MurmureError;

/// A document open for one read alone, while its bytes arrive.
#[derive(Debug)]
pub(super) struct Alone {
    pub(super) document_id: Id<Document>,
    /// The segment it is, or the segment whose amendments it is.
    pub(super) segment: Id<Segment>,
    part: Part,
    /// Its payloads, in the order they came.
    arrivals: Vec<Arrival>,
}

/// What a document open for one read is to its segment.
#[derive(Debug)]
enum Part {
    /// The segment itself, with the amendments the `meta` names for it.
    Segment { amendments: Option<Id<Document>> },
    /// Its amendments. The segment checks the author of each amendment: the
    /// copy read just before, or `None` for the one the channel holds.
    Amendments { segment: Option<LoroDoc> },
}

/// What a document open for one read held, checked.
pub(super) enum Admitted {
    /// The segment, with the amendments to open next.
    Segment {
        doc: LoroDoc,
        amendments: Option<Id<Document>>,
    },
    /// The amendments, with the segment read just before them.
    Amendments {
        segment: Option<LoroDoc>,
        doc: LoroDoc,
    },
}

impl Alone {
    /// The read of `segment`, whose `amendments` come next.
    pub(super) fn segment(segment: Id<Segment>, amendments: Option<Id<Document>>) -> Self {
        Self::of(segment.document_id(), segment, Part::Segment { amendments })
    }

    /// The read of the amendments `id` of `segment`. `read` is the copy of the
    /// segment read just before, `None` when the channel holds it.
    pub(super) fn amendments(
        id: Id<Document>,
        segment: Id<Segment>,
        read: Option<LoroDoc>,
    ) -> Self {
        Self::of(id, segment, Part::Amendments { segment: read })
    }

    fn of(document_id: Id<Document>, segment: Id<Segment>, part: Part) -> Self {
        Self {
            document_id,
            segment,
            part,
            arrivals: Vec::new(),
        }
    }
}

impl ChannelState {
    /// The documents open for one read: the one of a removal, and the one of
    /// the list of pins.
    fn read_alone(&self) -> impl Iterator<Item = &Alone> {
        let sweep = self.sweep.as_ref().and_then(|sweep| sweep.reading.as_ref());
        sweep.into_iter().chain(self.pin_reads.reading.as_ref())
    }

    /// Whether `document_id` is open for one read alone, and its bytes still
    /// arriving.
    pub fn is_read_alone(&self, document_id: Id<Document>) -> bool {
        self.read_alone()
            .any(|reading| reading.document_id == document_id)
    }

    /// Keep `arrival` for the document open for one read. Returns `false` when
    /// no such document is open.
    pub(super) fn arrive_alone(
        &mut self,
        document_id: Id<Document>,
        arrival: impl FnOnce() -> Arrival,
    ) -> bool {
        let sweep = self.sweep.as_mut().and_then(|sweep| sweep.reading.as_mut());
        let Some(reading) = sweep
            .into_iter()
            .chain(self.pin_reads.reading.as_mut())
            .find(|reading| reading.document_id == document_id)
        else {
            return false;
        };
        reading.arrivals.push(arrival());
        true
    }

    /// What came of the document open for one read, with the rules its deltas
    /// obey. `None` when no such document is open.
    pub(super) fn alone_rules(
        &self,
        document_id: Id<Document>,
    ) -> Option<(Rules<'_>, &Vec<Arrival>)> {
        let reading = self
            .read_alone()
            .find(|reading| reading.document_id == document_id)?;
        let rules = match &reading.part {
            Part::Segment { .. } => Rules::Segment,
            Part::Amendments { segment } => Rules::Amendments {
                segment: match segment {
                    Some(segment) => segment,
                    None => self.doc(reading.segment.document_id())?,
                },
            },
        };
        Some((rules, &reading.arrivals))
    }

    /// Check the document `reading` brought whole.
    ///
    /// # Errors
    /// Every refusal of the header check and of the authorship check.
    /// [`MurmureError::ForeignSegment`] for amendments of another segment.
    pub(super) fn admit_alone(&self, reading: Alone) -> Result<Admitted, MurmureError> {
        let Alone {
            document_id,
            segment,
            part,
            arrivals,
        } = reading;
        let admit = |kind, rules: Rules<'_>| {
            schema::admit_with(kind, self.channel_id, document_id, |doc| {
                delta::import_arrivals(doc, arrivals, document_id, rules).map(|_| ())
            })
        };
        match part {
            Part::Segment { amendments } => Ok(Admitted::Segment {
                doc: admit(DocumentKind::Segment, Rules::Segment)?,
                amendments,
            }),
            Part::Amendments { segment: read } => {
                let segment_doc = read
                    .as_ref()
                    .or_else(|| self.doc(segment.document_id()))
                    .ok_or(MurmureError::NotHeld(segment.document_id()))?;
                let rules = Rules::Amendments {
                    segment: segment_doc,
                };
                let doc = admit(DocumentKind::Amendments, rules)?;
                let named = schema::string(&schema::header(&doc), HeaderKey::Segment)
                    .and_then(|s| Id::<Segment>::parse_str(&s).ok());
                if named != Some(segment) {
                    return Err(MurmureError::ForeignSegment(document_id));
                }
                Ok(Admitted::Amendments { segment: read, doc })
            }
        }
    }
}
