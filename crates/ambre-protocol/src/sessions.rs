//! One open session of an account, as the relay lists it (`SRV-465`).

use ambre_core::id::{Id, Session};
use ambre_core::{Encoded, Instant, Relayed, SealedDevice};

/// One session of the list the relay answers, in the codec of the socket.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SessionRow {
    pub id: Id<Session>,
    /// The sealed browser and system, `None` until the device names itself.
    pub name: Option<Encoded<SealedDevice>>,
    /// The hour of the sign-in, `None` for a session older than the list.
    pub signed_in_at: Option<Instant<Relayed>>,
    /// The hour of the last renewal.
    pub last_used_at: Instant<Relayed>,
}
