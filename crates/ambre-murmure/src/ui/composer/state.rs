//! The state of the composer, its frame and its bar.

use super::history::History;
use super::painting::body_style;
use super::sending::kept_mentions;
use crate::message::{Mention, MessageAt, MessageDraft, ReplyEcho, StyleMark, TextStyle};
use crate::ui::commands::PendingEdit;
use crate::ui::drafts::ShelfLosses;
use crate::ui::markers::{self, DraftEdit};
use crate::ui::mention_list::{MentionEntry, Offer};
use crate::ui::read_aloud::Say;
use crate::ui::uploads::{UploadFile, Uploads};
use crate::ui::view::WindowWidth;
use ambre_canvas::TextEditor;
use ambre_canvas::theme::{
    FONT_BODY, FONT_UI, FONT_XS, RADIUS_LG, SPACE_1, SPACE_2, SPACE_3, SPACE_4, SPACE_5, SPACE_6,
    SPACE_7, SPACE_8, SPACE_14,
};
use ambre_commands::{Key, KeyBinding, ModifierKeys};
use ambre_core::id::{Channel, Id, Message};
use ambre_core::index::{IdxVec, Pos};
use ambre_core::{Byte, Count, Flags};
use ambre_core::{Px, View};
use ambre_draw::{Color, Point, Rect};
use std::collections::{HashMap, HashSet};

/// The line of who types, while the composer holds an edit.
pub const EDITING_LINE: ambre_commands::TitleWords =
    ambre_commands::words!("Editing a message. Escape cancels.");

/// The words an empty composer shows when the page knows no name for its
/// channel.
pub const COMPOSER_HINT: ambre_commands::TitleWords = ambre_commands::words!("Write a message");

/// The words an empty composer of a thread shows (`MURMURE-800`).
pub const REPLY_HINT: ambre_commands::TitleWords = ambre_commands::words!("Reply\u{2026}");

/// The words an empty composer of a channel shows: `Message #name`
/// (`MURMURE-787`).
pub fn channel_hint(name: Option<&ambre_core::Validated<ambre_core::Name>>) -> String {
    match name {
        Some(name) => {
            let name = name.as_str();
            ambre_commands::trf!("Message #{name}", name = name)
        }
        None => ambre_commands::shown(&COMPOSER_HINT).to_owned(),
    }
}

/// What a press on a control of the composer asks of its region
/// (`MURMURE-792`, `MURMURE-793`). Attach and emoji open a picker of the page,
/// and need nothing of the region.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarPress {
    /// Type `@` at the caret, so the mention list opens.
    Mention,
    /// Send the draft, as Enter does.
    Send,
}

/// The margins of the frame of a channel's field, which the stylesheet sets
/// per width and lays the controls of the page by (`MURMURE-788`). The host
/// reads them from its tokens, so no width lives outside the sheet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameMargins {
    /// From each side of the region to the frame.
    pub side: Px<View>,
    /// From the frame to the foot of the region.
    pub under: Px<View>,
}

impl Default for FrameMargins {
    /// The margins from the tablet width up, which the tests read.
    fn default() -> Self {
        Self {
            side: SPACE_8,
            under: SPACE_7,
        }
    }
}

/// The margin over the frame, while nobody types (`MURMURE-787`).
pub(super) const FRAME_ABOVE: Px<View> = SPACE_3;

/// The width of the attach, emoji and mention controls, with their gaps:
/// the line of who types starts past them. A thread's row lays the same three
/// before its send, so the words of its box end before them (`MURMURE-802`).
pub(super) const BAR_CONTROLS: Px<View> =
    Px::<View>::new(SPACE_14.get() * 3.0 + SPACE_1.get() * 2.0);

/// The width of the send control, which ends the row.
pub(super) const SEND_WIDTH: Px<View> = Px::<View>::new(30.0);

/// The radius of the frame's corners.
pub(super) const FRAME_RADIUS: Px<View> = RADIUS_LG;

/// From the frame's left edge to the text, its line included.
const TEXT_LEFT: Px<View> = Px::<View>::new(SPACE_6.get() + 1.0);

/// From the text to the frame's right edge, its line included.
pub(super) const TEXT_RIGHT: Px<View> = Px::<View>::new(SPACE_5.get() + 1.0);

/// From the frame's top edge to the text, its line included.
pub(super) const TEXT_TOP: Px<View> = SPACE_5;

/// The row of the controls at the foot of the frame (`MURMURE-788`). The
/// three lengths are its height, the gap above it, and the frame under it.
pub const BAR_HEIGHT: Px<View> = SPACE_14;
pub(super) const BAR_ABOVE: Px<View> = SPACE_3;
pub(super) const BAR_UNDER: Px<View> = SPACE_4;

/// The height of the field when it holds no line yet.
pub(super) const MIN_LINE_HEIGHT: Px<View> = Px::<View>::new(FONT_BODY.get() + SPACE_4.get());

/// The family of the composer's text, the one of the message bodies.
pub(super) const FAMILY: ambre_core::FontFamily = ambre_core::FontFamily::Sans;

/// The height of the strip that names who types, above the field.
pub(crate) const TYPING_HEIGHT: Px<View> = Px::<View>::new(FONT_UI.get() + SPACE_4.get());

/// The words beside the box of a thread's composer when the page knows no
/// name for its channel (`MURMURE-531`).
pub const ALSO_IN_CHANNEL: ambre_commands::TitleWords =
    ambre_commands::words!("Also send to the channel");

/// The words beside the box of a thread's composer: `Also send to #name`
/// (`MURMURE-801`).
pub fn also_words(name: Option<&ambre_core::Validated<ambre_core::Name>>) -> String {
    match name {
        Some(name) => {
            ambre_commands::trf!("Also send to #{}", name.as_str())
        }
        None => ambre_commands::shown(&ALSO_IN_CHANNEL).to_owned(),
    }
}

/// The chord that turns the box, named after its words at the desktop width
/// (`MURMURE-544`). The box draws it as the binding spells itself.
pub const ALSO_CHORD: KeyBinding = KeyBinding::new(ModifierKeys::ALT, Key::Enter);

/// The height of the row of files over the field, while the draft has one.
pub(crate) const FILES_HEIGHT: Px<View> = Px::<View>::new(FONT_UI.get() + SPACE_8.get());

/// What ends the chip of a file a press takes off the draft.
pub(super) const REMOVE_MARK: &str = "\u{d7}";

/// What a file still uploading says after its name.
pub const UPLOADING: ambre_commands::TitleWords = ambre_commands::words!("uploading");

/// The side of the box.
pub(super) const BOX_SIZE: Px<View> = Px::<View>::new(14.0);

/// The corner of the box.
pub(super) const BOX_CORNER: ambre_core::Px<ambre_core::Surface> =
    ambre_core::Px::<ambre_core::Surface>::new(4.0);

/// From the frame's left edge to the box, its line included.
pub(super) const BOX_LEFT: Px<View> = Px::<View>::new(SPACE_6.get() + SPACE_3.get() + 1.0);

/// The size of the chord's letters in its keycap (`MURMURE-854`).
pub(in crate::ui) const CHORD_FONT: Px<View> = FONT_XS;

/// The face of the chord's letters: the mono face of a keycap.
pub(in crate::ui) static CHORD_FAMILY: ambre_core::FontFamily = ambre_core::FontFamily::Mono;

/// From the keycap's side to the chord, its line included.
pub(in crate::ui) const KEYCAP_PAD: Px<View> = Px::<View>::new(SPACE_2.get() + 2.0);

/// The line of the keycap's top and sides.
pub(in crate::ui) const KEYCAP_EDGE: Px<View> = Px::<View>::new(1.0);

/// The line of the keycap's foot, heavier than its edge.
pub(in crate::ui) const KEYCAP_FOOT: Px<View> = Px::<View>::new(2.0);

/// The gap from the words to the keycap.
pub(in crate::ui) const KEYCAP_GAP: Px<View> = SPACE_5;

/// The corner of the keycap.
pub(in crate::ui) const KEYCAP_CORNER: ambre_core::Px<ambre_core::Surface> =
    ambre_core::Px::<ambre_core::Surface>::new(5.0);

/// The look of the chord in its keycap: the mono face at the small size, on
/// one line.
pub(in crate::ui) fn chord_look() -> ambre_canvas::Look<'static, Px<View>> {
    ambre_canvas::Look {
        family: Some(&CHORD_FAMILY),
        ..ambre_canvas::Look::body(CHORD_FONT, Px::<View>::new(1000.0))
    }
}

/// What an empty composer of a channel reads, and its ink (`MURMURE-787`).
#[derive(Debug, Clone, Copy)]
pub struct Hint<'a> {
    /// The words: `Message #name`.
    pub words: &'a str,
    /// The words beside the box of a thread: `Also send to #name`.
    pub also: &'a str,
    /// The faint ink of the chrome.
    pub ink: Color,
}

/// The caret the composer drew: its top-left and its height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CaretBox {
    pub at: ambre_core::Point<Px<View>>,
    pub tall: Px<View>,
}

/// How far an input method has come with its word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Composition {
    /// The word is a preview the method may still change.
    Preview,
    /// The method ended, and the word is final.
    Final,
}

/// What a screen reader hears when a key turns the box (`MURMURE-535`).
pub fn also_said(echo: ReplyEcho) -> String {
    let state = if echo == ReplyEcho::AlsoInChannel {
        "checked"
    } else {
        "unchecked"
    };
    format!("{}, {state}", ambre_commands::shown(&ALSO_IN_CHANNEL))
}

/// The line that names the members typing, `None` when nobody types. Past
/// two names it counts no one, so the line stays one short line. A member
/// with no name known reads as "Someone".
pub fn typing_line(
    names: &[Option<ambre_core::Validated<ambre_core::DisplayName>>],
) -> Option<String> {
    let names: Vec<&str> = names
        .iter()
        .map(|name| {
            name.as_ref().map_or(
                ambre_commands::tr!("Someone"),
                ambre_core::Validated::as_str,
            )
        })
        .collect();
    match names.as_slice() {
        [] => None,
        [one] => Some(ambre_commands::trf!("{one} is typing", one = one)),
        [one, two] => Some(ambre_commands::trf!(
            "{one} and {two} are typing",
            one = one,
            two = two
        )),
        _ => Some(ambre_commands::tr!("Several people are typing").to_owned()),
    }
}

/// Whose draft a composer holds: a channel's, or the thread's under a root
/// of the channel. A thread's draft is not its channel's (`MURMURE-525`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DraftOf {
    Channel(Id<Channel>),
    Thread(Id<Channel>, Id<Message>),
}

impl DraftOf {
    /// The channel the draft writes in.
    pub fn channel(self) -> Id<Channel> {
        match self {
            Self::Channel(channel) | Self::Thread(channel, _) => channel,
        }
    }

    /// The region whose composer writes the draft.
    pub fn region(self) -> crate::Region {
        match self {
            Self::Channel(_) => crate::Region::Channel,
            Self::Thread(..) => crate::Region::Thread,
        }
    }

    /// The draft whose composer loads `edit`: its thread's for a reply.
    pub fn of_edit(edit: &PendingEdit) -> Self {
        match edit.at {
            MessageAt::Segment(_) => Self::Channel(edit.channel),
            MessageAt::Thread(root) => Self::Thread(edit.channel, root),
        }
    }
}

impl From<Id<Channel>> for DraftOf {
    fn from(channel: Id<Channel>) -> Self {
        Self::Channel(channel)
    }
}

/// A message the composer of a channel holds for an edit.
pub(super) struct Editing {
    pub(super) at: MessageAt,
    pub(super) message: Id<Message>,
    /// The text the message read when the edit began, and its styles.
    pub(super) original: String,
    pub(super) original_styles: Vec<StyleMark>,
    /// The draft, its history and its mentions the edit put aside, `None`
    /// with no draft.
    pub(super) kept: Option<(TextEditor, History, Option<Marks>)>,
}

/// The mentions and the styles of a draft, and the text whose chars their
/// ranges count.
#[derive(Clone, Default)]
pub(super) struct Marks {
    pub(super) text: String,
    pub(super) mentions: Vec<Mention>,
    pub(super) styles: Vec<StyleMark>,
}

impl Marks {
    /// The mentions `text` leaves whole, once the ranges follow it
    /// (`MURMURE-553`). The styles follow it too.
    pub(super) fn follow(&mut self, text: &str) -> &[Mention] {
        if self.text != text {
            let edit = DraftEdit {
                before: &self.text,
                after: text,
            };
            self.mentions = kept_mentions(edit, &self.mentions);
            self.styles = markers::kept_styles(edit, &self.styles);
            text.clone_into(&mut self.text);
        }
        &self.mentions
    }

    /// The draft `text` sends, its marks followed to it.
    pub(super) fn draft(&mut self, text: String) -> MessageDraft {
        let mentions = self.follow(&text).to_vec();
        MessageDraft {
            text,
            mentions,
            styles: crate::logic::style::normalized(&self.styles),
        }
    }
}

/// The `@` list open in a draft (`MURMURE-551`).
#[derive(Clone)]
pub(super) struct Asking {
    pub(super) of: DraftOf,
    /// The byte of its `@`, and what follows it up to the caret.
    pub(super) at: Pos<Byte>,
    pub(super) query: String,
    /// The entries of the members the view last offered.
    pub(super) offers: IdxVec<MentionEntry, Offer>,
    pub(super) chosen: Pos<MentionEntry>,
}

ambre_core::define_flag! {
    /// What the keys of a region reach.
    pub(super) enum Focus {
        /// The list: the arrows move between its messages.
        List,
        /// The composer: the keys write the draft.
        Composer,
    }

    /// Whether an input method composes in the composer.
    pub(super) enum Composing {
        /// No input method composes: the composer takes its keys.
        Idle,
        /// An input method shows a preview: its keys are its own.
        Preview,
    }

    /// Whether a key changed a draft since the view last asked.
    pub(super) enum Typing {
        /// No key changed one: a caret move or a selection alone.
        Clean,
        /// A key changed one.
        Typed,
    }

    /// Whether a press in the field of the composer holds a drag.
    pub(super) enum Drag {
        /// No press holds one.
        Idle,
        /// A press holds one: a move extends the selection.
        Selecting,
    }
}

/// What the member did between Enter and the paint that sends. It belongs to
/// the next draft (`MURMURE-960`).
pub(super) enum After {
    /// Text the pipe committed.
    Text(String),
    /// A preview of an input method, or its final word.
    Compose(String, Composition),
    /// A key the composer takes.
    Key(Key, Flags<ModifierKeys>),
    /// A press on send.
    Send,
}

/// The composer of a region, and the draft of every channel or thread it
/// showed.
#[derive(Default)]
pub struct Composer {
    /// The draft of each channel or thread the member wrote in. A sent draft
    /// leaves it.
    pub(super) drafts: HashMap<DraftOf, TextEditor>,
    /// The history of each draft, which leaves with it.
    pub(super) histories: HashMap<DraftOf, History>,
    /// The edit each composer holds, in place of its draft.
    pub(super) editing: HashMap<DraftOf, Editing>,
    /// What the keys reach: the composer, or the list.
    pub(super) focus: Focus,
    /// Whether an input method composes: its keys are its own.
    pub(super) composing: Composing,
    /// Enter asked to send this draft.
    pub(super) send: Option<DraftOf>,
    /// What the member did since, in order, for the paint to do after the
    /// send (`MURMURE-960`).
    pub(super) after: Vec<(DraftOf, After)>,
    /// The drafts Enter asked to send while a file of theirs uploads, each
    /// with the text it held then (`MURMURE-930`).
    pub(super) waiting: Vec<(DraftOf, String)>,
    /// Whether a key changed a draft since the view last asked.
    pub(super) typed: Typing,
    /// Whether a press in the field holds a drag.
    pub(super) drag: Drag,
    /// The height of the band at the last paint, `0` with no channel.
    pub(super) band: Px<View>,
    /// Where the text of the field started at the last paint.
    pub(super) origin: ambre_core::Point<Px<View>>,
    /// The threads whose box asks for the reply in the channel too.
    pub(super) also: HashSet<DraftOf>,
    /// The box and its words at the last paint, which a press turns.
    pub(super) also_box: Option<Rect>,
    /// The width of the window: as wide as a desktop, the box names its
    /// chord (`MURMURE-544`).
    pub(super) width: WindowWidth,
    /// The margins of a channel's frame at this width (`MURMURE-788`).
    pub(super) margins: FrameMargins,
    /// The mentions each draft carries (`MURMURE-552`).
    pub(super) marks: HashMap<DraftOf, Marks>,
    /// The `@` list, while a query is open.
    pub(super) asking: Option<Asking>,
    /// The `@` Escape closed the list of: it stays closed while its query
    /// lasts (`MURMURE-554`).
    pub(super) dismissed: Option<(DraftOf, Pos<Byte>)>,
    /// The entry picked, which the next paint writes into the draft.
    pub(super) picked: Option<(DraftOf, Pos<MentionEntry>)>,
    /// A key that can close a marker was typed in this draft: the next paint
    /// looks before the caret (`MURMURE-197`).
    pub(super) closing: Option<DraftOf>,
    /// A line break was typed in this draft: the next paint closes the block
    /// marker of the line it ended (`MURMURE-563`).
    pub(super) breaking: Option<DraftOf>,
    /// The styles chords asked for, which the next paint puts on the
    /// selection or takes off it (`MURMURE-431`).
    pub(super) toggles: Vec<(DraftOf, TextStyle)>,
    /// What the last key of the frame asks the next paint to say
    /// (`MURMURE-571` to `MURMURE-574`).
    pub(super) saying: Option<(DraftOf, Say)>,
    /// What the last paint said, until the view takes it.
    pub(super) said: Option<String>,
    /// The drafts sent since the shelf last read the composer, whose rows
    /// go (`MURMURE-212`).
    pub(super) sent: Vec<DraftOf>,
    /// How many losses of the shelf the composer applied.
    pub(super) losses_seen: Count<ShelfLosses>,
    /// The files each draft carries, and those still uploading.
    pub(super) uploads: Uploads,
    /// Each file chip of the last paint that a press takes off the draft, as
    /// its rectangle and its place in the draft's files.
    pub(super) file_chips: Vec<(Rect, Pos<UploadFile>)>,
    /// The draft the storage cap sent back, with the room its banner takes
    /// over the frame. Its frame reads in the danger colour until it leaves
    /// again (`MURMURE-863`).
    pub(super) held: Option<(DraftOf, Px<View>)>,
}

impl Composer {
    /// Frame the draft `of` as one the storage cap sent back, under a room
    /// of `room` for its banner, or none.
    pub fn hold(&mut self, held: Option<(DraftOf, Px<View>)>) {
        self.held = held;
    }

    /// The room over the frame of `shown` the banner of the cap takes.
    pub(super) fn held_room(&self, shown: DraftOf) -> Px<View> {
        match self.held {
            Some((of, room)) if of == shown => room,
            _ => Px::<View>::ZERO,
        }
    }

    /// The height of the band at the last paint less the room of the
    /// banner: where that banner ends, from the foot of the region.
    pub fn frame_band(&self) -> Px<View> {
        self.band - self.held.map_or(Px::<View>::ZERO, |(_, room)| room)
    }

    /// The files each draft carries, and those still uploading.
    pub fn uploads(&self) -> &Uploads {
        &self.uploads
    }

    /// The same, for the view to hand it an upload or its answer.
    pub fn uploads_mut(&mut self) -> &mut Uploads {
        &mut self.uploads
    }

    /// The height of the band at the last paint, `0` when no channel showed.
    pub fn band(&self) -> Px<View> {
        self.band
    }

    /// The file whose chip the last paint drew under `(x, y)`, by its place
    /// in the files of the draft shown.
    pub fn file_at(&self, at: ambre_core::Point<Px<View>>) -> Option<Pos<UploadFile>> {
        let at = Point::new(at.x.get().into(), at.y.get().into());
        self.file_chips
            .iter()
            .find(|(chip, _)| chip.contains(at))
            .map(|&(_, index)| index)
    }

    /// Whether the draft `of` shows a row of files.
    pub(super) fn has_files(&self, of: DraftOf) -> bool {
        !self.uploads.ready(of).is_empty() || !self.uploads.uploading(of).is_empty()
    }

    /// The send control was pressed: the next paint sends the draft `of`, as
    /// Enter does, so an empty one sends nothing (`MURMURE-793`).
    pub fn ask_send(&mut self, of: DraftOf) {
        if self.send.is_some() {
            self.after.push((of, After::Send));
            return;
        }
        // A draft of files alone has no editor yet, and sends all the same.
        if self.has_files(of) {
            self.opened(of);
        }
        self.send = Some(of);
    }

    /// A file of the draft `of` failed: the send that waited for it does not
    /// leave (`MURMURE-133`).
    pub(crate) fn stop_waiting(&mut self, of: DraftOf) {
        if let Some(at) = self.waiting.iter().position(|(waits, _)| *waits == of) {
            self.waiting.swap_remove(at);
        }
    }

    /// The draft whose send waited and leaves now that its last file landed,
    /// unless its author changed it meanwhile (`MURMURE-930`).
    pub(super) fn resumed(&mut self) -> Option<DraftOf> {
        let landed = self
            .waiting
            .iter()
            .position(|(of, _)| !self.uploads.busy(*of))?;
        let (of, text) = self.waiting.swap_remove(landed);
        (!self.editing(of) && self.draft(of).as_ref() == Some(&text)).then_some(of)
    }

    /// Whether the keys reach the composer.
    pub fn focused(&self) -> bool {
        self.focus == Focus::Composer
    }

    /// The window is `width` wide: the box names its chord on a desktop
    /// alone. `true` when the chord shows or hides.
    pub fn show_chords(&mut self, width: WindowWidth) -> bool {
        std::mem::replace(&mut self.width, width) != width
    }

    /// The stylesheet set the margins of a channel's frame to `margins`.
    /// `true` when they changed.
    pub fn set_margins(&mut self, margins: FrameMargins) -> bool {
        std::mem::replace(&mut self.margins, margins) != margins
    }

    /// Where the text of a channel's field starts, from the left of its
    /// region.
    pub(crate) fn field_left(&self) -> Px<View> {
        self.margins.side + TEXT_LEFT
    }

    /// The keys go back to the list.
    pub fn blur(&mut self) {
        self.focus = Focus::List;
        self.drag = Drag::Idle;
    }

    /// The draft `of` a channel or a thread as its editor holds it, `None`
    /// when the member wrote nothing there. A key typed since the last paint
    /// is not in it.
    pub fn draft(&self, of: impl Into<DraftOf>) -> Option<String> {
        self.drafts.get(&of.into()).map(TextEditor::text)
    }

    /// Whether the composer `of` a channel or a thread holds nothing: no
    /// edit, no text, and no key or undo waiting for the next paint.
    pub fn blank(&self, of: DraftOf) -> bool {
        let idle = self
            .drafts
            .get(&of)
            .is_none_or(|editor| editor.text().is_empty() && !editor.queued());
        let asked = self
            .histories
            .get(&of)
            .is_some_and(|history| !history.asked.is_empty());
        let held = self.after.iter().any(|(held, _)| *held == of);
        idle && !asked && !held && self.composing == Composing::Idle && !self.editing(of)
    }

    /// The text selected in the draft `of` a channel or a thread.
    pub fn selected(&self, of: DraftOf) -> Option<String> {
        self.drafts.get(&of)?.selected_text()
    }

    /// Whether the box of the thread `of` asks for the reply in the channel
    /// too (`MURMURE-531`).
    pub fn also_in_channel(&self, of: DraftOf) -> ReplyEcho {
        if self.also.contains(&of) {
            ReplyEcho::AlsoInChannel
        } else {
            ReplyEcho::ThreadOnly
        }
    }

    /// Check the box of the thread `of`, or uncheck it. A channel's draft
    /// has no box.
    pub fn toggle_also(&mut self, of: DraftOf) {
        if matches!(of, DraftOf::Thread(..)) && !self.also.remove(&of) {
            self.also.insert(of);
        }
    }

    /// The middle of the box at the last paint, `None` with no box shown.
    #[cfg(test)]
    pub(crate) fn also_at(&self) -> Option<ambre_core::Point<Px<View>>> {
        self.also_box.map(|area| {
            let (x, y) = (area.x0 + f64::from(BOX_SIZE.get()) / 2.0, area.center().y);
            ambre_core::Point::new(Px::<View>::new(x as f32), Px::<View>::new(y as f32))
        })
    }

    /// Whether `at` falls on the box or its words at the last paint.
    pub fn on_also(&self, at: ambre_core::Point<Px<View>>) -> bool {
        let at = Point::new(at.x.get().into(), at.y.get().into());
        self.also_box.is_some_and(|area| area.contains(at))
    }

    /// Whether a key changed a draft since the last call. A move of the
    /// caret or a selection changes none.
    pub fn take_typed(&mut self) -> bool {
        std::mem::take(&mut self.typed) == Typing::Typed
    }

    /// What a screen reader hears of the last paint, once
    /// (`MURMURE-571` to `MURMURE-574`).
    pub fn take_said(&mut self) -> Option<String> {
        self.said.take()
    }

    /// The editor of the draft `of`, opened empty on first use.
    pub(super) fn editor(&mut self, of: DraftOf) -> &mut TextEditor {
        self.focus = Focus::Composer;
        self.opened(of)
    }

    /// The editor of the draft `of`, opened empty on first use. The keys stay
    /// where they are.
    fn opened(&mut self, of: DraftOf) -> &mut TextEditor {
        self.drafts
            .entry(of)
            .or_insert_with(|| TextEditor::new("", body_style(Color::BLACK)))
    }

    /// The history of the draft `of`, opened empty on first use.
    pub(super) fn history(&mut self, of: DraftOf) -> &mut History {
        self.histories.entry(of).or_default()
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
