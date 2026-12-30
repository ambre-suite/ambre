// ambre-app/src/shell/call_bar/mod.rs
// ============================================================================
// The call controls of a Murmure channel header (the Murmure calls spec,
// section 3, the call controls). The page holds the microphone and the peer
// connection. So the view of the controls sits beside the call client of the
// page, with the icons the shell already renders. Murmure decides what the
// header offers (`ambre_murmure::ui::call_controls`), and holds its header.
// ============================================================================

use crate::{call_devices, call_volumes};
use ambre_chrome::CallVerb;
use ambre_chrome::Show;
use ambre_core::{Bounded, Validated};
use ambre_murmure::MurmurePane;
use ambre_murmure::chrome::MurmureRelay;
use ambre_murmure::ui::call_controls::{CallPhase, Microphone};
use ambre_murmure::ui::call_devices::{AudioOnly, DeviceKind, Entry, Panel};
use ambre_murmure::ui::call_ring::{Ring, ring_words};
use ambre_murmure::ui::call_videos::{Voice, Width};
use ambre_murmure::ui::call_volumes::{
    Gain, gain_from_slider, slider_of_gain, slider_of_volume, volume_from_slider,
};
pub(super) use devices::DeviceChoices;
use devices::DevicePanel;
pub(super) use float::{CallFloat, FollowBanner, RingAlert};
use leptos::prelude::*;
use leptos_icons::Icon;

/// The call controls of a channel header and of a phone.
mod controls;
/// The device panel: the device lists, the volumes and the gain.
mod devices;
/// The ring alert, the call bubble and the follow banner.
mod float;
/// The hook the Murmure shots press to follow a participant.
#[cfg(feature = "chrome-gallery")]
mod shots;

pub(super) use controls::{CallBar, PhoneCallControls, run, standing};

use controls::CallIcon;
use controls::CameraButton;
use controls::ChevronOf;
use controls::DevicesChevron;
use controls::HangUpButton;
use controls::MuteButton;
use controls::ShareButton;
