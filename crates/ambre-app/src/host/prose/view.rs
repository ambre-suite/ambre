//! The Prose view and its wiring.

use ambre_bus::{Feed, Outbox, Port, SendOutcome, UiEvent};
use ambre_canvas::theme::{Theme, ThemeControl};
use ambre_canvas::{
    BusyLevel, BusyPublisher, ContentKind, ContentRepaint, FrameStats, LayerRepaint,
    NoticePublisher, RepaintPlan, TextCache, TextInput, WgpuSurface,
};
use ambre_core::id::{Document, Id};
use ambre_core::{Authored, Instant, PageLoad};
use ambre_core::{CanvasCss, Css, Point, Px, Size, View};
use ambre_draw::{DrawSurface, ParleyBrush, Rect};
use ambre_prose::chrome::ProseSignals;
use ambre_prose::message::BlockId;
use ambre_prose::message::{ProseCommand, ProseEvent, WordCount};
use ambre_prose::ui::input::ProseInput;
use ambre_prose::ui::probe::{Answer, KeyProbe, Measure, ProbeName};
use ambre_prose::ui::state::{ProseUiState, send_edit, send_request, status_figures};
use leptos::prelude::*;
use parley::{FontContext, LayoutContext};

use super::download::download;
use super::palette::page_palette;

/// What the panel reads of a table, and the writes of its controls.
#[path = "view_table.rs"]
mod table;

/// Where the canvas's top-left corner sits on the page. The chrome moves the
/// view's positions onto the page by it. A canvas pixel is a CSS pixel
/// (`CANVAS-032`), so the offset is the whole conversion.
pub(crate) fn canvas_origin() -> Point<Px<Css>> {
    web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.query_selector(".ambre-canvas").ok().flatten())
        .map_or_else(Point::default, |el| {
            let r = el.get_bounding_client_rect();
            Point::new(
                Px::<Css>::new(r.left() as f32),
                Px::<Css>::new(r.top() as f32),
            )
        })
}

/// One open Prose document on the canvas.
pub struct ProseView {
    pub(super) document_id: Id<Document>,
    /// The one path out: a full channel holds an edit here (`BUS-011`), and
    /// drops a request the page asks again (`BUS-023`).
    pub(super) outbox: Outbox<ProseCommand>,
    pub(super) busy_pub: BusyPublisher,
    /// What the shell shows the user when the page cannot, such as a reply
    /// lost with its thread (`PROSE-UI-232`).
    notices: NoticePublisher,
    from_logic: Feed<ProseEvent>,
    pub(super) state: ProseUiState,
    theme_ctl: ThemeControl,
    theme: Theme,
    pub(super) size: (Px<View>, Px<View>),
    /// Something visible changed since the last content paint.
    pub(super) dirty: bool,
    /// The shared pipe, whose live region carries the announcements.
    pub(super) text_input: TextInput,
    /// The block the last announcement named.
    announced: Option<BlockId>,
    /// The misspelled word the caret last announced, so a move inside it
    /// says nothing again (`PROSE-UI-469`).
    announced_misspelling: Option<ambre_prose::ui::a11y::AnnouncedWord>,
    pub(super) fatal: bool,
    /// The five figures as the status bar slot shows them.
    figures: RwSignal<Option<ambre_prose::ui::state::StatusFigures>>,
    shown: Option<(
        WordCount,
        ambre_core::index::Pos<ambre_prose::message::Page>,
    )>,
    /// The zoom chip of the status bar: the chip writes a factor, the view
    /// applies it and writes back what it shows (`CHROME-206`).
    zoom: RwSignal<ambre_core::Scale<ambre_core::Doc, View>>,
    /// The factor the chip last read from the view. A signal that differs
    /// from it holds a factor the chip asked for.
    zoom_shown: ambre_core::Scale<ambre_core::Doc, View>,
    pub(super) annotations: ProseSignals,
    /// The layout context the draft is shaped with.
    layout_cx: LayoutContext<ParleyBrush>,
    /// The clock of the last frame, to count presses in place.
    pub(super) now: Instant<PageLoad>,
    /// The keystrokes in flight, from their input to their frame.
    pub(super) probe: KeyProbe,
    pub(super) timeline: super::super::probe::Timeline,
    /// The last pointer over the canvas, the point a `Ctrl` wheel zooms
    /// about (`ZOOM-003`).
    pub(super) pointer: Option<Point<Px<View>>>,
}

/// The width and the height of a canvas box, as the view pixels the page
/// lays out against. A view pixel is a CSS pixel in size (`CANVAS-032`).
fn view_size(size: Size<Px<CanvasCss>>) -> (Px<View>, Px<View>) {
    (
        Px::<View>::new(size.width.get() as f32),
        Px::<View>::new(size.height.get() as f32),
    )
}

/// The wiring of a page view: its channels to the Logic thread, its text
/// pipe, its publishers and its chrome signals. The launcher builds the parts
/// and fills one per view.
pub struct ProseWiring {
    /// The queue to the Logic thread.
    pub to_logic: Port<ProseCommand>,
    /// The queue from the Logic thread.
    pub from_logic: Feed<ProseEvent>,
    /// The shared text pipe.
    pub text_input: TextInput,
    /// The active theme.
    pub theme_ctl: ThemeControl,
    /// The status bar slot the view fills with its figures.
    pub figures: RwSignal<Option<ambre_prose::ui::state::StatusFigures>>,
    /// The zoom chip of the status bar slot.
    pub zoom: RwSignal<ambre_core::Scale<ambre_core::Doc, View>>,
    /// The annotation signals the view shares with the shell.
    pub annotations: ProseSignals,
    /// The level a full outbox raises.
    pub busy_pub: BusyPublisher,
    /// What the page must tell the user and cannot show on the page.
    pub notices: NoticePublisher,
}

impl ProseView {
    /// A view of `document_id` in a canvas box of `size`, wired by `wiring`.
    pub fn new(document_id: Id<Document>, size: Size<Px<CanvasCss>>, wiring: ProseWiring) -> Self {
        let ProseWiring {
            to_logic,
            from_logic,
            text_input,
            theme_ctl,
            figures,
            zoom,
            annotations,
            busy_pub,
            notices,
        } = wiring;
        // A page is never embedded, so it always owns the pipe it is handed.
        text_input.name_content(ContentKind::Page);
        let theme = theme_ctl.get();
        let size = view_size(size);
        let mut state = ProseUiState::default();
        state.resize(size.0, size.1);
        let zoom_shown = state.viewport.zoom;
        Self {
            document_id,
            outbox: Outbox::new(to_logic),
            busy_pub,
            notices,
            from_logic,
            state,
            theme_ctl,
            theme,
            size,
            dirty: true,
            text_input,
            announced: None,
            announced_misspelling: None,
            fatal: false,
            figures,
            shown: None,
            zoom,
            zoom_shown,
            annotations,
            layout_cx: LayoutContext::new(),
            now: Instant::<PageLoad>::new(0.0),
            probe: KeyProbe::default(),
            timeline: super::super::probe::Timeline::new(),
            pointer: None,
        }
    }

    fn signal_fatal(&mut self, message: &str) {
        if !self.fatal {
            self.fatal = true;
            ambre_canvas::signal_fatal(message);
        }
    }

    pub fn update(&mut self) {
        self.probe.frame();
        loop {
            match self.from_logic.try_recv() {
                Ok(
                    UiEvent::Viewport { document_id, event }
                    | UiEvent::Presence { document_id, event },
                ) if document_id == self.document_id => {
                    let answer = if ambre_prose::ui::probe::lays_out(&event) {
                        Answer::Layout
                    } else {
                        Answer::Other
                    };
                    self.state.apply_event(&event);
                    let answered =
                        self.probe
                            .answered(super::super::probe::now(), &self.state.draft, answer);
                    self.timeline.record(answered);
                    self.timeline
                        .count(ProbeName::ConfirmFrames, self.probe.take_counts());
                    if let Some(file) = self.state.take_export() {
                        download(&file.filename, &file.media_type, &file.bytes);
                    }
                    self.dirty = true;
                }
                Ok(UiEvent::FatalError { cause }) => {
                    self.signal_fatal(ambre_chrome::commands::failure::fatal(cause))
                }
                Ok(_) => {}
                Err(ambre_bus::conduit::TryRecvError::Empty) => break,
                Err(ambre_bus::conduit::TryRecvError::Disconnected) => {
                    self.signal_fatal(ambre_chrome::commands::tr!("Logic thread disconnected"));
                    break;
                }
            }
        }
        // An accepted or rejected suggestion takes its popover along.
        self.publish_hover();
        self.drop_lost_drafts();
        self.take_intent();
        self.take_format();
        self.take_page();
        self.take_text_write();
        self.take_table_write();
        self.take_table_pick();
        self.take_ruler();
        self.take_bar_jump();
        self.take_slash_pick();
        self.sync_page_breaks();
        self.sync_ruler_shown();
        self.sync_formatting_marks();
        self.sync_zoom();
        self.publish_toolbar();
        // The input held behind a structural command goes out once the
        // Logic thread answered it, unless an edit still waits in the outbox.
        if !self.fatal && !self.outbox.is_busy() {
            let (outbox, document_id) = (&mut self.outbox, self.document_id);
            let mut send = |command| send_edit(outbox, document_id, command);
            self.dirty |= self.state.replay(&mut send).is_yes();
            self.busy_pub
                .publish(BusyLevel::from_busy(self.outbox.is_busy()));
        }
        // The page the reader is on is the page in view, the one the label
        // at the foot of the canvas names (`PROSE-FEAT-339`, `PROSE-UI-427`).
        let page = self
            .state
            .page_in_view()
            .unwrap_or(ambre_core::index::Pos::new(0));
        let now = (self.state.word_count, page);
        if self.shown != Some(now) {
            self.shown = Some(now);
            self.figures
                .set(Some(status_figures(&self.state.word_count, page)));
        }
    }

    /// Apply the page breaks the status bar toggle asked for: view state
    /// alone, nothing is sent (`PROSE-UI-297`).
    fn sync_page_breaks(&mut self) {
        let asked = self.annotations.page_breaks.get_untracked();
        if self.state.set_page_breaks(asked) == ambre_prose::ui::zoom::ZoomChange::Moved {
            self.dirty = true;
        }
    }

    /// Outline the margins of each sheet while the ruler shows: view state
    /// alone, nothing is sent (`PROSE-UI-288`).
    fn sync_ruler_shown(&mut self) {
        let shown = self.annotations.ruler_shown.get_untracked();
        if self.state.ruler_shown != shown {
            self.state.ruler_shown = shown;
            self.dirty = true;
        }
    }

    /// Draw the formatting marks while the status bar toggle shows them:
    /// view state alone, nothing is sent (`PROSE-UI-442`).
    fn sync_formatting_marks(&mut self) {
        let shown = self.annotations.formatting_marks.get_untracked();
        if self.state.formatting_marks != shown {
            self.state.formatting_marks = shown;
            self.dirty = true;
        }
    }

    /// Apply the factor the zoom chip asked for, then show the chip the
    /// factor the page is drawn at. A zoom key moves the page alone, so the
    /// chip learns of it here too.
    fn sync_zoom(&mut self) {
        let asked = self.zoom.get_untracked();
        if asked != self.zoom_shown
            && self.state.zoom_to(asked) == ambre_prose::ui::zoom::ZoomChange::Moved
        {
            self.dirty = true;
        }
        let shown = self.state.viewport.zoom;
        if shown != asked {
            self.zoom.set(shown);
        }
        self.zoom_shown = shown;
    }

    /// Act on what the panel or the popover asked for. An intent that waits
    /// behind a busy outbox stays in its signal for a later frame.
    fn take_intent(&mut self) {
        if self.fatal || self.outbox.is_busy() {
            return;
        }
        let Some(intent) = self.annotations.intent.get_untracked() else {
            return;
        };
        self.annotations.intent.set(None);
        let now = Instant::<Authored>::new(js_sys::Date::now() as u64);
        if let Some(command) = self.state.take_intent(intent, now) {
            send_edit(&mut self.outbox, self.document_id, command);
            self.busy_pub
                .publish(BusyLevel::from_busy(self.outbox.is_busy()));
        }
        self.publish_hover();
        self.dirty = true;
    }

    /// Drop each reply draft whose thread a peer took out of the panel, and
    /// tell the user of each that held text (`PROSE-UI-232`).
    fn drop_lost_drafts(&self) {
        for lost in self.annotations.drop_lost_drafts(&self.state) {
            self.notices.publish(lost.notice());
        }
    }

    /// Act on the formatting id a control or a chord invoked. One that waits
    /// behind a busy outbox stays in its signal for a later frame.
    fn take_format(&mut self) {
        if self.fatal || self.outbox.is_busy() {
            return;
        }
        let Some(id) = self.annotations.format.get_untracked() else {
            return;
        };
        self.annotations.format.set(None);
        // A pick of cells: view state alone, no command (`PROSE-FEAT-394`).
        if self.state.pick_command(id).is_some() {
            self.dirty = true;
            return;
        }
        // The palette's table entry opens the size picker under the caret
        // (`PROSE-UI-486`).
        if self.state.picker_command(id).is_some() {
            self.dirty = true;
            return;
        }
        // A row of the zoom menu: view state alone, no command
        // (`PROSE-UI-298`).
        if let Some(change) = self.state.view_command(id) {
            if change == ambre_prose::ui::zoom::ZoomChange::Moved {
                self.dirty = true;
            }
            // The palette and the chord flip the marks in the view; the
            // toggle of the band and the account follow it (`PROSE-UI-442`).
            let marks = self.state.formatting_marks;
            if self.annotations.formatting_marks.get_untracked() != marks {
                self.annotations.formatting_marks.set(marks);
            }
            return;
        }

        // The link and the comment open a field of the bar, which writes
        // once the user confirms it. With no text selected, no bar shows
        // and the press opens nothing (`PROSE-UI-282`).
        if ambre_prose::ui::toolbar::BarPrompt::of(id).is_some() {
            self.annotations.prompt.set(self.state.prompt(id));
            return;
        }
        if let Some(command) = self.state.format(id) {
            send_edit(&mut self.outbox, self.document_id, command);
        }
        self.busy_pub
            .publish(BusyLevel::from_busy(self.outbox.is_busy()));
    }

    /// Act on the page format a control of the context panel asked for: one
    /// command for the whole format, one undo item (`PROSE-UI-252`). One that
    /// waits behind a busy outbox stays in its signal for a later frame.
    fn take_page(&mut self) {
        if self.fatal || self.outbox.is_busy() {
            return;
        }
        let Some(command) = self.annotations.take_page_write() else {
            return;
        };
        send_edit(&mut self.outbox, self.document_id, command);
        self.busy_pub
            .publish(BusyLevel::from_busy(self.outbox.is_busy()));
    }

    /// Act on the write a control of the text, paragraph or default styles
    /// section asked for. One command covers the whole selection, so one
    /// undo takes it back (`CHROME-173`). One that waits behind a busy
    /// outbox stays in its signal for a later frame.
    fn take_text_write(&mut self) {
        if self.fatal || self.outbox.is_busy() {
            return;
        }
        let Some(command) = self.annotations.take_text_write(&self.state) else {
            return;
        };
        send_edit(&mut self.outbox, self.document_id, command);
        self.busy_pub
            .publish(BusyLevel::from_busy(self.outbox.is_busy()));
    }

    /// Act on a released ruler handle: one command for the whole drag
    /// (`PROSE-UI-063`). One that waits behind a busy outbox stays in its
    /// signal for a later frame.
    fn take_ruler(&mut self) {
        if self.fatal || self.outbox.is_busy() {
            return;
        }
        let Some(release) = self.annotations.ruler_release.get_untracked() else {
            return;
        };
        self.annotations.ruler_release.set(None);
        if let Some(command) = self.state.ruler_release(release) {
            send_edit(&mut self.outbox, self.document_id, command);
        }
        self.busy_pub
            .publish(BusyLevel::from_busy(self.outbox.is_busy()));
    }

    /// Move the column where the scroll bar asked: view state alone,
    /// nothing is sent (`PROSE-UI-401`, `PROSE-UI-402`, `PROSE-UI-404`).
    fn take_bar_jump(&mut self) {
        let Some(jump) = self.annotations.bar_jump.get_untracked() else {
            return;
        };
        self.annotations.bar_jump.set(None);
        self.state.scroll_bar_jump(jump);
        self.dirty = true;
    }

    /// Publish the scroll bar in pixels of the view (`PROSE-UI-399`).
    fn publish_scroll_bar(&self) {
        let bar = self.state.scroll_bar();
        if self
            .annotations
            .scroll_bar
            .with_untracked(|shown| *shown != bar)
        {
            self.annotations.scroll_bar.set(bar);
        }
    }

    /// Publish the label that names the page in view (`PROSE-UI-428`). It
    /// changes on a page turn alone, so a screen reader hears each page
    /// once (`PROSE-UI-429`).
    fn publish_page_label(&self) {
        let label = self.state.page_label();
        if self
            .annotations
            .page_label
            .with_untracked(|shown| *shown != label)
        {
            self.annotations.page_label.set(label);
        }
    }

    /// Publish the ruler in pixels of the view. The release comes back in
    /// points, so the pixels it was measured in never reach the view.
    fn publish_ruler(&self) {
        let ruler = self.state.ruler();
        if self
            .annotations
            .ruler
            .with_untracked(|shown| *shown != ruler)
        {
            self.annotations.ruler.set(ruler);
        }
    }

    /// Publish where the canvas sits on the page, before any position the
    /// chrome moves onto the page by it.
    fn publish_origin(&self) {
        let origin = canvas_origin();
        if self
            .annotations
            .canvas_origin
            .with_untracked(|shown| *shown != origin)
        {
            self.annotations.canvas_origin.set(origin);
        }
    }

    /// Act on the slash menu item picked with the pointer. It goes down the
    /// input path, as Enter on the item would.
    fn take_slash_pick(&mut self) {
        if self.fatal || self.outbox.is_busy() {
            return;
        }
        let Some(index) = self.annotations.slash_pick.get_untracked() else {
            return;
        };
        self.annotations.slash_pick.set(None);
        let (outbox, document_id) = (&mut self.outbox, self.document_id);
        let mut send = |command| send_edit(outbox, document_id, command);
        self.dirty |= self
            .state
            .handle_input(&ProseInput::SlashPick(index), &mut send)
            .is_yes();
        self.busy_pub
            .publish(BusyLevel::from_busy(self.outbox.is_busy()));
    }

    /// Publish the slash menu where the view placed it.
    fn publish_slash(&self) {
        let menu = self.state.slash_menu();
        if self
            .annotations
            .slash
            .with_untracked(|shown| *shown != menu)
        {
            self.annotations.slash.set(menu);
        }
    }

    /// Publish the format bar, and ask for the marks it still lacks
    /// (`PROSE-UI-057`). A read the channel drops is asked again next frame.
    pub(super) fn publish_toolbar(&mut self) {
        self.publish_origin();
        if !self.fatal
            && let Some(query) = self.state.marks_query()
            && send_request(&self.outbox, self.document_id, query).accepted()
        {
            self.state.marks_sent();
        }
        let bar = self.state.toolbar();
        if self
            .annotations
            .toolbar
            .with_untracked(|shown| *shown != bar)
        {
            self.annotations.toolbar.set(bar);
            // The words the subtitle of the panel counts move with the
            // selection, which moves the bar (`CHROME-241`).
            let words = self.state.selected_words();
            if self
                .annotations
                .selection_words
                .with_untracked(|shown| *shown != words)
            {
                self.annotations.selection_words.set(words);
            }
        }
        // The selection a pick of the panel copies into its write, so a
        // later caret move leaves the write where it was picked
        // (`PROSE-UI-281`).
        let selection = self.state.picked_selection();
        if self.annotations.selection.get_untracked() != selection {
            self.annotations.selection.set(selection);
        }
        // The block of a caret with no selection, which the head of the
        // panel names; none with nothing in focus (`PROSE-UI-319`,
        // `PROSE-UI-327`).
        let caret = self.state.caret_paragraph();
        if self.annotations.caret.get_untracked() != caret {
            self.annotations.caret.set(caret);
        }
        self.publish_table();
        // The page the layout was measured on, for the context panel
        // (`PROSE-UI-253`).
        let page = Some(self.state.shaped.layout.format);
        if self.annotations.page.with_untracked(|shown| *shown != page) {
            self.annotations.page.set(page);
        }
        // The mode the Logic thread last reported, for the control of the
        // panel and the status chip (`PROSE-UI-275`).
        let mode = self.state.edit_mode;
        if self.annotations.mode.get_untracked() != mode {
            self.annotations.mode.set(mode);
        }
        // The default fonts, for the default styles section (`PROSE-UI-261`).
        let fonts = Some(self.state.shaped.layout.fonts.clone());
        if self
            .annotations
            .fonts
            .with_untracked(|shown| *shown != fonts)
        {
            self.annotations.fonts.set(fonts);
        }
        // The slash menu sits at the caret, and moves when the bar does.
        self.publish_slash();
        self.publish_ruler();
        self.publish_scroll_bar();
        self.publish_page_label();
    }

    /// Publish where the popover goes: the hovered suggestion, else the one
    /// at the caret, which the context panel also reaches (`PROSE-UI-272`,
    /// `PROSE-UI-273`).
    pub(super) fn publish_hover(&self) {
        let at_caret = self.state.suggestion_at_caret();
        if self.annotations.at_caret.get_untracked() != at_caret {
            self.annotations.at_caret.set(at_caret);
        }
        let hovered = self.state.popover_suggestion();
        if self.annotations.hovered.get_untracked() != hovered {
            self.annotations.hovered.set(hovered);
        }
        // The word the page menu names follows the view the same way. A
        // pick, a press elsewhere or a check that clears the word ends it.
        if self.annotations.spelling.get_untracked() != self.state.spelling {
            self.annotations.spelling.set(self.state.spelling.clone());
        }
        // So does the Go chip a tap showed (`PROSE-UI-364`, `PROSE-UI-365`).
        let go_chip = self.state.go_chip();
        if self.annotations.go_chip.get_untracked() != go_chip {
            self.annotations.go_chip.set(go_chip);
        }
    }

    /// Publish the threads the panel lists, lined up with their anchors.
    fn publish_threads(&self) {
        let threads = self.state.panel_threads();
        if self
            .annotations
            .threads
            .with_untracked(|shown| *shown != threads)
        {
            self.annotations.threads.set(threads);
        }
    }

    /// Offer the held edits to the channel, then publish the busy level the
    /// chrome shows and the input gate reads (`BUS-016`).
    fn flush_outbox(&mut self) {
        if self.fatal {
            return;
        }
        if self.outbox.flush() == SendOutcome::Disconnected {
            self.signal_fatal(ambre_chrome::commands::tr!("Logic thread disconnected"));
            return;
        }
        self.busy_pub
            .publish(BusyLevel::from_busy(self.outbox.is_busy()));
    }

    /// Announce the block the caret entered (`CHROME-023`). A move inside the
    /// block says nothing. A block no layout carries yet is announced once one
    /// does, on a later frame.
    fn announce_caret_block(&mut self) {
        // One live region takes one text, so a caret that enters a new block
        // on a misspelled word hears both in one announcement.
        let mut said: Vec<String> = Vec::new();
        let at = self.state.cursor.map(|c| c.block_id);
        if at != self.announced {
            match self.state.caret_announcement() {
                Some((block, text)) => {
                    said.push(text);
                    self.announced = Some(block);
                }
                None if at.is_none() => self.announced = None,
                None => {}
            }
        }
        // A caret that enters a misspelled word hears it as such, after its
        // block (`PROSE-UI-469`).
        let misspelled = self.state.misspelling_announcement();
        let word = misspelled.as_ref().map(|(word, _)| *word);
        if word != self.announced_misspelling {
            self.announced_misspelling = word;
            if let Some((_, text)) = misspelled {
                said.push(text);
            }
        }
        if !said.is_empty() {
            self.text_input.announce(&said.join(". "));
        }
    }

    pub fn plan_repaint(
        &mut self,
        now: Instant<PageLoad>,
        _hud_tick: ambre_canvas::HudTick,
    ) -> RepaintPlan {
        self.now = now;
        self.timeline.summarize(now);
        self.flush_outbox();
        // A recount is owed half a second after the text last changed
        // (`PROSE-FEAT-124`). A full channel drops it, and the next change
        // asks again.
        if let Some(command) = self.state.tick(now) {
            send_request(&self.outbox, self.document_id, command);
        }
        // The pages the canvas is about to show, asked for before a frame
        // needs them (`PROSE-UI-211`). The view records the request as asked
        // before it leaves, so a full channel holds it rather than drop it.
        if let Some(command) = self.state.window_request() {
            send_edit(&mut self.outbox, self.document_id, command);
        }
        // A drag held near an edge scrolls the page (`PROSE-UI-038`), and a
        // flick keeps it moving (`PROSE-UI-217`).
        if self.state.tick_autoscroll(now) | self.state.tick_fling(now) {
            self.state.hovered = None;
            self.publish_hover();
            self.publish_toolbar();
            self.dirty = true;
        }
        let theme = self.theme_ctl.get();
        if theme != self.theme {
            self.theme = theme;
            self.dirty = true;
        }
        self.announce_caret_block();
        let dirty = std::mem::take(&mut self.dirty);
        if dirty {
            self.publish_threads();
        }
        RepaintPlan {
            content: if dirty {
                ContentRepaint::Full
            } else {
                ContentRepaint::Reuse
            },
            content_strip: None,
            overlay: if dirty {
                LayerRepaint::Redraw
            } else {
                LayerRepaint::Reuse
            },
            backdrop: self.theme.palette().ground,
        }
    }

    pub fn paint_content(
        &mut self,
        surface: &mut WgpuSurface<'_>,
        font_cx: &mut FontContext,
        _text_cache: &mut TextCache,
        _strip: Option<Rect>,
    ) {
        let start = super::super::probe::now();
        self.state.shape_draft(font_cx, &mut self.layout_cx);
        if !self.state.draft.is_empty() {
            self.timeline.record(vec![Measure {
                name: ProbeName::Shape,
                start,
                end: super::super::probe::now(),
            }]);
        }
        let backdrop = Rect::new(
            0.0,
            0.0,
            f64::from(self.size.0.get()),
            f64::from(self.size.1.get()),
        );
        // The workspace is chrome: the pages lie on the ground of the theme.
        surface.fill_rect(backdrop, self.theme.palette().ground);
        self.state.paint(surface, &page_palette(self.theme));
        // The input pipe follows the caret the paint just drew, so the IME
        // popup opens beside it (`CHROME-007`).
        if let Some(bar) = self.state.caret_drawn {
            let at = Point::new(
                Px::<View>::new(bar.x0 as f32),
                Px::<View>::new(bar.y0 as f32),
            );
            let height = Px::<View>::new(bar.height().max(1.0) as f32);
            self.text_input.set_caret(at, height);
        }
        let painted = self.probe.painted(super::super::probe::now());
        self.timeline.record(painted);
    }

    pub fn paint_overlay(
        &mut self,
        _surface: &mut WgpuSurface<'_>,
        _font_cx: &mut FontContext,
        _text_cache: &mut TextCache,
        _stats: &FrameStats,
    ) {
    }

    /// The lazy faces the layout in force measured without (`PROSE-110`,
    /// `CANVAS-102`). Each is a family in a style, or a script, that the
    /// document names and no face of the Logic thread covered.
    pub fn missing_faces(&self) -> ambre_core::Flags<ambre_draw::LazyScripts> {
        self.state.shaped.layout.missing_scripts
    }

    /// The canvas now lays out at `size` logical pixels (`CANVAS-044`).
    pub fn resize(&mut self, size: Size<Px<CanvasCss>>) {
        self.size = view_size(size);
        self.state.resize(self.size.0, self.size.1);
        self.dirty = true;
    }

    /// Another document of the same type: the state starts over, and the
    /// first layout of the new one arrives from the Logic thread.
    pub fn set_document(&mut self, document_id: Id<Document>) {
        self.document_id = document_id;
        self.state = ProseUiState::default();
        self.state.resize(self.size.0, self.size.1);
        self.announced = None;
        self.shown = None;
        self.publish_hover();
        self.publish_toolbar();
        self.dirty = true;
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;
