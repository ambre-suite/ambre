//! The send window: the deltas of one document that leave for the relay as
//! one (`ambre-spec-sync.md` section 2, the send window).
//!
//! A delta offered with no window open leaves at once, and opens a window of
//! [`SEND_WINDOW`]. A delta offered while a window is open waits for its end.
//! At that end every delta held leaves as one, and that send opens the next
//! window. A lone key therefore pays nothing, and a held one pays at most the
//! window (`SYNC-193`). A document caps at one delta per window, whatever the
//! rate of its keys (`SYNC-192`). The deltas of one window leave merged into
//! one (`SYNC-194`).
//!
//! The window reads no clock of its own: the caller hands it the instant. A
//! test therefore drives it on a simulated clock. A state with no clock never
//! holds a delta, since nothing could end its window.

use crate::delta_cut::{DELTA_GOAL, cut};
use ambre_core::{DeltaBytes, FracMs, Instant, Ms, PageLoad, Payload, TimeSpan};

/// How long a window stays open after a delta leaves.
///
/// The client share of the inter-user budget is 50 ms (README). One key
/// spends about 25 ms of it outside the window, on the targets of
/// `ambre-spec-budgets.md` section 1. The window takes the rest, and section 8
/// of that register holds the sum.
pub(crate) const SEND_WINDOW: TimeSpan<Ms> = TimeSpan::<Ms>::new(25);

/// The window of one document: when it opened, and what waits for its end.
#[derive(Debug, Default)]
pub(crate) struct SendWindow {
    /// The instant the last delta left, while its window may still be open.
    opened: Option<Instant<PageLoad>>,
    /// The deltas that wait for the window to end, oldest first.
    held: Vec<Payload<DeltaBytes>>,
}

impl SendWindow {
    /// Offer the deltas one pass wrote, in order, and return those that leave
    /// now: every delta held, once no window is open at `now`.
    pub(crate) fn offer(
        &mut self,
        now: Option<Instant<PageLoad>>,
        deltas: Vec<Payload<DeltaBytes>>,
    ) -> Vec<Payload<DeltaBytes>> {
        self.held.extend(deltas);
        self.release(now)
    }

    /// Return every delta held when the window is over at `now`, and open the
    /// next window on that send. An open window returns nothing. With no
    /// instant the window is over, since nothing would ever end it.
    pub(crate) fn release(&mut self, now: Option<Instant<PageLoad>>) -> Vec<Payload<DeltaBytes>> {
        if self.held.is_empty() {
            return Vec::new();
        }
        if let (Some(now), Some(end)) = (now, self.end())
            && now < end
        {
            return Vec::new();
        }
        self.opened = now;
        std::mem::take(&mut self.held)
    }

    /// Return every delta held, whatever the window: the document leaves
    /// memory, or the session ends, so no later pass would send them.
    pub(crate) fn flush(&mut self) -> Vec<Payload<DeltaBytes>> {
        std::mem::take(&mut self.held)
    }

    /// The instant the held deltas leave, or `None` when nothing waits.
    pub(crate) fn due(&self) -> Option<Instant<PageLoad>> {
        if self.held.is_empty() {
            return None;
        }
        self.end()
    }

    /// The end of the window opened by the last send.
    fn end(&self) -> Option<Instant<PageLoad>> {
        self.opened.map(|opened| opened.after(window_span()))
    }
}

/// The deltas that leave together, as one delta when they carry one run of one
/// peer's operations, read back from the document that wrote them. A run past
/// [`DELTA_GOAL`] leaves in several, each one the relay takes (`SYNC-425`).
///
/// The engine exports each command's operations past its cursor, so the
/// deltas of one window are one peer's run, end to end. Any other shape, and
/// an export that fails, leave the deltas apart and in order. They still
/// apply, at the cost of one relay write each.
pub(crate) fn merge(
    doc: &loro::LoroDoc,
    deltas: Vec<Payload<DeltaBytes>>,
) -> Vec<Payload<DeltaBytes>> {
    let deltas = own_alone(doc, deltas);
    // A lone delta the relay takes leaves as it is, with no second export.
    if let [] | [_] = deltas.as_slice()
        && deltas.iter().all(|delta| delta.len() <= DELTA_GOAL)
    {
        return deltas;
    }
    let Some(run) = one_run(&deltas) else {
        return deltas;
    };
    match cut(doc, run) {
        Ok(cut) => cut,
        Err(e) => {
            tracing::warn!("Logic: a window could not be exported again, it leaves as is: {e}");
            deltas
        }
    }
}

/// The same deltas, with the operations of this session alone (`AUTHOR-057`).
///
/// The Sync worker signs them for this session. Every member would refuse a
/// delta that holds an operation of another one, and wait for what it lost. An engine writes none, so what is taken out here is a defect to
/// repair, and the console names it.
fn own_alone(doc: &loro::LoroDoc, deltas: Vec<Payload<DeltaBytes>>) -> Vec<Payload<DeltaBytes>> {
    let own = ambre_core::PeerId::new(doc.peer_id());
    if deltas.iter().all(|delta| crate::authored_by(delta, own)) {
        return deltas;
    }
    tracing::error!("Logic: a delta held operations of another session, they stay");
    deltas
        .into_iter()
        .flat_map(|delta| {
            if crate::authored_by(&delta, own) {
                return vec![delta];
            }
            own_run(&delta, own)
                .and_then(|run| cut(doc, run).ok())
                .unwrap_or_default()
        })
        .collect()
}

/// The operations of `own` that `delta` carries, `None` when it carries none.
fn own_run(delta: &Payload<DeltaBytes>, own: ambre_core::PeerId) -> Option<loro::IdSpan> {
    let meta = loro::LoroDoc::decode_import_blob_meta(delta.as_bytes(), false).ok()?;
    let end = *meta.partial_end_vv.get(&own.get())?;
    let start = meta.partial_start_vv.get(&own.get()).copied().unwrap_or(0);
    (start < end).then(|| loro::IdSpan::new(own.get(), start, end))
}

/// The one run of one peer's operations the deltas carry, end to end. It is
/// `None` for two peers, a gap, or a blob no reader decodes.
fn one_run(deltas: &[Payload<DeltaBytes>]) -> Option<loro::IdSpan> {
    let mut run: Option<loro::IdSpan> = None;
    for delta in deltas {
        let meta = loro::LoroDoc::decode_import_blob_meta(delta.as_bytes(), false).ok()?;
        let mut peers = meta.partial_end_vv.iter();
        let (peer, end) = peers.next()?;
        if peers.next().is_some() || meta.partial_start_vv.iter().any(|(p, _)| p != peer) {
            return None;
        }
        let start = meta.partial_start_vv.get(peer).copied().unwrap_or(0);
        run = match run {
            None => Some(loro::IdSpan::new(*peer, start, *end)),
            Some(span) if span.peer == *peer && span.counter.end == start => {
                Some(loro::IdSpan::new(*peer, span.counter.start, *end))
            }
            Some(_) => return None,
        };
    }
    run
}

/// The window on the page clock, which counts fractional milliseconds.
fn window_span() -> TimeSpan<FracMs> {
    SEND_WINDOW.to_fractional()
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "send_window_tests.rs"]
mod tests;
