//! The version of a view's request, which the Logic thread's answer echoes.

/// The version of a view's request, echoed by the Logic thread's answer: the
/// view drops an answer older than the last it accepted (`BUS-017`). A
/// distinct family, so a sequence number or a count never takes its place.
/// It crosses the bus, so its serde form is the bare number. It saturates
/// rather than wraps, so a wrapped answer never reads as an older one.
pub enum ViewportVersion {}

impl ambre_core::SeqKind for ViewportVersion {
    type IssueRight = ();
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ViewportVersion");
}

impl ambre_core::seq::Wire for ViewportVersion {}
