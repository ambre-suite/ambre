//! The open sessions of an account, as the settings list them
//! (`ambre-spec-session.md` section 3).

use ambre_core::id::{Id, Session};
use ambre_core::{Instant, Relayed};
use serde::{Deserialize, Serialize};

/// What the page asks of its sessions. Each one is answered by the list as it
/// stands after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionAsk {
    /// List them.
    List,
    /// End this one.
    End(Id<Session>),
    /// End every one but this device's.
    EndOthers,
}

/// One open session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenSession {
    pub id: Id<Session>,
    pub place: SessionPlace,
    /// `None` for a device that has not named itself, or whose name does not
    /// open under the keys of this account.
    pub device: Option<DeviceName>,
    /// `None` for a session older than the list.
    pub signed_in_at: Option<Instant<Relayed>>,
    pub last_used_at: Instant<Relayed>,
}

/// Where a session is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionPlace {
    /// On the device that lists.
    Here,
    /// On another device.
    Elsewhere,
}

/// The name a person knows a device by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceName {
    pub browser: Browser,
    pub system: System,
}

/// The browser of a session. The order is the one the sealed name writes, so
/// a new member goes last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Browser {
    Other,
    Chrome,
    Edge,
    Firefox,
    Opera,
    Safari,
    Samsung,
}

/// The system of a session. The order is the one the sealed name writes, so a
/// new member goes last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum System {
    Other,
    Android,
    ChromeOs,
    Ios,
    Linux,
    MacOs,
    Windows,
}

impl Browser {
    /// Every browser, at the place the sealed name gives it.
    pub const ALL: [Self; 7] = [
        Self::Other,
        Self::Chrome,
        Self::Edge,
        Self::Firefox,
        Self::Opera,
        Self::Safari,
        Self::Samsung,
    ];
}

impl System {
    /// Every system, at the place the sealed name gives it.
    pub const ALL: [Self; 7] = [
        Self::Other,
        Self::Android,
        Self::ChromeOs,
        Self::Ios,
        Self::Linux,
        Self::MacOs,
        Self::Windows,
    ];
}
