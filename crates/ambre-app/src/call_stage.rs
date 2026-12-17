//! What the video region shows of the call of the page (the Murmure calls spec, section 3, the
//! video region).
//!
//! The page gathers what it alone holds:
//! * the members the Sync worker admitted, and the video slot of each;
//! * the pictures the render runtime holds;
//! * the mute of the member;
//! * the level of each received audio slot.
//!
//! Murmure lays the region out and paints it
//! (`ambre_murmure::ui::call_videos`).
//!
//! The page keeps the page of the grid and the pinned participant, which the member sets by a
//! press. At each change of the grid, the page asks the SFU for the video of each tile. It names
//! each tile by the sender index of its member. The choice reaches the socket of the SFU alone,
//! and nothing of it writes into the channel (the Murmure calls spec, the video region).
//!
//! The level of a slot is read from the decoded audio of its receiver, after the end-to-end
//! decryption, by an analyser per slot. The header extension of each packet carries a level too,
//! in the clear. The SFU can rewrite it, so the outline never reads it (audit `W717`). The
//! analysers feed a muted node alone and never touch the playout. Nothing leaves the page
//! (`ZK-025`).

use std::cell::{Cell, RefCell};

use ambre_canvas::video::{Facing, Fit};
use ambre_core::id::{Id, User};
use ambre_core::index::Pos;
use ambre_core::{Bounded, FracMs, Instant, MeterLevel, OWN_SLOT, PageLoad, SCREEN_SLOT, TimeSpan};
use ambre_murmure::ui::call_controls::CallPhase;
use ambre_murmure::ui::call_float::{Following, Mini, MiniBox, Received};
use ambre_murmure::ui::call_videos::{
    CallPress, CallStage, Fill, GridPages, Layout, Own, Paging, Participant, Picture, Subject,
    Turn, Voice, Voices, Width, grid,
};
use ambre_protocol::signaling::{PHONE_VIDEOS, ReceivedVideos, VIDEOS_PER_RECEIVER, VideoChoice};
use leptos::prelude::{ArcRwSignal, Get, GetUntracked, Set};

use crate::call_volumes;

/// The interval between two readings of the levels of the audio slots: the call speaker row of
/// `ambre-spec-budgets.md section 1`.
const READ_EVERY: TimeSpan<FracMs> = TimeSpan::<FracMs>::new(100.0);

thread_local! {
    /// Who spoke last, by member.
    static VOICES: RefCell<Voices> = RefCell::new(Voices::default());
    /// The camera track the member's own tile draws, under `OWN_SLOT`.
    static OWN_CAMERA: RefCell<Option<web_sys::MediaStreamTrack>> = const { RefCell::new(None) };
    /// When the page last read the levels of the audio slots.
    static READ_AT: Cell<Option<Instant<PageLoad>>> = const { Cell::new(None) };
    /// The analyser of each received audio slot, made at the first reading of a call.
    static EARS: RefCell<Option<Ears>> = const { RefCell::new(None) };
    /// How much of the channel region the call takes, which the fill button sets.
    static FILL: ArcRwSignal<Fill> = ArcRwSignal::new(Fill::Band);
    /// Whether the header shows the list of the participants (the Murmure calls spec, section 3, the video region).
    /// Whether the header shows the panel of the devices (the Murmure calls spec, section 3, the devices).
    static DEVICES: ArcRwSignal<ambre_chrome::Openness> =
        ArcRwSignal::new(ambre_chrome::Openness::Closed);
    static ROSTER: ArcRwSignal<ambre_chrome::Openness> =
        ArcRwSignal::new(ambre_chrome::Openness::Closed);
    /// The page of the grid the member turned to (the Murmure calls spec, the video region).
    static PAGE: ArcRwSignal<Pos<GridPages>> = ArcRwSignal::new(Pos::<GridPages>::new(0));
    /// The participant the member pinned (the Murmure calls spec, the video region).
    static PINNED: ArcRwSignal<Option<Id<User>>> = ArcRwSignal::new(None);
    /// The choice of videos the page last handed the Sync worker, so it hands none twice.
    static CHOSEN: RefCell<Option<VideoChoice>> = const { RefCell::new(None) };
    /// Whether the last stage held a received screen: the first picture of one widens the call
    /// (the Murmure calls spec, section 3, the video region).
    static SCREEN: Cell<Subject> = const { Cell::new(Subject::None) };
    /// The layout and the width of the last stage, which size the pages the header turns.
    static SHAPE: ArcRwSignal<(Layout, Width)> = ArcRwSignal::new((Layout::Band, Width::Wider));
    /// The box of the mini video of the bubble, as the bubble last measured it.
    static MINI_BOX: Cell<Option<MiniBox>> = const { Cell::new(None) };
    /// Whether the bubble shows its mini video, which a press on its faces sets.
    static MINI: ArcRwSignal<Mini> = ArcRwSignal::new(Mini::Folded);
    /// What the mini video of the bubble shows now, which the bubble reads to open its box.
    static MINI_SHOWS: ArcRwSignal<MiniShows> = ArcRwSignal::new(MiniShows::Faces);
    /// The picture of the mini video the last frame drew, so the frame after it erases it.
    static MINI_DRAWN: Cell<Option<Picture>> = const { Cell::new(None) };
    /// The presenter the member follows, which the follow banner shows (the Murmure calls spec, section 3).
    static FOLLOWING: ArcRwSignal<Following> = ArcRwSignal::new(Following::Free);
}

/// What the mini video of the bubble shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MiniShows {
    /// No picture: no screen arrives, and no slot carries the camera of the speaker.
    Faces,
    /// A picture the render runtime draws through the box of the mini video.
    Video,
}

/// The backdrop the render runtime paints under the picture of the mini video. A picture of
/// another aspect then leaves no part of the box open on the canvas below.
const MINI_BACKDROP: ambre_draw::Color = ambre_draw::Color::from_rgb8(0x10, 0x10, 0x12);

/// The bubble publishes the box of its mini video, or `None` while the box does not show.
pub(crate) fn publish_mini_box(mini: Option<MiniBox>) {
    MINI_BOX.with(|m| m.set(mini));
}

/// The box of the mini video, as the bubble last published it.
pub(crate) fn mini_box() -> Option<MiniBox> {
    MINI_BOX.with(Cell::get)
}

/// Whether the bubble shows its mini video, for the faces button.
pub(crate) fn mini() -> ArcRwSignal<Mini> {
    MINI.with(ArcRwSignal::clone)
}

/// The presenter the member follows, for the follow banner.
pub(crate) fn following() -> ArcRwSignal<Following> {
    FOLLOWING.with(ArcRwSignal::clone)
}

/// Whether `member` speaks now, for the ring of its face on the bubble. The page reads the
/// levels of the audio slots first, at most once per interval.
pub(crate) fn voice_of(member: Id<User>) -> Voice {
    let now = crate::host::now();
    hear(now);
    VOICES.with(|voices| voices.borrow().of(member, now))
}

/// Hears `member` speak now, as a slot at the speech level would: the ring of a test.
#[cfg(test)]
pub(crate) fn heard(member: Id<User>) {
    VOICES.with(|voices| {
        voices
            .borrow_mut()
            .hear(member, Bounded::<MeterLevel>::SPEECH, crate::host::now());
    });
}

/// What the mini video shows now, for the box of the bubble.
pub(crate) fn mini_shows() -> ArcRwSignal<MiniShows> {
    MINI_SHOWS.with(ArcRwSignal::clone)
}

/// The picture of the mini video of the bubble, in whichever application the page shows
/// (the Murmure calls spec, section 3). The render runtime draws it, never an element over the
/// canvas (`CALL-015`).
/// It draws a received screen first, then the camera of the member who spoke last. `None` while
/// the bubble is folded or hidden, or while neither video arrives.
fn mini_picture() -> Option<Picture> {
    let on_canvas = mini_box()?.on_canvas(crate::host::canvas_origin());
    if !matches!(crate::call::phase().get_untracked(), CallPhase::InCall(_)) {
        return None;
    }
    // Away from its channel, the page reads the levels of the audio slots for the bubble.
    hear(crate::host::now());
    let live = ambre_canvas::video::live();
    let speaker = VOICES
        .with(|voices| voices.borrow().latest())
        .and_then(|member| {
            call_volumes::videos_of(member)
                .into_iter()
                .find(|slot| live.contains(slot))
        });
    let received = Received {
        screen: live.contains(&SCREEN_SLOT).then_some(SCREEN_SLOT),
        speaker,
    };
    // The mini video covers its box with a face, and shows a screen whole (the Murmure calls spec, the look of a call).
    received.mini().map(|slot| Picture {
        slot,
        dest: on_canvas,
        facing: Facing::AsSent,
        fit: if slot == SCREEN_SLOT {
            Fit::Contain
        } else {
            Fit::Cover
        },
    })
}

/// What the mini video of the bubble asks of the overlay of the frame. The overlay repaints at
/// each frame while the mini video shows a picture, and once more to erase it. The content layer
/// keeps its paint (the call video paint row of `ambre-spec-budgets.md`).
pub(crate) fn mini_overlay() -> ambre_canvas::LayerRepaint {
    let now = mini_picture();
    let before = MINI_DRAWN.with(|drawn| drawn.replace(now));
    let shows = if now.is_some() {
        MiniShows::Video
    } else {
        MiniShows::Faces
    };
    MINI_SHOWS.with(|signal| {
        if signal.get_untracked() != shows {
            signal.set(shows);
        }
    });
    if now.is_some() || before.is_some() {
        ambre_canvas::LayerRepaint::Redraw
    } else {
        ambre_canvas::LayerRepaint::Reuse
    }
}

/// Paints the mini video of the bubble over the overlay of any application: its backdrop, then
/// the current picture of its slot (`CALL-015`).
pub(crate) fn paint_mini(surface: &mut ambre_canvas::WgpuSurface<'_>) {
    let Some(picture) = MINI_DRAWN.with(Cell::get) else {
        return;
    };
    ambre_draw::DrawSurface::fill_rect(surface, picture.dest, MINI_BACKDROP);
    surface.draw_video(picture.slot, picture.dest, picture.facing, picture.fit);
}

/// The phone width of the adaptive layout, in CSS pixels: the width the stylesheet switches at
/// (`ambre-spec-adaptive-layout.md section 2`).
const PHONE_WIDTH: ambre_core::Px<ambre_core::View> =
    ambre_core::Px::<ambre_core::View>::new(600.0);

/// The width of the page, read from the window as the stylesheet reads it (the Murmure layout
/// spec, section 1).
pub(crate) fn width() -> Width {
    width_in(web_sys::window())
}

/// The width of `window`, as [`width`] reads the window of the page. An element reads the window
/// of its own document, which a frame of a test sets apart.
pub(crate) fn width_in(window: Option<web_sys::Window>) -> Width {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the width of a window fits an f32"
    )]
    let wide = window
        .and_then(|w| w.inner_width().ok())
        .and_then(|w| w.as_f64())
        .is_none_or(|w| ambre_core::Px::<ambre_core::View>::new(w as f32) >= PHONE_WIDTH);
    if wide { Width::Wider } else { Width::Phone }
}

/// The count of videos a choice of `width` names. That is the phone count or the desktop count of
/// the call row of `ambre-spec-budgets.md section 1` (the Murmure calls spec, the video region).
pub(crate) const fn videos_of(width: Width) -> ambre_core::Count<ReceivedVideos> {
    match width {
        Width::Phone => PHONE_VIDEOS,
        Width::Wider => VIDEOS_PER_RECEIVER,
    }
}

/// The layout and the width of the last stage, for the round call controls of a phone.
pub(crate) fn shape() -> ArcRwSignal<(Layout, Width)> {
    SHAPE.with(ArcRwSignal::clone)
}

/// How much of the channel region the call takes, for the fill button.
pub(crate) fn fill() -> ArcRwSignal<Fill> {
    FILL.with(ArcRwSignal::clone)
}

/// Widens the call to the whole channel region, or brings back the band: the press of the fill
/// button. Nothing leaves the page (the Murmure calls spec, section 3, the video region).
pub(crate) fn toggle_fill() {
    FILL.with(|fill| fill.set(fill.get_untracked().toggled()));
}

/// Whether the header shows the list of the participants of the call.
pub(crate) fn roster() -> ArcRwSignal<ambre_chrome::Openness> {
    ROSTER.with(ArcRwSignal::clone)
}

/// Whether the header shows the panel of the devices, for the devices button and the palette.
pub(crate) fn devices() -> ArcRwSignal<ambre_chrome::Openness> {
    DEVICES.with(ArcRwSignal::clone)
}

/// The page of the grid the member turned to, for the page buttons of the header.
pub(crate) fn page() -> ArcRwSignal<Pos<GridPages>> {
    PAGE.with(ArcRwSignal::clone)
}

/// The participant the member pinned, for the pin buttons of the list.
pub(crate) fn pinned() -> ArcRwSignal<Option<Id<User>>> {
    PINNED.with(ArcRwSignal::clone)
}

/// The page of the grid and the count of its pages, for `participants` in the order the call
/// admitted them. Read by a reactive view, it tracks the page and the pin.
pub(crate) fn paging(participants: &[Id<User>]) -> Paging {
    let (page, pinned) = (page().get(), pinned().get());
    let (layout, width) = SHAPE.with(Get::get);
    grid(participants, pinned, page, layout, width).paging
}

/// Hands the page a press on the video region (the Murmure calls spec, the video region).
pub(crate) fn press(press: CallPress) {
    match press {
        CallPress::Turn(way) => turn(way),
        CallPress::Pin(member) => toggle_pin(member),
    }
}

/// Shows the page before or after: an arrow of the grid or a page button of the header. Nothing
/// leaves the page but the choice of videos the next paint makes (the Murmure calls spec).
pub(crate) fn turn(way: Turn) {
    let participants = call_volumes::participants().get_untracked();
    let (page, pinned) = (
        PAGE.with(GetUntracked::get_untracked),
        PINNED.with(GetUntracked::get_untracked),
    );
    let (layout, width) = SHAPE.with(GetUntracked::get_untracked);
    let turned = grid(&participants, pinned, page, layout, width)
        .paging
        .turned(way);
    PAGE.with(|p| p.set(turned));
}

/// Pins `member`, or unpins it when it is pinned. A press on its tile or on its pin button asks
/// for it (the Murmure calls spec, the video region).
pub(crate) fn toggle_pin(member: Id<User>) {
    PINNED.with(|pinned| {
        let next = (pinned.get_untracked() != Some(member)).then_some(member);
        pinned.set(next);
    });
}

/// Asks the SFU for the video of each tile `stage` shows, the pinned one large. The choice names
/// each member by its sender index (the Murmure calls spec, the video region). A choice the page
/// made already leaves nothing. A call with no other participant asks nothing yet.
fn choose(stage: &CallStage) {
    let wanted = stage.wanted();
    let senders: Vec<_> = wanted
        .members
        .iter()
        .filter_map(|member| call_volumes::sender_of(*member))
        .collect();
    let large = wanted.large.and_then(call_volumes::sender_of);
    let Ok(choice) = VideoChoice::new(senders, large, videos_of(wanted.width)) else {
        return;
    };
    let fresh = CHOSEN.with(|chosen| {
        let chosen = &mut *chosen.borrow_mut();
        let fresh =
            chosen.as_ref() != Some(&choice) && !(chosen.is_none() && choice.senders().is_empty());
        if fresh {
            *chosen = Some(choice.clone());
        }
        fresh
    });
    if fresh {
        crate::call::choose_videos(choice);
    }
}

/// What the video region of the channel `shown` shows of the call of the page, `None` out of a
/// call or in another channel. `me` names the member, whose own tile shows its initials.
pub(crate) fn stage(
    me: Option<Id<User>>,
    shown: Option<ambre_core::id::Id<ambre_core::id::Channel>>,
) -> Option<CallStage> {
    let CallPhase::InCall(microphone) = crate::call::phase().get_untracked() else {
        return None;
    };
    // Another channel shows no video region, since the call floats over it. Its choice of videos
    // stays as it was (the Murmure calls spec, section 3).
    let call = crate::call::where_from()
        .get_untracked()
        .map(|(channel, _)| channel);
    if call.is_some() && call != shown {
        return None;
    }
    let now = crate::host::now();
    hear(now);
    own_camera(crate::call::camera_track());
    let live = ambre_canvas::video::live();
    let others: Vec<Participant> = call_volumes::participants()
        .get_untracked()
        .into_iter()
        .map(|member| Participant {
            member,
            // The screen slot draws in the scene, never in the tile of its sharer.
            video: call_volumes::videos_of(member)
                .into_iter()
                .find(|slot| *slot != SCREEN_SLOT && live.contains(slot)),
            voice: VOICES.with(|voices| voices.borrow().of(member, now)),
        })
        .collect();
    // A pinned member who left frees the pin, and a page past the last shows the last.
    let pinned = PINNED
        .with(GetUntracked::get_untracked)
        .filter(|member| others.iter().any(|p| p.member == *member));
    let screen = live.contains(&SCREEN_SLOT).then_some(SCREEN_SLOT);
    // The scene names the member whose sender the screen slot carries.
    let sharer = screen.and_then(|_| {
        others
            .iter()
            .map(|p| p.member)
            .find(|member| call_volumes::videos_of(*member).contains(&SCREEN_SLOT))
    });
    // The first picture of a screen widens the call into the scene, once (the Murmure calls
    // spec, the video region).
    let now_screen = Subject::of(screen.as_ref());
    let before = SCREEN.with(|s| s.replace(now_screen));
    let fill = FILL.with(GetUntracked::get_untracked);
    let widened = fill.after_screen(before, now_screen);
    if widened != fill {
        FILL.with(|f| f.set(widened));
    }
    let stage = CallStage {
        others,
        page: PAGE.with(GetUntracked::get_untracked),
        pinned,
        screen,
        sharer,
        own: Own {
            member: me,
            video: live.contains(&OWN_SLOT).then_some(OWN_SLOT),
            microphone,
        },
        fill: widened,
        width: width(),
    };
    let shape = (stage.layout(), stage.width);
    if SHAPE.with(GetUntracked::get_untracked) != shape {
        SHAPE.with(|s| s.set(shape));
    }
    let paging = stage.grid().paging;
    if PAGE.with(GetUntracked::get_untracked) != paging.page {
        PAGE.with(|page| page.set(paging.page));
    }
    if PINNED.with(GetUntracked::get_untracked) != stage.pinned {
        PINNED.with(|p| p.set(stage.pinned));
    }
    choose(&stage);
    Some(stage)
}

/// Hands the render runtime the camera the member sends, under `OWN_SLOT`, and takes it back
/// once the camera stops. The track is the one the video sender carries, so the preview adds no
/// capture and no session description (`CALL-100`).
fn own_camera(track: Option<web_sys::MediaStreamTrack>) {
    // A track is told apart by its identifier, which the browser draws per track.
    let shown = OWN_CAMERA.with(|own| own.borrow().as_ref().map(web_sys::MediaStreamTrack::id));
    if shown == track.as_ref().map(web_sys::MediaStreamTrack::id) {
        return;
    }
    match track.as_ref() {
        Some(track) => ambre_canvas::video::show(OWN_SLOT, track),
        None => ambre_canvas::video::forget(OWN_SLOT),
    }
    OWN_CAMERA.with(|own| *own.borrow_mut() = track);
}

/// Reads the level of each audio slot, once per interval, and keeps who speaks.
fn hear(now: Instant<PageLoad>) {
    let due = READ_AT.with(|at| at.get().is_none_or(|at| now - at >= READ_EVERY));
    if !due {
        return;
    }
    READ_AT.with(|at| at.set(Some(now)));
    let receivers = crate::call::audio_receivers();
    EARS.with(|ears| {
        let mut ears = ears.borrow_mut();
        if ears.is_none() {
            *ears = Ears::new();
        }
        let Some(ears) = ears.as_mut() else {
            return;
        };
        ears.keep(&receivers);
        for (receiver, slot) in &receivers {
            let (Some(member), Some(level)) = (
                call_volumes::member_in(*slot),
                ears.level(*slot, &receiver.track()),
            ) else {
                continue;
            };
            VOICES.with(|voices| voices.borrow_mut().hear(member, level, now));
        }
    });
}

/// The samples of the window each analyser reads. At 48 kHz they last less than the interval of
/// the call speaker row of `ambre-spec-budgets.md section 1`, so two readings share no sample.
/// The analyser takes a power of two.
const EAR_WINDOW: u32 = 4_096;

/// The analyser of each received audio slot, on the decoded track of its receiver (audit
/// `W717`). The level is the root mean square of the last window, the scale of the level of
/// speech of the call speaker row.
struct Ears {
    context: web_sys::AudioContext,
    /// A muted node that every analyser feeds and the context pulls. Firefox reads nothing from
    /// an analyser that no node pulls.
    sink: web_sys::GainNode,
    slots: Vec<Ear>,
}

/// The analyser of one slot, and the track that feeds it.
struct Ear {
    slot: Pos<ambre_core::AudioSlots>,
    /// The identifier of the track, which the browser draws per track.
    track: String,
    source: web_sys::MediaStreamAudioSourceNode,
    analyser: web_sys::AnalyserNode,
}

impl Ear {
    /// Takes the nodes of the slot out of the graph.
    fn unplug(&self) {
        let _ = self.source.disconnect();
        let _ = self.analyser.disconnect();
    }
}

impl Ears {
    /// A graph with no slot yet. The member joined the call by a gesture, so the browser lets
    /// the context run.
    fn new() -> Option<Self> {
        let context = web_sys::AudioContext::new().ok()?;
        let sink = context.create_gain().ok()?;
        sink.gain().set_value(0.0);
        sink.connect_with_audio_node(&context.destination()).ok()?;
        Some(Self {
            context,
            sink,
            slots: Vec::new(),
        })
    }

    /// Drops the analyser of each slot that no receiver carries any more.
    fn keep(&mut self, receivers: &[(web_sys::RtcRtpReceiver, Pos<ambre_core::AudioSlots>)]) {
        self.slots.retain(|ear| {
            let kept = receivers.iter().any(|(_, slot)| *slot == ear.slot);
            if !kept {
                ear.unplug();
            }
            kept
        });
    }

    /// The level of the last window of `track`, the decoded audio of `slot`. A new track of the
    /// slot takes a new analyser. `None` while the graph refuses the track.
    fn level(
        &mut self,
        slot: Pos<ambre_core::AudioSlots>,
        track: &web_sys::MediaStreamTrack,
    ) -> Option<Bounded<MeterLevel>> {
        if self.context.state() != web_sys::AudioContextState::Running {
            let _ = self.context.resume();
        }
        let id = track.id();
        if let Some(at) = self
            .slots
            .iter()
            .position(|ear| ear.slot == slot && ear.track != id)
        {
            self.slots.swap_remove(at).unplug();
        }
        if !self.slots.iter().any(|ear| ear.slot == slot) {
            let stream = web_sys::MediaStream::new().ok()?;
            stream.add_track(track);
            let source = self.context.create_media_stream_source(&stream).ok()?;
            let analyser = self.context.create_analyser().ok()?;
            analyser.set_fft_size(EAR_WINDOW);
            source.connect_with_audio_node(&analyser).ok()?;
            analyser.connect_with_audio_node(&self.sink).ok()?;
            self.slots.push(Ear {
                slot,
                track: id,
                source,
                analyser,
            });
        }
        let ear = self.slots.iter().find(|ear| ear.slot == slot)?;
        // The samples cross through an array of the JavaScript heap: the analyser refuses a
        // view of the shared memory of the Main instance.
        let window = js_sys::Float32Array::new_with_length(ear.analyser.fft_size());
        ear.analyser
            .get_float_time_domain_data_with_f32_array(&window);
        Some(ambre_murmure::ui::call_volumes::level(&window.to_vec()))
    }

    /// Ends the graph with its call.
    fn close(&self) {
        for ear in &self.slots {
            ear.unplug();
        }
        let _ = self.context.close();
    }
}

/// Forgets who spoke: the call ended.
pub(crate) fn forget() {
    VOICES.with(|voices| voices.borrow_mut().clear());
    READ_AT.with(|at| at.set(None));
    if let Some(ears) = EARS.with(|ears| ears.borrow_mut().take()) {
        ears.close();
    }
    OWN_CAMERA.with(|own| *own.borrow_mut() = None);
    FOLLOWING.with(|following| following.set(Following::Free));
    FILL.with(|fill| fill.set(Fill::Band));
    ROSTER.with(|roster| roster.set(ambre_chrome::Openness::Closed));
    PAGE.with(|page| page.set(Pos::<GridPages>::new(0)));
    PINNED.with(|pinned| pinned.set(None));
    CHOSEN.with(|chosen| *chosen.borrow_mut() = None);
    SCREEN.with(|s| s.set(Subject::None));
    SHAPE.with(|s| s.set((Layout::Band, Width::Wider)));
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "call_stage_tests.rs"]
mod tests;
