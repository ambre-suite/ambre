use super::*;
use crate::message::BlockId;
use crate::message::DocChar;
use ambre_core::index::Pos;
use ambre_core::{FracMs, Instant, PageLoad, TimeSpan};

fn block() -> BlockId {
    BlockId {
        peer: ambre_core::PeerId::new(1),
        counter: ambre_core::OpCounter::new(0),
    }
}

/// A typed key echoes when handled, confirms when acknowledged, and
/// shows its caret on the next frame.
#[test]
fn a_typed_key_echoes_confirms_and_is_drawn() {
    let mut probe = KeyProbe::default();
    let mut draft = DraftBuffer::default();
    draft.push_str(
        ambre_core::Seq::<crate::message::TextAck>::nth(7),
        "a",
        &block(),
        Pos::<DocChar>::ZERO,
    );
    let echo = probe.handled(
        Instant::<PageLoad>::new(10.0),
        Instant::<PageLoad>::new(10.5),
        &draft,
        Dispatch::Sent,
    );
    assert_eq!(echo.len(), 1);
    assert_eq!(echo[0].name, ProbeName::Echo);
    assert!((echo[0].duration().get() - 0.5).abs() < 1e-9);

    let caret = probe.painted(Instant::<PageLoad>::new(14.0));
    assert_eq!(caret.len(), 1, "the draft shows the key on the next frame");
    assert_eq!(caret[0].name, ProbeName::Caret);

    assert!(
        probe
            .answered(Instant::<PageLoad>::new(15.0), &draft, Answer::Other)
            .is_empty(),
        "not yet confirmed"
    );
    draft.confirm(ambre_core::Seq::<crate::message::TextAck>::nth(7));
    let confirm = probe.answered(Instant::<PageLoad>::new(20.0), &draft, Answer::Other);
    assert_eq!(confirm.len(), 1);
    assert_eq!(confirm[0].name, ProbeName::Confirm);
    assert!((confirm[0].duration().get() - 10.0).abs() < 1e-9);
}

/// An input the draft cannot hold waits for the layout before its caret
/// counts as drawn, and has no echo of its own.
#[test]
fn a_structural_input_is_drawn_after_its_layout() {
    let mut probe = KeyProbe::default();
    let draft = DraftBuffer::default();
    assert!(
        probe
            .handled(
                Instant::<PageLoad>::new(0.0),
                Instant::<PageLoad>::new(1.0),
                &draft,
                Dispatch::Sent
            )
            .is_empty(),
        "no echo without a draft"
    );
    assert!(
        probe.painted(Instant::<PageLoad>::new(5.0)).is_empty(),
        "the frame before the layout shows nothing"
    );
    probe.answered(Instant::<PageLoad>::new(30.0), &draft, Answer::Layout);
    let caret = probe.painted(Instant::<PageLoad>::new(33.0));
    assert_eq!(caret.len(), 1);
    assert!((caret[0].duration().get() - 33.0).abs() < 1e-9);
}

/// An entry confirmed and still in the draft is not counted again when
/// the next key lands.
#[test]
fn a_confirmed_entry_is_counted_once() {
    let mut probe = KeyProbe::default();
    let mut draft = DraftBuffer::default();
    draft.push_str(
        ambre_core::Seq::<crate::message::TextAck>::nth(1),
        "a",
        &block(),
        Pos::<DocChar>::ZERO,
    );
    probe.handled(
        Instant::<PageLoad>::new(0.0),
        Instant::<PageLoad>::new(0.1),
        &draft,
        Dispatch::Sent,
    );
    draft.confirm(ambre_core::Seq::<crate::message::TextAck>::nth(1));
    assert_eq!(
        probe
            .answered(Instant::<PageLoad>::new(0.5), &draft, Answer::Other)
            .len(),
        1
    );
    draft.push_str(
        ambre_core::Seq::<crate::message::TextAck>::nth(2),
        "b",
        &block(),
        Pos::<DocChar>::new(1),
    );
    probe.handled(
        Instant::<PageLoad>::new(1.0),
        Instant::<PageLoad>::new(1.1),
        &draft,
        Dispatch::Sent,
    );
    assert_eq!(
        probe
            .answered(Instant::<PageLoad>::new(1.5), &draft, Answer::Other)
            .len(),
        0,
        "a confirmed entry is not new"
    );
    draft.confirm(ambre_core::Seq::<crate::message::TextAck>::nth(2));
    draft.laid();
    assert_eq!(
        probe
            .answered(Instant::<PageLoad>::new(9.0), &draft, Answer::Layout)
            .len(),
        1
    );
}

/// A burst laid in one pass ends every measure, even when the probe
/// never saw an entry confirmed before it left the draft.
#[test]
fn a_burst_laid_at_once_ends_every_measure() {
    let mut probe = KeyProbe::default();
    let mut draft = DraftBuffer::default();
    draft.push_str(
        ambre_core::Seq::<crate::message::TextAck>::nth(1),
        "a",
        &block(),
        Pos::<DocChar>::ZERO,
    );
    probe.handled(
        Instant::<PageLoad>::new(0.0),
        Instant::<PageLoad>::new(0.1),
        &draft,
        Dispatch::Sent,
    );
    draft.push_str(
        ambre_core::Seq::<crate::message::TextAck>::nth(2),
        "b",
        &block(),
        Pos::<DocChar>::new(1),
    );
    probe.handled(
        Instant::<PageLoad>::new(1.0),
        Instant::<PageLoad>::new(1.1),
        &draft,
        Dispatch::Sent,
    );
    draft.confirm(ambre_core::Seq::<crate::message::TextAck>::nth(1));
    draft.confirm(ambre_core::Seq::<crate::message::TextAck>::nth(2));
    draft.laid();
    let confirm = probe.answered(Instant::<PageLoad>::new(9.0), &draft, Answer::Layout);
    assert_eq!(confirm.len(), 2);
}

/// A caret move sends nothing, so the next frame draws it.
#[test]
fn a_caret_move_is_drawn_by_the_next_frame() {
    let mut probe = KeyProbe::default();
    let draft = DraftBuffer::default();
    assert!(
        probe
            .handled(
                Instant::<PageLoad>::new(0.0),
                Instant::<PageLoad>::new(0.2),
                &draft,
                Dispatch::Kept
            )
            .is_empty()
    );
    assert_eq!(probe.painted(Instant::<PageLoad>::new(4.0)).len(), 1);
}

/// The count is the frames begun between the key and its answer: the
/// frame that echoes it, then the one that applies the answer.
#[test]
fn a_confirmation_counts_the_frames_it_waited() {
    let mut probe = KeyProbe::default();
    let mut draft = DraftBuffer::default();
    probe.frame();
    draft.push_str(
        ambre_core::Seq::<crate::message::TextAck>::nth(1),
        "a",
        &block(),
        Pos::<DocChar>::ZERO,
    );
    probe.handled(
        Instant::<PageLoad>::new(0.0),
        Instant::<PageLoad>::new(0.1),
        &draft,
        Dispatch::Sent,
    );
    probe.frame();
    probe.answered(Instant::<PageLoad>::new(16.0), &draft, Answer::Other);
    assert!(
        probe.take_counts().is_empty(),
        "the echo frame has no answer"
    );
    probe.frame();
    draft.confirm(ambre_core::Seq::<crate::message::TextAck>::nth(1));
    probe.answered(Instant::<PageLoad>::new(33.0), &draft, Answer::Other);
    assert_eq!(probe.take_counts(), [Count::<AnimationFrames>::new(2)]);
    assert!(probe.take_counts().is_empty(), "a count is taken once");
}

/// The frame number holds at its top. A bare `+= 1` panicked there under
/// overflow checks, and a panic kills the worker.
#[test]
fn a_frame_begun_at_the_top_of_the_count_holds_there() {
    let mut probe = KeyProbe {
        frame: Seq::<AnimationFrame>::nth(u64::MAX),
        ..KeyProbe::default()
    };
    probe.frame();
    assert_eq!(probe.frame, Seq::<AnimationFrame>::nth(u64::MAX));
    assert_eq!(
        Seq::<AnimationFrame>::nth(1).since(Seq::<AnimationFrame>::nth(3)),
        Count::<AnimationFrames>::ZERO
    );
    assert_eq!(
        Seq::<AnimationFrame>::nth(u64::MAX).since(Seq::<AnimationFrame>::ZERO),
        Count::<AnimationFrames>::new(u32::MAX)
    );
}

#[test]
fn percentiles_read_the_sorted_samples() {
    assert_eq!(percentiles(&[], TimeSpan::<FracMs>::total_cmp), None);
    let spans: Vec<TimeSpan<FracMs>> = (1..=100)
        .map(|ms| TimeSpan::<FracMs>::new(f64::from(ms)))
        .rev()
        .collect();
    assert_eq!(
        percentiles(&spans, TimeSpan::<FracMs>::total_cmp),
        Some(Percentiles {
            median: TimeSpan::<FracMs>::new(51.0),
            p95: TimeSpan::<FracMs>::new(95.0)
        })
    );
    let frames: Vec<Count<AnimationFrames>> =
        (1..=100).rev().map(Count::<AnimationFrames>::new).collect();
    assert_eq!(
        percentiles(&frames, Count::<AnimationFrames>::cmp),
        Some(Percentiles {
            median: Count::<AnimationFrames>::new(51),
            p95: Count::<AnimationFrames>::new(95)
        })
    );
}
