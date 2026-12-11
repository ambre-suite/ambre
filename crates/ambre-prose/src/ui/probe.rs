//! The keystroke latency probes (`1-Foundations/ambre-spec-budgets.md`
//! section 1).
//!
//! Three budgets govern typing: the local echo, the confirmation and the
//! moved caret. This module turns the times the host reads into those three
//! measures, and owns no clock. The host stamps each one on the browser's
//! timeline, where the profiler shows it.
//!
//! Every time is read on the UI thread, the confirmation included: it ends
//! when the answer reaches the view. No clock crosses a thread.

use crate::message::ProseEvent;
use ambre_core::{Count, Seq};

use crate::ui::state::DraftBuffer;
use ambre_core::Flag as _;
use ambre_core::{FracMs, Instant, PageLoad, TimeSpan};

/// Whether `event` lays the document out again, which is when a moved caret
/// can first be drawn. The host passes the answer to [`KeyProbe::answered`].
pub fn lays_out(event: &ProseEvent) -> bool {
    matches!(event, ProseEvent::LayoutShaped { .. })
}

/// Whether a handled input sent a command to the Logic thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dispatch {
    /// Nothing left: the view acted alone.
    Kept,
    /// A command left.
    Sent,
}

/// Whether an event from the Logic thread laid the document out again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Other,
    Layout,
}

/// A name the probes stamp on the browser's timeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ProbeName {
    /// The echo measure: input to draft updated.
    Echo,
    /// The confirmation measure: input to the Logic thread's acknowledgement
    /// reaching the view.
    Confirm,
    /// The confirmation count: the animation frames that began between the
    /// input and its acknowledgement reaching the view. A count, not a
    /// duration, so it holds at any refresh rate.
    ConfirmFrames,
    /// The caret measure: input to the first frame that shows it.
    Caret,
    /// The relay mark: the main thread took Logic's answers off their
    /// channel. A mark, not a measure: it splits a confirmation in two, the
    /// wait for the relay and the wait for the view.
    Relay,
    /// The draft shaping measure: the paragraphs an edit in flight changes,
    /// shaped on the UI thread for one frame (`PROSE-UI-215`).
    Shape,
}

impl ProbeName {
    /// The name as the profiler shows it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Echo => "ambre:echo",
            Self::Confirm => "ambre:confirm",
            Self::ConfirmFrames => "ambre:confirm-frames",
            Self::Caret => "ambre:caret",
            Self::Relay => "ambre:relay",
            Self::Shape => "ambre:shape-draft",
        }
    }
}

/// One span on the timeline, in milliseconds of the host's clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measure {
    pub name: ProbeName,
    pub start: Instant<PageLoad>,
    pub end: Instant<PageLoad>,
}

impl Measure {
    /// The span from the start to the end.
    #[must_use]
    pub fn duration(&self) -> TimeSpan<FracMs> {
        self.end - self.start
    }
}

/// An input handled and not yet drawn.
#[derive(Clone, Copy, Debug)]
struct Undrawn {
    start: Instant<PageLoad>,
    /// Its effect waits on a layout: a split, a paste, anything the draft
    /// cannot hold. It is drawn by the first frame after the layout.
    needs_layout: Drawing,
}

ambre_core::define_flag! {
    /// Whether an input's effect waits on a layout to be drawn.
    enum Drawing {
        /// The next frame draws it.
        Ready,
        /// A layout must arrive first.
        AwaitsLayout,
    }
}

/// The keystrokes in flight, from their input to their frame.
#[derive(Debug, Default)]
pub struct KeyProbe {
    /// Draft entries awaiting their confirmation, with their input time and
    /// the frame count at that input.
    unconfirmed: Vec<(
        ambre_core::Seq<crate::message::TextAck>,
        Instant<PageLoad>,
        Seq<AnimationFrame>,
    )>,
    /// The animation frames begun so far.
    frame: Seq<AnimationFrame>,
    /// The frame counts of the confirmations since the last take.
    counts: Vec<Count<AnimationFrames>>,
    /// The highest acknowledgement number seen in the draft.
    seen: Option<ambre_core::Seq<crate::message::TextAck>>,
    undrawn: Vec<Undrawn>,
}

impl KeyProbe {
    /// An animation frame began. Called once per frame, before its answers
    /// are applied, whether or not it paints.
    pub fn frame(&mut self) {
        self.frame = self.frame.next();
    }

    /// The frame counts of the confirmations since the last call.
    pub fn take_counts(&mut self) -> Vec<Count<AnimationFrames>> {
        std::mem::take(&mut self.counts)
    }

    /// An input the view consumed, handled from `start` to `now`. The
    /// entries it added to `draft` are echoed now and wait on their
    /// confirmation. `dispatch` says whether a command left: one the draft
    /// does not hold is drawn only once its layout arrives.
    pub fn handled(
        &mut self,
        start: Instant<PageLoad>,
        now: Instant<PageLoad>,
        draft: &DraftBuffer,
        dispatch: Dispatch,
    ) -> Vec<Measure> {
        // Acknowledgement numbers only grow, so an entry above the last one
        // seen is one this input added.
        let fresh: Vec<ambre_core::Seq<crate::message::TextAck>> = draft
            .entries()
            .map(|(seq, _)| seq)
            .filter(|&seq| self.seen.is_none_or(|seen| seq > seen))
            .collect();
        if let Some(&last) = fresh.iter().max() {
            self.seen = Some(last);
        }
        self.unconfirmed
            .extend(fresh.iter().map(|&seq| (seq, start, self.frame)));
        self.undrawn.push(Undrawn {
            start,
            needs_layout: Drawing::from_bool(dispatch == Dispatch::Sent && fresh.is_empty()),
        });
        if fresh.is_empty() {
            return Vec::new();
        }
        vec![Measure {
            name: ProbeName::Echo,
            start,
            end: now,
        }]
    }

    /// An event from the Logic thread was applied at `now`. An entry that
    /// is confirmed, or already gone from the draft, ends its measure.
    pub fn answered(
        &mut self,
        now: Instant<PageLoad>,
        draft: &DraftBuffer,
        answer: Answer,
    ) -> Vec<Measure> {
        let pending: Vec<ambre_core::Seq<crate::message::TextAck>> = draft
            .entries()
            .filter(|&(_, confirmed)| confirmed == crate::ui::state::Confirmation::Pending)
            .map(|(seq, _)| seq)
            .collect();
        let mut measures = Vec::new();
        let frame = self.frame;
        let counts = &mut self.counts;
        self.unconfirmed.retain(|&(seq, start, at)| {
            if pending.contains(&seq) {
                return true;
            }
            counts.push(frame.since(at));
            measures.push(Measure {
                name: ProbeName::Confirm,
                start,
                end: now,
            });
            false
        });
        if answer == Answer::Layout {
            for input in &mut self.undrawn {
                input.needs_layout = Drawing::Ready;
            }
        }
        measures
    }

    /// A frame finished painting at `now`: every input it shows ends its
    /// caret measure.
    pub fn painted(&mut self, now: Instant<PageLoad>) -> Vec<Measure> {
        let mut measures = Vec::new();
        self.undrawn.retain(|input| {
            if input.needs_layout == Drawing::AwaitsLayout {
                return true;
            }
            measures.push(Measure {
                name: ProbeName::Caret,
                start: input.start,
                end: now,
            });
            false
        });
        measures
    }
}

/// The animation frames a confirmation waited for.
pub enum AnimationFrames {}

impl ambre_core::NarrowCount for AnimationFrames {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("FrameCount");
}

/// The probe that numbers the animation frames as they begin. A
/// `Seq<AnimationFrame>` is how many began before a moment: it only grows,
/// and holds at the top rather than wrap.
enum AnimationFrame {}

impl ambre_core::SeqKind for AnimationFrame {
    type IssueRight = ();
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("FrameNumber");
}

/// The gap between two frame numbers counts the frames a confirmation
/// waited for, held at the top of the 32-bit count.
impl ambre_core::CountsSince for AnimationFrame {
    type Count = AnimationFrames;
}

/// The median and the 95th percentile of a set of samples, in the unit the
/// samples carry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Percentiles<T> {
    /// The sample at the middle rank.
    pub median: T,
    /// The sample at the 95th percentile rank.
    pub p95: T,
}

/// The median and the 95th percentile of `samples` sorted by `order`, or
/// `None` for none.
#[must_use]
pub fn percentiles<T: Copy + Default>(
    samples: &[T],
    order: fn(&T, &T) -> std::cmp::Ordering,
) -> Option<Percentiles<T>> {
    if samples.is_empty() {
        return None;
    }
    let mut sorted = samples.to_vec();
    sorted.sort_by(order);
    let at = |q: f64| {
        let rank = (q * (sorted.len() - 1) as f64).round() as usize;
        sorted.get(rank).copied().unwrap_or_default()
    };
    Some(Percentiles {
        median: at(0.5),
        p95: at(0.95),
    })
}

/// The unit tests of the `probe` module.
#[cfg(test)]
#[path = "probe_tests.rs"]
mod tests;
