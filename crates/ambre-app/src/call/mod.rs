//! The client of a call on the UI thread (`ambre-spec-call-media.md section 3`, the client of
//! a call).
//!
//! The UI thread holds what only a page holds: the microphone and the peer connection to the
//! SFU (`ARCH-005`). A join spawns the call worker and gives it, and the Sync worker, the two
//! ends of one message channel. The Sync worker hands the sender keys on it, so no key enters
//! the Main instance (`CALL-064`). Each sender and each receiver of the peer connection takes
//! a transform that runs in the call worker. A sender takes it before its track, so no chunk
//! leaves in the clear (`CALL-001`, `CALL-011`).
//!
//! The Sync worker holds the socket of the SFU. So the session descriptions and the TURN
//! servers cross the worker hop, and this module reads them on arrival. The peer connection
//! opens no data channel (`CALL-010`), and the SFU is its one peer (`CALL-008`, `CALL-009`).
//!
//! A call gesture opens the microphone before anything else. A refusal sends no command, so
//! no seat and no call message follow, and the header shows why (`CALL-076`).
//! A mute disables the track and keeps it on its sender, so the SFU reads a silence
//! (`CALL-075`, `ZK-025`).
//!
//! A change of microphone opens the new one first, then replaces the track on the sender. So
//! the encoder and the transform run through it (`CALL-078`, `CALL-079`). Each audio slot plays
//! through an element of its own, which the chosen speaker routes (`CALL-077`, `CALL-082`).
//!
//! Every call carries one video sender, with three VP8 encodings of the camera (`CALL-096`). A
//! join that asks for the camera opens it after the microphone, and a camera that does not open
//! leaves the call on audio alone. The camera button opens or stops the camera during a call.
//! The sender takes or gives up its track by a replace, so the session is never renegotiated
//! (`CALL-100`). Each received video takes the open transform of the camera, then plays into a
//! detached element that the render runtime draws on the canvas (`CALL-015`).
//!
//! The first share of a call adds a screen sender, with one VP8 encoding (`CALL-115`). The share
//! button asks the browser for a screen or a window from its gesture, and the sender takes the
//! track by a replace (`CALL-103`). A refused or a cancelled capture leaves the call as it was
//! (`CALL-109`). The browser that ends the track stops the share (`CALL-108`). The page marks each
//! start of a share to the SFU, through the Sync worker.
//!
//! The tenth video receiver is the screen slot of the SFU, which opens through the transform of
//! the screen. The SFU forwards the last share alone, and tells the former sharer, whose share
//! stops (`CALL-106`, `CALL-107`).
//!
//! The page numbers each receive transform. The call worker tells it the sender of a slot at
//! its first chunk (`CALL-084`). The Sync worker tells it the member of each sender. So the
//! element of the slot plays at the volume of that member (`CALL-087`). A gain set by hand opens
//! the microphone with the automatic gain off. A graph on the send side alone carries it
//! (`CALL-089`, `CALL-091`).

use crate::call_devices;
use crate::call_volumes::{self, GainGraph};
use crate::platform::spawn_call_worker;
use ambre_bus::SyncCommand;
use ambre_core::id::{Call, Channel, Id};
use ambre_core::index::Pos;
use ambre_core::{
    AudioSlots, Bounded, CallWorkerNote, FixedBytes, MediaSlot, Opaque, ParticipantVolume,
    SlotSender, Track, TransformSide, VideoSlots,
};
use ambre_murmure::ui::call_controls::{
    CallPhase, Camera, CameraPress, CameraRefusal, Microphone, MicrophoneRefusal, Share,
    SharePress, ShareRefusal,
};
use ambre_murmure::ui::call_devices::{
    AudioOnly, DeviceChoice, DeviceIds, DeviceKind, Fallback, Resolved,
};
use ambre_murmure::ui::call_volumes::Gain;
use ambre_protocol::signaling::VideoChoice;
use devices::{Opened, first_track, microphone, open_camera, share_refusal_of, watch_end};
pub(crate) use devices::{
    set_gain, switch_microphone, switch_speaker, toggle_mute, watch_level, with_graph,
};
use leptos::prelude::{GetUntracked, Set};
pub use seat::leave_call;
pub(crate) use seat::{join, start};
pub(crate) use share::{set_audio_only, toggle_camera, toggle_share};
pub(crate) use slots::{audio_receivers, camera_track, set_volume};
use slots::{play_at, slot_sender};
use std::rc::Rc;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

/// The microphone, the camera, the speaker and the gain of a call.
mod devices;
/// The start, the join and the leave of a call, and its seat on the SFU.
mod seat;
/// The call session of the page: its join, its media and its controls.
mod session;
/// The camera and the screen share of a call.
mod share;
/// The audio and video slots of the received tracks.
mod slots;

pub(super) use session::{camera, choose_videos, heard, install, phase, share, where_from};

use session::CAMERA;
use session::CAMERA_HEIGHT;
use session::CAMERA_WIDTH;
use session::Drive;
use session::LOGIC;
use session::PAGE_CHOICE;
use session::PHASE;
use session::Player;
use session::SCREEN_CAPTURE_RATE;
use session::SCREEN_HEIGHT;
use session::SCREEN_WIDTH;
use session::SESSION;
use session::SHARE;
use session::STOPPED;
use session::Session;
use session::Stopped;
use session::WHERE;
use session::drive;
use session::send_screen;
use session::to_sync;
