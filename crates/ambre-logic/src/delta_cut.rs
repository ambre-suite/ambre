//! The deltas of a long run of operations, each small enough for the relay
//! (`SYNC-425`).
//!
//! The relay refuses a delta past its bound, and closes the socket on a frame
//! far past it. A large paste, an import and the work of a day offline all
//! write more than that in one run.

use ambre_core::{Count, DeltaBytes, Octets, Payload};

/// The bytes one delta aims at. The relay takes a delta of 4 MiB
/// (`ambre-spec-budgets.md` section 8), and the seal adds little to it.
pub(crate) const DELTA_GOAL: Count<Octets> = Count::<Octets>::new(1024 * 1024);

/// The operations of `run` in `doc`, as deltas in their order. Each one is
/// [`DELTA_GOAL`] at most, or holds one operation alone.
///
/// # Errors
///
/// The engine cannot export a part of the run.
pub(crate) fn cut(
    doc: &loro::LoroDoc,
    run: loro::IdSpan,
) -> Result<Vec<Payload<DeltaBytes>>, loro::LoroEncodeError> {
    let mut deltas = Vec::new();
    // The parts not exported yet, the first one last.
    let mut left = vec![(run.counter.start, run.counter.end)];
    while let Some((from, to)) = left.pop() {
        let span = loro::IdSpan::new(run.peer, from, to);
        let bytes = doc.export(loro::ExportMode::updates_in_range(vec![span]))?;
        let half = from.midpoint(to);
        if Count::<Octets>::of(bytes.len()) <= DELTA_GOAL || half == from {
            deltas.push(Payload::new(bytes));
        } else {
            left.push((half, to));
            left.push((from, half));
        }
    }
    Ok(deltas)
}
