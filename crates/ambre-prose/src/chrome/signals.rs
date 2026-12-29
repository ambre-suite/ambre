//! The signals the view publishes and the chrome reads, the link hover
//! flag, and the history the undo and redo controls show.

use crate::ui::annotate::PageCursor;
use crate::ui::annotate::{AnnotationIntent, GoChip, HoveredSuggestion, LostReply, SpellingMenu};
use crate::ui::page_label::PageLabel;
use crate::ui::review::{ReviewAsk, ReviewMsg, ReviewState};
use crate::ui::ruler::{RulerRelease, RulerShown, RulerState};
use crate::ui::scroll_bar::{BarJump, ScrollBar};
use crate::ui::slash::SlashMenuState;
use crate::ui::state::ProseUiState;
use crate::ui::style_list::StylePanel;
use crate::ui::toolbar::ToolbarState;
use ambre_core::index::Pos;
use ambre_core::{Commands, StaticKey};
use ambre_core::{Css, Point, Px, View};
use leptos::prelude::*;

/// The signals the chrome and the shell share with the view.
///
/// The view publishes its positions in pixels of the view, from the canvas's
/// corner. The host publishes where that corner sits on the page, and the
/// chrome moves each position onto the page by it.
#[derive(Clone, Copy)]
pub struct ProseSignals {
    /// The canvas's top-left corner on the page.
    pub canvas_origin: RwSignal<Point<Px<Css>>>,
    /// What the Review view of the context panel holds (`ui::review`).
    pub review: RwSignal<ReviewState>,
    /// The suggestion the popover sits on: the one under the pointer, else
    /// the one at the caret (`PROSE-UI-148`, `PROSE-UI-272`).
    pub hovered: RwSignal<Option<HoveredSuggestion>>,
    /// The suggestion at the caret, which the context panel and the palette
    /// accept or reject (`PROSE-UI-273`).
    pub at_caret: RwSignal<Option<HoveredSuggestion>>,
    /// The misspelled word the page menu acts on, its suggestions and its
    /// wait (`PROSE-UI-464`).
    pub spelling: RwSignal<Option<SpellingMenu>>,
    /// The Go chip a tap on a cross reference or a contents entry showed
    /// (`PROSE-UI-364`, `PROSE-UI-365`).
    pub go_chip: RwSignal<Option<GoChip>>,
    /// What the chrome asked for, until the view drains it.
    pub intent: RwSignal<Option<AnnotationIntent>>,
    /// What the pointer shows over the page: the link cursor over a link
    /// (`PROSE-UI-153`), the copy cursor while a format is copied
    /// (`PROSE-UI-535`).
    pub cursor: RwSignal<PageCursor>,
    /// A link target to open, until the shell takes it (`PROSE-UI-071`).
    pub followed: RwSignal<Option<ambre_core::LinkUrl>>,
    /// Where a menu key opens the page menu, on the canvas, until the menu
    /// closes (`PROSE-UI-237`). `None` for a right-click, whose own event
    /// names its point.
    pub menu: RwSignal<Option<Point<Px<View>>>>,
    /// The format bar, its anchor in CSS pixels (`PROSE-UI-053`).
    pub toolbar: RwSignal<ToolbarState>,
    /// A formatting command a control or a chord invoked, until the view
    /// drains it. Both write the same id here (`PROSE-UI-056`).
    pub format: RwSignal<Option<StaticKey<Commands>>>,
    /// The slash menu, its anchor in CSS pixels (`PROSE-UI-090`).
    pub slash: RwSignal<SlashMenuState>,
    /// The menu item picked with the pointer, until the view drains it.
    pub slash_pick: RwSignal<Option<Pos<crate::ui::slash::SlashChoice>>>,
    /// The ruler (`PROSE-UI-064`).
    pub ruler: RwSignal<RulerState>,
    /// Whether this user shows the ruler, which the status bar toggles and
    /// the account keeps (`PROSE-UI-284`, `PROSE-UI-307`). Hidden until the
    /// host reads the choice.
    pub ruler_shown: RwSignal<RulerShown>,
    /// Whether this user shows the formatting marks: view state the status
    /// bar toggles and the account keeps (`PROSE-UI-442`, `PROSE-UI-443`).
    /// Hidden until the account answers.
    pub formatting_marks: RwSignal<ambre_client_core::FormattingMarks>,
    /// Whether this user sees the gap between two sheets, which the status
    /// bar toggles; view state alone (`PROSE-UI-297`).
    pub page_breaks: RwSignal<crate::ui::column::PageBreaks>,
    /// A released ruler handle, until the view drains it (`PROSE-UI-063`).
    pub ruler_release: RwSignal<Option<RulerRelease>>,
    /// The scroll bar of the canvas, `None` while the column fits it
    /// (`PROSE-UI-399`).
    pub scroll_bar: RwSignal<Option<ScrollBar>>,
    /// The label that names the page in view, `None` while the sheets
    /// touch (`PROSE-UI-428`).
    pub page_label: RwSignal<Option<PageLabel>>,
    /// A move of the column the scroll bar asked for, until the view drains
    /// it (`PROSE-UI-401`, `PROSE-UI-402`).
    pub bar_jump: RwSignal<Option<BarJump>>,
    /// Whether the headings list shows, view state alone.
    pub headings_list: RwSignal<crate::ui::headings::HeadingsList>,
    /// Whether the local history holds a step to undo, and one to redo, as
    /// the Logic thread last reported it. The chrome counts nothing
    /// (`UNDO-006`).
    pub history: RwSignal<History>,
    /// The page format the layout was measured on, which the context panel
    /// shows (`PROSE-UI-253`). `None` before the first layout.
    pub page: RwSignal<Option<crate::logic::document::PageFormat>>,
    /// A page format a control of the context panel asked for, until the
    /// view drains it into one command (`PROSE-UI-252`).
    pub page_write: RwSignal<Option<crate::logic::document::PageFormat>>,
    /// Whether this session suggests, as the Logic thread last reported it.
    /// The control of the panel and the status chip read it
    /// (`PROSE-UI-275`).
    pub mode: RwSignal<crate::message::EditMode>,
    /// A text, paragraph or default font write a control of the context
    /// panel asked for, until the view drains it into one command
    /// (`PROSE-UI-098`).
    pub text_write: RwSignal<Option<crate::ui::panel::TextWrite>>,
    /// The find panel of the page.
    pub find: ambre_chrome::FindPort,
    /// The selected text of one paragraph, which the find panel opens on.
    /// `None` with nothing selected, or a selection across paragraphs
    /// (`PROSE-UI-594`).
    pub selected_text: RwSignal<Option<String>>,
    /// The selection the view holds, which a pick copies into its write
    /// (`PROSE-UI-281`). `None` with no text selected.
    pub selection: RwSignal<Option<crate::ui::panel::PickedSelection>>,
    /// The two default fonts the layout was measured with, which the
    /// default styles section shows (`PROSE-UI-261`).
    pub fonts: RwSignal<Option<crate::logic::document::DocFonts>>,
    /// The field of the format bar a link or a comment press opened.
    pub prompt: RwSignal<Option<crate::ui::toolbar::BarPrompt>>,
    /// The count of the selection, which the head of the context panel and
    /// the menu of a phone show (`CHROME-241`, `PROSE-FEAT-519`). `None` with
    /// no selection.
    pub selection_count: RwSignal<Option<crate::message::SelectionCount>>,
    /// The block of a caret with no selection, in the flow, which the head of
    /// the panel names (`PROSE-UI-319`). `None` with a selection, or with
    /// nothing in focus (`PROSE-UI-327`).
    pub caret: RwSignal<Option<ambre_core::index::Pos<crate::logic::layout::run::Flow>>>,
    /// Whether Page setup... shows the page in the panel. A typed character
    /// or Escape closes it (`PROSE-UI-323`, `PROSE-UI-325`).
    pub page_setup: RwSignal<crate::ui::panel::PageSetup>,
    /// What of a table holds the focus (`PROSE-UI-472` to `PROSE-UI-474`).
    pub table_focus: RwSignal<crate::ui::panel::TableFocus>,
    /// The cells a table control writes over, which a pick copies into its
    /// write. `None` outside a table.
    pub cell_scope: RwSignal<Option<crate::ui::table_write::CellScope>>,
    /// Where the size picker hangs under the caret. `None` closes it
    /// (`PROSE-UI-486`).
    pub table_picker: RwSignal<Option<ambre_core::Point<ambre_core::Px<ambre_core::View>>>>,
    /// A press of the size picker, until the view drains it.
    pub table_pick: RwSignal<Option<crate::ui::table_picker::TablePick>>,
    /// Where the picker of a cross reference hangs, under the caret. `None`
    /// closes it (`PROSE-UI-583`).
    pub ref_picker: RwSignal<Option<ambre_core::Point<ambre_core::Px<ambre_core::View>>>>,
    /// What that picker lists, `None` until the document answers.
    pub ref_targets: RwSignal<Option<Vec<crate::message::RefTarget>>>,
    /// A press of that picker, until the view drains it.
    pub ref_pick: RwSignal<Option<crate::ui::references::RefPick>>,
    /// Where the picker of a special character hangs, under the caret. `None`
    /// closes it (`PROSE-UI-708`).
    pub sign_picker: RwSignal<Option<ambre_core::Point<ambre_core::Px<ambre_core::View>>>>,
    /// The presses of that picker, in order, until the view drains them.
    pub sign_picks: RwSignal<Vec<crate::ui::sign_picker::SignPick>>,
    /// The last signs this user inserted, on every device (`SETTINGS-085`).
    pub last_signs: RwSignal<ambre_client_core::LastSigns>,
    /// The steps of a drag of files over the page, in order, until the view
    /// drains them (`PROSE-UI-599`).
    pub file_drag: RwSignal<Vec<crate::ui::file_drag::FileDrag>>,
    /// The handle beside the block under the pointer (`PROSE-UI-724`).
    pub handle: RwSignal<Option<crate::ui::block_handle::ShownHandle>>,
    /// The picture of the dragged block, beside the pointer (`PROSE-UI-726`).
    pub ghost: RwSignal<Option<crate::ui::block_handle::BlockGhost>>,
    /// The steps of the pointer on that handle, until the view drains them.
    pub handle_steps: RwSignal<Vec<crate::ui::block_handle::HandleStep>>,
    /// Whether the menu that opens is the one of a block (`PROSE-UI-714`).
    pub menu_kind: RwSignal<super::MenuKind>,
    /// The size the open picker shows, which Enter takes. `None` while no
    /// picker is drawn (`PROSE-UI-501`).
    pub picker_size: RwSignal<
        Option<(
            ambre_core::index::Len<ambre_bus::app::grid::Row>,
            ambre_core::index::Len<ambre_bus::app::grid::Col>,
        )>,
    >,
    /// Where the caret and the selection are, which says why a command is
    /// off (`CHROME-727`).
    pub place: RwSignal<crate::ui::why_off::Place>,
    /// Whether a table may land at the caret (`PROSE-UI-489`).
    pub table_room: RwSignal<crate::ui::table_picker::TableRoom>,
    /// The band that holds the caret of a user who writes, `None` in the
    /// body (`PROSE-UI-608`).
    pub band: RwSignal<Option<crate::ui::band::BandFocus>>,
    /// The frame around that band on the canvas (`PROSE-UI-605`).
    pub band_frame: RwSignal<Option<crate::ui::band::BandFrame>>,
    /// The names of the code blocks in view (`PROSE-UI-678`).
    pub code_names: RwSignal<crate::ui::panel::CodeNames>,
    /// The list of languages, while it is open.
    pub code_list: RwSignal<Option<super::code_names::CodeList>>,
    /// What that list asked of the page.
    pub code_ask: RwSignal<Option<crate::ui::panel::CodeAsk>>,
    /// The texts of the selected picture (`PROSE-UI-644`).
    pub picture_words: RwSignal<Option<crate::ui::panel::PictureWords>>,
    /// The tables of contents in view that list nothing (`PROSE-UI-641`).
    pub empty_contents: RwSignal<crate::ui::panel::EmptyContents>,
    /// The bands of the document, whose settings the Page section shows
    /// (`PROSE-UI-616`).
    pub bands: RwSignal<crate::logic::document::Bands>,
    /// The section the user works in, in a document of several
    /// (`PROSE-UI-763`).
    pub section: RwSignal<Option<crate::ui::section::SectionShown>>,
    /// A press of a control of the section, until the view drains it.
    pub section_pick: RwSignal<Option<crate::ui::section::SectionPick>>,
    /// The names of the sections in view (`PROSE-UI-768`).
    pub section_names: RwSignal<crate::ui::section::SectionNames>,
    /// What the chrome shows of the footnotes.
    pub notes: RwSignal<crate::ui::note::NotesShown>,
    /// A press of a control of the bands, until the view drains it.
    pub band_pick: RwSignal<Option<crate::ui::band::BandPick>>,
    /// The name the user gave the document, which the shell tells the view
    /// (`PROSE-FEAT-487`).
    pub name: RwSignal<Option<ambre_core::Validated<ambre_core::Name>>>,
    /// The title of the file that became a document with no name, until the
    /// shell gives it as the name (`PROSE-IO-191`).
    pub file_title: RwSignal<Option<ambre_core::Validated<ambre_core::Name>>>,
    /// Whether the user can write the document, which the shell tells the
    /// view.
    pub writing: RwSignal<ambre_chrome::Writing>,
    /// Where the bar over a selection of cells sits on the canvas. `None`
    /// hides it (`PROSE-UI-478`).
    pub cell_bar: RwSignal<Option<ambre_core::Point<ambre_core::Px<ambre_core::View>>>>,
    /// What the table sections show of that scope.
    pub cell_reading: RwSignal<Option<crate::ui::table_write::CellReading>>,
    /// A write a table control asked for, until the view drains it into one
    /// command (`PROSE-FEAT-397`).
    pub table_write: RwSignal<Option<crate::ui::table_write::TableWrite>>,
    /// The line of the pen the borders row draws with (`CHROME-646`).
    pub pen_line: RwSignal<ambre_core::BorderLine>,
    /// The colour of that pen, `None` for the grid line colour.
    pub pen_colour: RwSignal<Option<ambre_core::Rgb>>,
    /// Whether the phone sheet of the context panel shows. A selection or a
    /// caret leaves it closed; `Aa`, the properties of the document and
    /// Page setup... open it (`PROSE-UI-333`, `CHROME-459`).
    pub sheet: RwSignal<ambre_chrome::PhoneSheet>,
    /// What the style controls of the panel show beside their list.
    pub style_panel: RwSignal<crate::ui::style_list::StylePanel>,
    /// A style command the palette invoked, until the panel resolves it
    /// against its state (`PROSE-STYLE-023`).
    pub style_ask: RwSignal<Option<StaticKey<Commands>>>,
    /// The values of the style the edit view shows, as the Logic thread
    /// last read them.
    pub style_values: RwSignal<Option<crate::message::StyleShown>>,
}

/// What the local history holds, as the Logic thread last reported it. A
/// fresh document holds neither step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct History {
    pub undo: ambre_core::Availability,
    pub redo: ambre_core::Availability,
}

impl Default for ProseSignals {
    fn default() -> Self {
        Self::new()
    }
}

impl ProseSignals {
    /// Show in the find panel where `event` left the search of `state`.
    pub fn show_find(self, state: &ProseUiState, event: &crate::message::ProseEvent) {
        use crate::message::ProseEvent;
        if matches!(
            event,
            ProseEvent::FindResults { .. } | ProseEvent::FindUpdated { .. }
        ) {
            let total = ambre_core::index::Len::of(state.find_matches.len());
            self.find.found(state.find_current, total);
        }
    }

    #[must_use]
    pub fn new() -> Self {
        Self {
            canvas_origin: RwSignal::new(Point::default()),
            find: super::find::find_port(),
            selected_text: RwSignal::new(None),
            review: RwSignal::new(ReviewState::default()),
            hovered: RwSignal::new(None),
            at_caret: RwSignal::new(None),
            spelling: RwSignal::new(None),
            go_chip: RwSignal::new(None),
            intent: RwSignal::new(None),
            cursor: RwSignal::new(PageCursor::Text),
            followed: RwSignal::new(None),
            menu: RwSignal::new(None),
            toolbar: RwSignal::new(ToolbarState::default()),
            format: RwSignal::new(None),
            slash: RwSignal::new(SlashMenuState::default()),
            slash_pick: RwSignal::new(None),
            ruler: RwSignal::new(RulerState::default()),
            ruler_shown: RwSignal::new(RulerShown::default()),
            formatting_marks: RwSignal::new(ambre_client_core::FormattingMarks::default()),
            page_breaks: RwSignal::new(crate::ui::column::PageBreaks::Shown),
            ruler_release: RwSignal::new(None),
            scroll_bar: RwSignal::new(None),
            page_label: RwSignal::new(None),
            bar_jump: RwSignal::new(None),
            headings_list: RwSignal::new(crate::ui::headings::HeadingsList::Closed),
            history: RwSignal::new(History::default()),
            page: RwSignal::new(None),
            page_write: RwSignal::new(None),
            mode: RwSignal::new(crate::message::EditMode::Editing),
            text_write: RwSignal::new(None),
            selection: RwSignal::new(None),
            fonts: RwSignal::new(None),
            prompt: RwSignal::new(None),
            selection_count: RwSignal::new(None),
            caret: RwSignal::new(None),
            page_setup: RwSignal::new(crate::ui::panel::PageSetup::Closed),
            table_focus: RwSignal::new(crate::ui::panel::TableFocus::Outside),
            cell_scope: RwSignal::new(None),
            cell_bar: RwSignal::new(None),
            table_picker: RwSignal::new(None),
            table_pick: RwSignal::new(None),
            ref_picker: RwSignal::new(None),
            ref_targets: RwSignal::new(None),
            ref_pick: RwSignal::new(None),
            sign_picker: RwSignal::new(None),
            sign_picks: RwSignal::new(Vec::new()),
            last_signs: RwSignal::new(ambre_client_core::LastSigns::default()),
            file_drag: RwSignal::new(Vec::new()),
            handle: RwSignal::new(None),
            ghost: RwSignal::new(None),
            handle_steps: RwSignal::new(Vec::new()),
            menu_kind: RwSignal::new(super::MenuKind::Page),
            picker_size: RwSignal::new(None),
            place: RwSignal::new(crate::ui::why_off::Place::default()),
            table_room: RwSignal::new(crate::ui::table_picker::TableRoom::Open),
            cell_reading: RwSignal::new(None),
            band: RwSignal::new(None),
            band_frame: RwSignal::new(None),
            code_names: RwSignal::new(crate::ui::panel::CodeNames::default()),
            code_list: RwSignal::new(None),
            code_ask: RwSignal::new(None),
            picture_words: RwSignal::new(None),
            empty_contents: RwSignal::new(crate::ui::panel::EmptyContents::default()),
            bands: RwSignal::new(crate::logic::document::Bands::default()),
            notes: RwSignal::new(crate::ui::note::NotesShown::default()),
            band_pick: RwSignal::new(None),
            section: RwSignal::new(None),
            section_pick: RwSignal::new(None),
            section_names: RwSignal::default(),
            name: RwSignal::new(None),
            file_title: RwSignal::new(None),
            writing: RwSignal::new(ambre_chrome::Writing::Allowed),
            table_write: RwSignal::new(None),
            pen_line: RwSignal::new(ambre_core::BorderLine::Solid),
            pen_colour: RwSignal::new(None),
            sheet: RwSignal::new(ambre_chrome::PhoneSheet::Closed),
            style_panel: RwSignal::new(crate::ui::style_list::StylePanel::Closed),
            style_ask: RwSignal::new(None),
            style_values: RwSignal::new(None),
        }
    }

    /// Hand the view a write of `value` over the selection shown now. The
    /// write keeps that selection while it waits for the outbox
    /// (`PROSE-UI-281`).
    pub fn pick_text_write(&self, value: crate::ui::panel::TextValue) {
        let selection = self.selection.get_untracked();
        self.text_write
            .set(Some(crate::ui::panel::TextWrite { value, selection }));
    }

    /// Hand the view a write of `edit` over the cells shown now. A pick
    /// outside a table writes nothing.
    pub fn pick_table_write(&self, edit: crate::ui::table_write::TableEdit) {
        if let Some(scope) = self.cell_scope.get_untracked() {
            self.table_write
                .set(Some(crate::ui::table_write::TableWrite { scope, edit }));
        }
    }

    /// The command of the table write a control asked for, taken out of its
    /// signal. `None` when no write waits, or for a split of no region.
    pub fn take_table_write(&self) -> Option<crate::message::ProseCommand> {
        let write = self.table_write.get_untracked()?;
        self.table_write.set(None);
        write.command()
    }

    /// The command of the text write the context panel asked for, taken
    /// out of its signal, over the selection captured at its pick. `None`
    /// when no write waits, or when the pick held no selection the write
    /// needs.
    pub fn take_text_write(&self, view: &ProseUiState) -> Option<crate::message::ProseCommand> {
        let write = self.text_write.get_untracked()?;
        self.text_write.set(None);
        view.text_write(write)
    }

    /// Open the field of the format bar a command id names: the link or
    /// the comment. Answers the field opened, or `None` for any other id,
    /// which the view formats.
    pub fn open_prompt(&self, id: StaticKey<Commands>) -> Option<crate::ui::toolbar::BarPrompt> {
        let prompt = crate::ui::toolbar::BarPrompt::of(id)?;
        self.prompt.set(Some(prompt));
        Some(prompt)
    }

    /// The entries of the page menu: those of a note while one holds the
    /// caret (`PROSE-UI-631`), those of a table in one, and the text's.
    #[must_use]
    pub fn menu_entries(&self, selection: super::MenuSelection) -> Vec<ambre_chrome::MenuEntry> {
        let in_note = self.notes.with(|notes| notes.focus.is_some());
        let focus = self.table_focus.get();
        self.spelling.with(|spelling| match focus {
            _ if in_note => super::note_entries(selection, spelling.as_ref(), self.mode.get()),
            crate::ui::panel::TableFocus::Outside => {
                super::context_entries(selection, spelling.as_ref())
            }
            _ => super::cell_entries(selection, focus, spelling.as_ref()),
        })
    }

    /// The page format the context panel asked for, taken out of its signal.
    /// `None` when no write waits.
    pub fn take_page_write(&self) -> Option<crate::logic::document::PageFormat> {
        let format = self.page_write.get_untracked()?;
        self.page_write.set(None);
        Some(format)
    }

    /// Take in the history's availability from a Prose
    /// [`UndoState`](crate::message::ProseEvent::UndoState), and the values of
    /// a style from [`StyleValues`](crate::message::ProseEvent::StyleValues).
    /// The edit view of a style the document lost closes (`PROSE-STYLE-083`).
    /// Every other event leaves them as they were (`UNDO-006`).
    pub fn mirror_event<
        S: ambre_bus::Embed<crate::message::ProseEvent>,
        P: ambre_bus::ChannelPlane,
    >(
        &self,
        ev: &ambre_bus::UiEvent<S, P>,
    ) {
        match ev.viewport_event() {
            Some(crate::message::ProseEvent::UndoState { undo, redo }) => {
                self.history.set(History {
                    undo: *undo,
                    redo: *redo,
                });
            }
            Some(crate::message::ProseEvent::StyleValues(shown)) => {
                self.style_values.set(Some(shown.as_ref().clone()));
            }
            Some(crate::message::ProseEvent::FileTitled { title }) => {
                self.file_title.set(Some(title.clone()));
            }
            Some(crate::message::ProseEvent::StyleLost(style)) => {
                let lost = StylePanel::Edit(style.clone());
                if self.style_panel.with_untracked(|open| *open == lost) {
                    self.style_panel.set(StylePanel::Closed);
                    self.style_values.set(None);
                }
            }
            _ => {}
        }
    }

    /// Hand the review an act of the user.
    pub fn review_act(self, msg: ReviewMsg) {
        let _ = self.review_told(msg);
    }

    /// Hand the review what `view` shows of the threads and the changes.
    /// Answers how each text that was not posted was lost, while the closed
    /// review shows none (`PROSE-UI-232`).
    pub fn publish_review(self, view: &ProseUiState) -> Vec<LostReply> {
        let changes: Vec<_> = view.suggestions.iter().map(|s| s.user_id).collect();
        let threads = view.review_threads();
        if self.review.with_untracked(|s| s.holds(&changes, &threads)) {
            return Vec::new();
        }
        let threads = threads.into_iter().cloned().collect();
        self.review_act(ReviewMsg::Changes(changes));
        self.review_told(ReviewMsg::Threads(threads))
    }

    fn review_told(self, msg: ReviewMsg) -> Vec<LostReply> {
        let asks = self.review.try_update(|state| state.update(msg));
        let mut lost = Vec::new();
        for ask in asks.unwrap_or_default() {
            match ask {
                ReviewAsk::Send(intent) => self.intent.set(Some(intent)),
                ReviewAsk::Tell(why) => lost.push(why),
            }
        }
        lost
    }
}
