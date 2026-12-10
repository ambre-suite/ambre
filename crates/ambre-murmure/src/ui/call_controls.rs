//! The controls of a call in the header of a channel (the Murmure calls spec, section 3, the
//! call controls).
//!
//! The page holds the microphone and the peer connection, so the phase of its call lives
//! there. This module decides what the header offers in each phase, and what it tells the
//! user when the browser refuses the microphone. It runs on the host, so its tests need no
//! browser.

use ambre_core::id::{Channel, Id};

/// Why the browser gave the page no microphone (`MURMURE-602`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MicrophoneRefusal {
    /// The user, or a policy of the page, refused the capture.
    Blocked,
    /// The device holds no microphone.
    Missing,
    /// Any other failure: a device in use, or a browser with no capture.
    Unavailable,
}

impl MicrophoneRefusal {
    /// The refusal that the name of a capture error states. The name is the one the browser
    /// gives the `DOMException` of `getUserMedia`. A name this function does not know reads as
    /// `Unavailable`, so every failure tells the user something.
    pub fn from_error_name(name: &str) -> Self {
        match name {
            "NotAllowedError" | "SecurityError" => Self::Blocked,
            "NotFoundError" | "OverconstrainedError" => Self::Missing,
            _ => Self::Unavailable,
        }
    }

    /// What the header tells the user: that the call did not start, and why.
    pub fn notice(self) -> &'static str {
        match self {
            Self::Blocked => ambre_commands::tr!(
                "Microphone blocked: the call did not start",
                "Micro bloqu\u{e9}\u{a0}: l'appel n'a pas d\u{e9}marr\u{e9}"
            ),
            Self::Missing => ambre_commands::tr!(
                "No microphone found: the call did not start",
                "Aucun micro trouv\u{e9}\u{a0}: l'appel n'a pas d\u{e9}marr\u{e9}"
            ),
            Self::Unavailable => ambre_commands::tr!(
                "The microphone did not open: the call did not start",
                "Le micro ne s'est pas ouvert\u{a0}: l'appel n'a pas d\u{e9}marr\u{e9}"
            ),
        }
    }
}

/// Whether the microphone of the page sends its sound into the call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Microphone {
    /// The others hear the member.
    Live,
    /// The others hear silence from the member (`CALL-074`).
    Muted,
}

impl Microphone {
    /// The other state: a press of mute.
    #[must_use]
    pub fn toggled(self) -> Self {
        match self {
            Self::Live => Self::Muted,
            Self::Muted => Self::Live,
        }
    }
}

/// Why the browser gave the call no camera (`MURMURE-623`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraRefusal {
    /// The user, or a policy of the page, refused the capture.
    Blocked,
    /// The device holds no camera.
    Missing,
    /// Any other failure: a camera in use, or a browser with no capture.
    Unavailable,
}

impl CameraRefusal {
    /// The refusal that the name of a capture error states, read as for a microphone. A name
    /// this function does not know reads as `Unavailable`.
    pub fn from_error_name(name: &str) -> Self {
        match MicrophoneRefusal::from_error_name(name) {
            MicrophoneRefusal::Blocked => Self::Blocked,
            MicrophoneRefusal::Missing => Self::Missing,
            MicrophoneRefusal::Unavailable => Self::Unavailable,
        }
    }

    /// What the header tells the user: that the camera did not open, why, and that the call
    /// goes on.
    pub fn notice(self) -> &'static str {
        match self {
            Self::Blocked => ambre_commands::tr!(
                "Camera blocked: the call goes on with its audio",
                "Cam\u{e9}ra bloqu\u{e9}e\u{a0}: l'appel continue avec le son"
            ),
            Self::Missing => ambre_commands::tr!(
                "No camera found: the call goes on with its audio",
                "Aucune cam\u{e9}ra trouv\u{e9}e\u{a0}: l'appel continue avec le son"
            ),
            Self::Unavailable => ambre_commands::tr!(
                "The camera did not open: the call goes on with its audio",
                "La cam\u{e9}ra ne s'est pas ouverte\u{a0}: l'appel continue avec le son"
            ),
        }
    }
}

/// The camera of the call of the page (the Murmure calls spec, section 3, the camera).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Camera {
    /// No camera goes into the call.
    #[default]
    Off,
    /// A press waits for the answer of the browser on the camera.
    Asking,
    /// The camera goes into the call.
    On,
    /// The last press found no camera: the call goes on with its audio (`MURMURE-623`).
    Refused(CameraRefusal),
}

/// What a press of the camera button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraPress {
    /// The press opens the camera.
    Open,
    /// The press stops the camera.
    Stop,
    /// The press does nothing: the browser is still asked.
    Wait,
}

impl Camera {
    /// What a press of the camera button does in this state (`MURMURE-622`).
    pub fn press(self) -> CameraPress {
        match self {
            Self::Off | Self::Refused(_) => CameraPress::Open,
            Self::On => CameraPress::Stop,
            Self::Asking => CameraPress::Wait,
        }
    }

    /// Whether the button reads pressed: the camera goes into the call (`MURMURE-624`).
    pub fn sends(self) -> bool {
        self == Self::On
    }

    /// The refusal the header shows, until the next press or the end of the call.
    pub fn refusal(self) -> Option<CameraRefusal> {
        match self {
            Self::Refused(refusal) => Some(refusal),
            Self::Off | Self::Asking | Self::On => None,
        }
    }

    /// The verb a press of the button performs, whose command names the button
    /// (`CHROME-256`).
    pub fn verb(self) -> ambre_commands::CallVerb {
        match self.press() {
            CameraPress::Stop => ambre_commands::CallVerb::CameraOff,
            CameraPress::Open | CameraPress::Wait => ambre_commands::CallVerb::CameraOn,
        }
    }
}

/// Why the browser gave the call no screen (`MURMURE-634`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShareRefusal {
    /// The user or a policy refused the capture, or the member closed the picker. A browser
    /// names both with one error, so the page cannot tell them apart.
    Refused,
    /// The browser has no screen or window to capture.
    Missing,
    /// Any other failure: a browser with no screen capture, or a capture that did not start.
    Unavailable,
}

impl ShareRefusal {
    /// The refusal that the name of a capture error states. The name is the one the browser
    /// gives the `DOMException` of `getDisplayMedia`. A name this function does not know reads
    /// as `Unavailable`.
    pub fn from_error_name(name: &str) -> Self {
        match name {
            "NotAllowedError" | "SecurityError" => Self::Refused,
            "NotFoundError" => Self::Missing,
            _ => Self::Unavailable,
        }
    }

    /// What the header tells the user: that no screen is shared, and why.
    pub fn notice(self) -> &'static str {
        match self {
            Self::Refused => ambre_commands::tr!(
                "Screen not shared: the share was refused or cancelled",
                "\u{c9}cran non partag\u{e9}\u{a0}: le partage a \u{e9}t\u{e9} refus\u{e9} ou annul\u{e9}"
            ),
            Self::Missing => ambre_commands::tr!(
                "Screen not shared: no screen was found",
                "\u{c9}cran non partag\u{e9}\u{a0}: aucun \u{e9}cran trouv\u{e9}"
            ),
            Self::Unavailable => ambre_commands::tr!(
                "Screen not shared: the capture did not open",
                "\u{c9}cran non partag\u{e9}\u{a0}: la capture ne s'est pas ouverte"
            ),
        }
    }
}

/// The share of a screen of the call of the page (the Murmure calls spec, section 3, the
/// screen).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Share {
    /// No screen goes into the call.
    #[default]
    Off,
    /// A press waits for the browser and the pick of the member.
    Asking,
    /// A screen or a window goes into the call.
    On,
    /// The last press gave no screen (`MURMURE-634`).
    Refused(ShareRefusal),
    /// The screen of another member took over the share of the page (`MURMURE-630`).
    TakenOver,
}

/// What a press of the share button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharePress {
    /// The press asks the browser for a screen.
    Open,
    /// The press stops the share.
    Stop,
    /// The press does nothing: the browser is still asked.
    Wait,
}

impl Share {
    /// What a press of the share button does in this state (`MURMURE-632`).
    pub fn press(self) -> SharePress {
        match self {
            Self::Off | Self::Refused(_) | Self::TakenOver => SharePress::Open,
            Self::On => SharePress::Stop,
            Self::Asking => SharePress::Wait,
        }
    }

    /// Whether the button reads pressed: a screen goes into the call (`MURMURE-633`).
    pub fn sends(self) -> bool {
        self == Self::On
    }

    /// The next state of a share once the screen of another member arrives. A share that goes
    /// on stops, and any other state stays (`MURMURE-630`). A pick
    /// still open stays open: once it ends, its share is the last one and takes the screen.
    #[must_use]
    pub fn on_another_screen(self) -> Self {
        match self {
            Self::On => Self::TakenOver,
            Self::Off | Self::Asking | Self::Refused(_) | Self::TakenOver => self,
        }
    }

    /// What the header tells the user until the next press or the end of the call. It says why
    /// no screen is shared (`MURMURE-634`), or that another member shares (`MURMURE-630`).
    pub fn notice(self) -> Option<&'static str> {
        match self {
            Self::Refused(refusal) => Some(refusal.notice()),
            Self::TakenOver => Some(ambre_commands::tr!(
                "Another member shares the screen now",
                "Un autre membre partage maintenant l'\u{e9}cran"
            )),
            Self::Off | Self::Asking | Self::On => None,
        }
    }

    /// The verb a press of the button performs, whose command names the button
    /// (`CHROME-256`).
    pub fn verb(self) -> ambre_commands::CallVerb {
        match self.press() {
            SharePress::Stop => ambre_commands::CallVerb::StopSharing,
            SharePress::Open | SharePress::Wait => ambre_commands::CallVerb::ShareScreen,
        }
    }
}

/// The phase of the call of the page. A page holds one call at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CallPhase {
    /// No call, and nothing to tell.
    #[default]
    Idle,
    /// A call gesture waits for the answer of the browser on the microphone.
    Asking,
    /// The last call gesture found no microphone: no call started (`MURMURE-601`).
    Refused(MicrophoneRefusal),
    /// The page is in a call.
    InCall(Microphone),
}

impl CallPhase {
    /// The refusal the header shows, until the next call gesture (`MURMURE-602`).
    pub fn refusal(self) -> Option<MicrophoneRefusal> {
        match self {
            Self::Refused(refusal) => Some(refusal),
            Self::Idle | Self::Asking | Self::InCall(_) => None,
        }
    }

    /// Whether a call gesture may open a call now: the page is in none, and asks for none.
    pub fn accepts_a_gesture(self) -> bool {
        matches!(self, Self::Idle | Self::Refused(_))
    }
}

/// What the header offers for a call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallControls {
    /// No control: no channel is shown, or the browser is asked for the microphone.
    None,
    /// The call button, which starts a call in this channel (`MURMURE-599`).
    Start(Id<Channel>),
    /// Mute, in this state, and hang up, in the channel of the call (`MURMURE-603`).
    During(Microphone),
}

impl CallControls {
    /// What the header offers in `phase`, on a pane that shows `shown`, for a call that lives in
    /// `call`. A page in a call offers mute and hang up in the channel of the call alone. Any
    /// other pane offers none, and the call bubble holds them there (`MURMURE-728`).
    pub fn of(phase: CallPhase, shown: Option<Id<Channel>>, call: Option<Id<Channel>>) -> Self {
        match (phase, shown) {
            (CallPhase::InCall(_), _) if call.is_some_and(|c| shown != Some(c)) => Self::None,
            (CallPhase::InCall(microphone), _) => Self::During(microphone),
            (CallPhase::Asking, _) | (CallPhase::Idle | CallPhase::Refused(_), None) => Self::None,
            (CallPhase::Idle | CallPhase::Refused(_), Some(channel)) => Self::Start(channel),
        }
    }
}

/// What the call button of a channel header shows while the page is in no call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallOffer {
    /// No call runs in the channel: the call button starts one (`MURMURE-599`).
    Start,
    /// A call runs in the channel: the join, with the count of its members (`MURMURE-779`).
    /// Its press starts a call, and the relay seats a start in the live call of its channel
    /// (`MURMURE-780`, `MURMURE-594`).
    Join(ambre_core::Count<crate::ui::sidebar::Seated>),
}

impl CallOffer {
    /// What the header offers in `channel`, from the live calls the page knows.
    pub fn of(calls: &crate::LiveCalls, channel: Id<Channel>) -> Self {
        calls
            .of(channel)
            .map_or(Self::Start, |call| Self::Join(call.count()))
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "call_controls_tests.rs"]
mod tests;
