//! The property of `PROSE-UI-490`: once the typing pauses after any write of
//! the document, the view shows what a page opened afresh shows.
//!
//! Two members share one document, each with a view wired to a real Logic
//! state. One runs a command, an undo and a redo. The other receives each
//! delta. After each step both views are compared with a page opened on the
//! same document, at the same place. A view that differs kept a value the
//! answers did not carry.
//!
//! **When.** A pause ends each step, since the recount it sends also reads
//! the lists again (`PROSE-FEAT-124`). A layout alone answers before it.
//!
//! **What is compared.** The paint operations, the text of each block, and
//! what the panels, the bars, the ruler and the search read.
//!
//! **What is left out, by name.**
//! * The band set and the footnote list: the view stores both, and no surface
//!   reads them. The layout draws the bands and the notes.
//! * The pictures: no byte arrives without the Sync worker, so each picture
//!   draws as waiting on both sides.
//! * The notices: a toast tells an event, so a refresh owes none.

use super::*;
use crate::logic::document::mark::{MarkRoot, validate_value};
use crate::logic::document::sheet::StyleKind;
use crate::logic::tables::tests::{cell_at, pos};
use crate::message::{
    Align, AspectLock, BandState, CellFormat, ColSize, CrossRefKind, DefaultFont, DisplaySize,
    DropCapEdit, DropCapPlace, EditMode, FindOptions, FirstPage, FormatStep, HeaderField,
    HeadingLevel, HfTarget, ImageAlign, ImportFormat, IndentStep, LineAxis, LineSide, ListMarker,
    ListStyle, MarkAction, MergeMode, OrderedStyle, ParagraphKind, ParagraphStyle, ProseImport,
    SourceProperty, StyleEdit, StyleId, StyleShown, TabAlignment, TabLeader, TabStop, TablePlace,
    TocNumbering, TodoMark,
};
use crate::message::{FindCommand, SuggestionVerdict};
use ambre_bus::app::find::{FindQuery, FindText};
use ambre_bus::app::grid::{Col, Row};
use ambre_bus::interop::InteropRequest;
use ambre_convert::Converter;
use ambre_core::id::{Comment, Footnote, Id, Reply, Suggestion, User};
use ambre_core::{Authored, DeltaBytes, Opaque, Payload, PeerId, PrintLength, Pt, Validated};
use ambre_draw::testing::RecordingSurface;
use loro::{ExportMode, VersionVector};

/// The PeerID and the user of each member, and of the page opened afresh.
const NEAR: (PeerId, [u8; 16]) = (PeerId::new(1), [1; 16]);
const FAR: (PeerId, [u8; 16]) = (PeerId::new(2), [2; 16]);
const AFRESH: PeerId = PeerId::new(9);

const NOW: Instant<Authored> = Instant::<Authored>::new(1);

/// A selection, or a caret when both ends meet.
type Held = ((BlockId, Pos<DocChar>), (BlockId, Pos<DocChar>));

/// What a surface shows, by the name a failure prints.
type Shown = Vec<(&'static str, String)>;

/// The spelling engine, loaded once: it reads two dictionaries.
type Speller = std::rc::Rc<Converter>;

/// The address that repeats the hex `digit` sixty-four times.
fn hash_of(digit: &str) -> Validated<ambre_core::ContentHash> {
    Validated::<ambre_core::ContentHash>::parse(digit.repeat(64)).expect("a hex digit")
}

/// Nine colours, all apart, so a swap shows in the operations.
pub(super) fn palette() -> crate::ui::paint::PagePalette {
    let shade = |n: u8| ambre_draw::Color::from_rgba8(n, n, n, 255);
    crate::ui::paint::PagePalette {
        sheet: shade(250),
        rule: shade(200),
        sheet_border: shade(190),
        text: shade(10),
        accent: shade(80),
        warning: shade(90),
        success: shade(100),
        error: shade(110),
        muted: shade(120),
    }
}

fn at(offset: usize) -> Pos<DocChar> {
    Pos::<DocChar>::from_usize(offset)
}

fn span(from: usize, to: usize) -> Span<DocChar> {
    Span::<DocChar>::from_usize_range(from..to)
}

fn points(length: f32) -> PrintLength<Pt> {
    PrintLength::<Pt>::new(length)
}

/// What the shell mirrors off the answers, as `chrome::signals` does.
#[derive(Default)]
struct Chrome {
    history: String,
    style: Option<StyleShown>,
}

/// One member: a view, its Logic state, and the chrome around the canvas.
struct Member {
    rig: Rig,
    user: [u8; 16],
    /// The style the edit view is open on, `None` while it is closed.
    style: Option<StyleId>,
    chrome: Chrome,
    speller: Speller,
    now: Instant<PageLoad>,
    /// An event arrived since the last paint, so the host owes one.
    dirty: bool,
    /// The operations of the last paint.
    page: String,
    /// The writes this member ran, as [`kind_of`] names them.
    ran: Vec<Case>,
}

/// The ids of the shared document a command names.
#[derive(Clone)]
struct Ids {
    toc: BlockId,
    title: BlockId,
    first: BlockId,
    second: BlockId,
    item: BlockId,
    next_item: BlockId,
    code: BlockId,
    picture: BlockId,
    table: BlockId,
    /// The rows of the table, first to last.
    rows: Vec<BlockId>,
    /// The cell in the middle of the table, and its paragraph.
    cell: BlockId,
    in_cell: BlockId,
    /// The last cell of the table.
    corner: BlockId,
    /// The first cell, which spans two columns.
    merged: BlockId,
    closing: BlockId,
    last: BlockId,
    footer: BlockId,
    thread: Id<Comment>,
    reply: Id<Reply>,
    note: Id<Footnote>,
    suggested: Id<Suggestion>,
    style: StyleId,
    /// The selection a write of the panel captures.
    held: Held,
}

/// What the member has in focus when the write lands.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Focus {
    /// A caret in the first paragraph.
    Caret,
    /// A selection over the first two paragraphs.
    Range,
    /// A caret in a cell of the table.
    Cell,
}

/// The document under test, with one of each thing a command can name.
fn document() -> (ProseState, Ids) {
    let mut st = state(NEAR.0, NEAR.1);
    let mut run = |command: ProseCommand| {
        let named = format!("{command:?}");
        let out = st.handle_command(command);
        assert!(out.update.is_some(), "{named} builds the document");
        out
    };
    run(ProseCommand::SetDocumentLocale {
        locale: ambre_client_core::DocumentLocale::parse("en-US").expect("a tag"),
    });
    let heading = |level| BlockInit::Heading { level };
    let item = |style| BlockInit::ListItem { style };
    let toc = {
        run(ProseCommand::InsertToc {
            parent_id: None,
            after_id: None,
            max_level: HeadingLevel::H3,
            numbered: TocNumbering::Numbered,
        });
        st.root_blocks()
            .into_iter()
            .find(|id| st.block_type_of(id) == Some(crate::message::BlockType::Toc))
            .expect("a table of contents")
    };
    let title = append(&mut st, heading(HeadingLevel::H1), "Opening word");
    let first = append(
        &mut st,
        BlockInit::Paragraph,
        "the word one teh word two\tend",
    );
    let second = append(&mut st, BlockInit::Paragraph, "second word here");
    let listed = append(&mut st, item(ListStyle::Bullet), "bullet word");
    let next_item = append(&mut st, item(ListStyle::Bullet), "next bullet");
    append(&mut st, item(ListStyle::Todo(TodoMark::Open)), "to do");
    let lang = Validated::<crate::message::CodeLang>::parse("rust").ok();
    let code = append(&mut st, BlockInit::CodeBlock { lang }, "let word = 1;");
    st.handle_command(ProseCommand::InsertImage {
        parent_id: None,
        after_id: Some(code),
        content_hash: hash_of("a"),
        alt: Validated::new("A lighthouse."),
        size: DisplaySize::new(Px::<Doc>::new(160.0), Px::<Doc>::new(120.0)),
    });
    let picture = *st.root_blocks().last().expect("the picture");
    st.handle_command(ProseCommand::InsertTable {
        parent_id: None,
        after_id: Some(picture),
        rows: Len::<Row>::new(3),
        cols: Len::<Col>::new(3),
    });
    let table = *st.root_blocks().last().expect("the table");
    let grid = crate::logic::outcome::tree_id(table);
    let cell_of =
        |st: &ProseState, row, col| crate::logic::outcome::block_id(cell_at(st, grid, row, col));
    let (merged, cell, corner) = (cell_of(&st, 0, 0), cell_of(&st, 1, 1), cell_of(&st, 2, 2));
    let in_cell = children(&st, cell)[0];
    let rows = children(&st, table);
    st.handle_command(ProseCommand::InsertText {
        block_id: in_cell,
        pos: at(0),
        text: "cell word".to_owned(),
    });
    st.handle_command(ProseCommand::MergeTableCells {
        table_id: table,
        start: pos((0, 0)),
        end: pos((0, 1)),
        mode: MergeMode::All,
    });
    append(&mut st, BlockInit::HRule, "");
    append(&mut st, BlockInit::PageBreak, "");
    let closing = append(&mut st, heading(HeadingLevel::H2), "Closing word");
    let last = append(&mut st, BlockInit::Paragraph, "last words stay");
    for command in [
        ProseCommand::SetFooterEnabled {
            shown: BandState::On,
        },
        ProseCommand::InsertFooterField {
            field: HeaderField::PageCount,
            target: HfTarget::Regular,
            pos: at(0),
        },
        ProseCommand::ApplyMark {
            block_id: first,
            range: span(22, 25),
            key: MarkRoot::Link.key(),
            value: validate_value(&MarkRoot::Link.key(), Some("https://example.org/")).ok(),
        },
        ProseCommand::AddComment {
            block_id: first,
            range: span(4, 8),
            text: "why".to_owned(),
            now: NOW,
        },
        ProseCommand::InsertFootnote {
            block_id: second,
            pos: at(11),
            note_text: "a note".to_owned(),
        },
        ProseCommand::InsertCrossRef {
            block_id: second,
            pos: at(0),
            target_block_id: closing,
            kind: CrossRefKind::PageNumber,
        },
        ProseCommand::EnableTrackChanges {
            mode: EditMode::Suggesting,
        },
        ProseCommand::InsertText {
            block_id: last,
            pos: at(4),
            text: " few".to_owned(),
        },
        ProseCommand::DeleteText {
            block_id: last,
            range: span(14, 19),
        },
        ProseCommand::EnableTrackChanges {
            mode: EditMode::Editing,
        },
        ProseCommand::Style(StyleCommand::CreateStyleFromSelection {
            anchor: (listed, at(0)),
            focus: (listed, at(6)),
            name: Opaque::new("Lead".to_owned()),
            kind: StyleKind::Paragraph,
        }),
    ] {
        let named = format!("{command:?}");
        let out = st.handle_command(command);
        let refused = out
            .display
            .iter()
            .find(|event| matches!(event, ProseEvent::Error(_)));
        assert!(refused.is_none(), "{named}: {refused:?}");
    }
    let style = made_style(&mut st);
    let look = StyleEdit::SetMark {
        key: MarkRoot::Bold.key(),
        value: None,
    };
    st.handle_command(ProseCommand::Style(StyleCommand::EditStyle {
        style: style.clone(),
        edit: look,
    }));
    let thread = st.comments().remove(0);
    let ids = Ids {
        toc,
        title,
        first,
        second,
        item: listed,
        next_item,
        code,
        picture,
        table,
        rows,
        cell,
        in_cell,
        corner,
        merged,
        closing,
        last,
        footer: st.bands().footer.expect("a footer"),
        reply: thread.replies[0].reply_id,
        thread: thread.comment_id,
        note: st.footnotes()[0].footnote_id,
        suggested: st.suggestions()[0].suggestion_id,
        style,
        held: ((first, at(0)), (first, at(8))),
    };
    (st, ids)
}

fn children(st: &ProseState, of: BlockId) -> Vec<BlockId> {
    let tree = crate::logic::document::blocks(st.crdt());
    crate::logic::document::children_of(&tree, Some(crate::logic::outcome::tree_id(of)))
        .into_iter()
        .map(crate::logic::outcome::block_id)
        .collect()
}

/// The style the document made for itself, as the style list names it.
fn made_style(st: &mut ProseState) -> StyleId {
    let root = st.root_blocks()[0];
    let out = st.handle_command(ProseCommand::ReadMarks {
        anchor: (root, at(0)),
        focus: (root, at(0)),
    });
    out.display
        .into_iter()
        .find_map(|event| match event {
            ProseEvent::SelectionMarks { marks, .. } => marks
                .values
                .styles
                .into_iter()
                .find(|choice| choice.name.as_str() == "Lead")
                .map(|choice| choice.id),
            _ => None,
        })
        .expect("the style is listed")
}

/// A Logic state on the shipped faces, which knows who signs each delta
/// (`AUTHOR-040`).
fn state(peer: PeerId, user: [u8; 16]) -> ProseState {
    let mut st = ProseState::with_peer(peer).expect("a document is built");
    st.load_faces(&faces());
    st.set_user_id(Id::<User>::from_bytes(user));
    for (signer, signed) in [NEAR, FAR] {
        st.admit_signer(
            signer,
            Some(Id::<User>::from_bytes(signed)),
            ambre_core::FixedBytes::<ambre_core::SessionNonce>::from_array([0; 16]),
        );
    }
    st
}

/// The shipped faces, read from the disk once.
fn faces() -> Vec<ambre_draw::FontFace> {
    thread_local! {
        static FACES: Vec<ambre_draw::FontFace> = crate::logic::layout::fonts::shipped_faces();
    }
    FACES.with(Clone::clone)
}

/// The document of `from`, as another page opens it.
fn opened(from: &ProseState, peer: PeerId, user: [u8; 16]) -> ProseState {
    let mut st = state(peer, user);
    st.import_snapshot(&from.export_snapshot())
        .expect("the document opens");
    st
}

fn query() -> Option<FindQuery<FindOptions>> {
    Some(FindQuery::new(
        FindText::new("word".to_owned()).expect("a query"),
        FindOptions::default(),
    ))
}

impl Member {
    /// A member with `cursor` in focus, a search open on "word" and the edit
    /// view open on the style of the document.
    fn opening(
        logic: ProseState,
        user: [u8; 16],
        cursor: Option<CursorPosition>,
        style: Option<&StyleId>,
        speller: &Speller,
    ) -> Self {
        let mut ui = ProseUiState::default();
        ui.resize(Px::<View>::new(1200.0), Px::<View>::new(2600.0));
        let mut member = Self {
            rig: Rig {
                logic,
                ui,
                outbox: Vec::new(),
                sent: Vec::new(),
            },
            user,
            style: style.cloned(),
            chrome: Chrome::default(),
            speller: std::rc::Rc::clone(speller),
            now: Instant::<PageLoad>::new(0.0),
            dirty: true,
            page: String::new(),
            ran: Vec::new(),
        };
        member.rig.ui.cursor = cursor;
        // The open of a document tells the view it changed, so the first
        // pause reads the lists.
        member.hear(&ProseEvent::DocUpdated {
            payload: ambre_core::LoroPayload::Delta(Payload::new(Vec::new())),
        });
        member.answer();
        member.run(ProseCommand::Find(FindCommand::FindStart {
            query: query(),
        }));
        if let Some(style) = style {
            member.run(ProseCommand::Style(StyleCommand::ReadStyle {
                style: style.clone(),
            }));
        }
        member.settle();
        member
    }

    fn hear(&mut self, event: &ProseEvent) {
        self.dirty = true;
        self.rig.ui.apply_event(event);
        match event {
            ProseEvent::UndoState { undo, redo } => {
                self.chrome.history = format!("undo {undo:?}, redo {redo:?}");
            }
            ProseEvent::StyleValues(shown) => self.chrome.style = Some(shown.as_ref().clone()),
            // The edit view closes: the panel closes it as it deletes the
            // style, and the event closes it for a style lost another way.
            ProseEvent::StyleDeleted(_) | ProseEvent::StyleLost(_) => {
                self.chrome.style = None;
                self.style = None;
            }
            _ => {}
        }
    }

    /// What the Logic thread hands over as a pass ends: the spelling, then
    /// the layout when it changed.
    fn answer(&mut self) {
        if let Some(event) = self.rig.logic.layout_event() {
            self.hear(&event);
        }
        loop {
            let (jobs, out) = self.rig.logic.spell_pass();
            for event in &out.display {
                self.hear(event);
            }
            if jobs.is_empty() {
                return;
            }
            for (ticket, job) in jobs {
                let answer = self.speller.convert(&job);
                let answer = answer.map_err(|_| ambre_convert::JobFailure::Unavailable);
                let out = self.rig.logic.handle_spelled(ticket, &answer);
                for event in out.iter().flat_map(|out| &out.display) {
                    self.hear(event);
                }
            }
        }
    }

    /// Run one command in the Logic state, and hand its answer over.
    fn run(&mut self, command: ProseCommand) {
        let named = format!("{command:?}");
        let kind = kind_of(&command);
        assert_eq!(
            command.is_mutating(),
            !matches!(kind, Kind::Reads),
            "{named} is classed as the role gate reads it"
        );
        let reads = matches!(kind, Kind::Reads);
        if let Kind::Writes(case) = kind {
            self.ran.push(case);
        }
        let logic = &mut self.rig.logic;
        let out = if ProseState::conversion_family(&command).is_some() {
            logic.handle_converted_in_family(command)
        } else {
            logic.handle_view_command(command)
        };
        assert!(
            !reads || out.update.is_none(),
            "{named} is classed as a read, and it wrote"
        );
        for event in &out.display {
            self.hear(event);
        }
        self.answer();
    }

    /// One frame of the host: the input held, the reads the view owes, then a
    /// paint when anything arrived. Answers whether it sent a command.
    fn frame(&mut self) -> bool {
        self.now = Instant::<PageLoad>::new(self.now.get() + 1000.0);
        let mut sent = std::mem::take(&mut self.rig.outbox);
        let ui = &mut self.rig.ui;
        let _ = ui.replay(&mut |command| {
            sent.push(command);
            SendResult::Sent
        });
        if let Some(command) = ui.marks_query() {
            ui.marks_sent();
            sent.push(command);
        }
        sent.extend(ui.tick(self.now));
        sent.extend(ui.window_request());
        let any = !sent.is_empty();
        for command in sent {
            self.run(command);
        }
        if std::mem::take(&mut self.dirty) {
            let mut ops = RecordingSurface::keeping_paths();
            self.rig.ui.paint(&mut ops, &palette());
            self.page = format!("{:?} {:?}", ops.ops(), ops.filled_paths());
        }
        any
    }

    /// Run the frames of the host until a pause has passed and nothing more
    /// is asked.
    fn settle(&mut self) {
        let mut quiet = 0;
        for _ in 0..24 {
            quiet = if self.frame() { 0 } else { quiet + 1 };
            if quiet == 2 {
                return;
            }
        }
        panic!("the view never settles");
    }

    /// A page opened afresh on the same document, at the same place.
    fn reopened(&self) -> Self {
        let ui = &self.rig.ui;
        let mut fresh = Self::opening(
            opened(&self.rig.logic, AFRESH, self.user),
            self.user,
            ui.cursor,
            self.style.as_ref(),
            &self.speller,
        );
        if ui.edit_mode == EditMode::Suggesting {
            fresh.run(ProseCommand::EnableTrackChanges { mode: ui.edit_mode });
        }
        for _ in 0..ui.find_matches.len() {
            if fresh.rig.ui.find_current == ui.find_current {
                break;
            }
            fresh.run(ProseCommand::Find(FindCommand::FindNext));
        }
        fresh.rig.ui.viewport = ui.viewport;
        fresh.rig.ui.caret_affinity = ui.caret_affinity;
        // A band is drawn on every page: the place names the page too.
        fresh.rig.ui.band.page = ui.band.page;
        fresh.dirty = true;
        fresh.settle();
        fresh
    }

    /// Every surface, in plain text. `Debug` hides what a user typed, so the
    /// texts are written beside it.
    fn shown(&self) -> Shown {
        let ui = &self.rig.ui;
        let bar = ui.toolbar();
        let styles: Vec<_> = bar
            .values
            .iter()
            .flat_map(|values| values.styles.iter().map(|s| s.name.as_str()))
            .collect();
        let link = bar
            .active
            .as_ref()
            .and_then(|marks| marks.link.as_ref().map(|url| url.as_str().to_owned()));
        let mut in_cells: Vec<_> = ui
            .shaped
            .tables
            .values()
            .flat_map(|table| table.cells.iter())
            .flat_map(|cell| cell.blocks.iter().map(|(id, _, _)| *id))
            .collect();
        in_cells.sort();
        let texts: Vec<_> = ui
            .shaped
            .window_blocks()
            .map(|(_, block)| block.block_id)
            .chain(in_cells)
            .map(|id| {
                let id = crate::logic::outcome::block_id(id);
                (id, ui.shown_text(id))
            })
            .collect();
        let threads = ui.panel_threads();
        let replies: Vec<_> = threads
            .iter()
            .flat_map(|t| t.thread.replies.iter().map(|r| &r.text))
            .collect();
        let links: Vec<_> = ui.links.iter().map(|l| l.url.as_str()).collect();
        let refs: Vec<_> = ui.cross_refs.iter().map(|r| &r.shown).collect();
        let mut entries: Vec<_> = ui
            .tocs
            .iter()
            .filter(|(id, _)| {
                ui.flow_index(&crate::logic::outcome::tree_id(*id))
                    .is_some()
            })
            .map(|(id, toc)| {
                let titles: Vec<_> = toc.entries.iter().map(|e| &e.text).collect();
                format!("{id:?} {toc:?} {titles:?}")
            })
            .collect();
        entries.sort();
        let mut misspelled: Vec<_> = ui.misspelled.iter().collect();
        misspelled.sort_by_key(|(id, _)| format!("{id:?}"));
        let mut names: Vec<_> = ui.shaped.codes.values().map(ToString::to_string).collect();
        names.sort();
        let mut pictures: Vec<_> = ui
            .shaped
            .pictures
            .values()
            .map(|shape| {
                let text = |run: &Option<crate::logic::layout::run::ShapedRun>| {
                    run.as_ref().map(|run| run.data().text().to_owned())
                };
                format!("{:?} {:?}", text(&shape.alt), text(&shape.caption))
            })
            .collect();
        pictures.sort();
        let page = ui.page_in_view().unwrap_or(Pos::new(0));
        let layout = &ui.shaped.layout;
        vec![
            ("the page", self.page.clone()),
            ("the text", format!("{texts:?}")),
            ("the caret", format!("{:?}", ui.cursor)),
            ("the panel", format!("{bar:?} {styles:?} {link:?}")),
            (
                "the head of the panel",
                format!("{:?}", ui.caret_paragraph()),
            ),
            ("the words selected", format!("{:?}", ui.selected_words())),
            (
                "the status bar",
                format!(
                    "{:?}",
                    crate::ui::status::status_figures(&ui.word_count, page).labels()
                ),
            ),
            ("the ruler", format!("{:?}", ui.ruler())),
            ("the scroll bar", format!("{:?}", ui.scroll_bar())),
            (
                "the page section",
                format!("{:?} {:?}", layout.format, layout.fonts),
            ),
            ("the mode", format!("{:?}", ui.edit_mode)),
            ("the comments", format!("{threads:?} {replies:?}")),
            ("the suggestions", format!("{:?}", ui.suggestions)),
            ("the links", format!("{:?} {links:?}", ui.links)),
            (
                "the cross references",
                format!("{:?} {refs:?}", ui.cross_refs),
            ),
            ("the contents entries", format!("{entries:?}")),
            ("the names of the code", format!("{names:?}")),
            ("the texts of the pictures", format!("{pictures:?}")),
            (
                "the search",
                format!("{:?} {:?}", ui.find_matches, ui.find_current),
            ),
            ("the misspelled words", format!("{misspelled:?}")),
            (
                "the table section",
                format!(
                    "{:?} {:?} {:?} {:?}",
                    ui.table_focus(),
                    ui.cell_scope(),
                    ui.cell_bar(),
                    ui.cell_reading()
                ),
            ),
            ("the style view", format!("{:?}", self.chrome.style)),
        ]
    }

    /// Compare the view with a page opened afresh, and answer what that page
    /// shows. `stale` collects what differs.
    fn check(&self, step: &str, stale: &mut Vec<String>) -> Shown {
        let answered = self.shown();
        let afresh = self.reopened().shown();
        for ((name, was), (_, now)) in answered.iter().zip(&afresh) {
            if was != now {
                stale.push(format!("{step}: {name} is stale\n    {}", parted(was, now)));
            }
        }
        afresh
    }

    /// The operations this member holds, for the updates of the next step.
    fn version(&self) -> VersionVector {
        self.rig.logic.crdt().oplog_vv()
    }

    /// Do what the user does, and answer the delta it made.
    fn act(&mut self, act: Act) -> Option<Payload<DeltaBytes>> {
        let before = self.version();
        match act {
            Act::Send(command) => self.run(command),
            Act::Input(input) => {
                self.rig.input(input);
            }
        }
        self.settle();
        (self.version() != before).then(|| {
            let bytes = self.rig.logic.crdt().export(ExportMode::updates(&before));
            Payload::new(bytes.expect("the delta is exported"))
        })
    }

    /// Take the delta of a member.
    fn receive(&mut self, delta: &Payload<DeltaBytes>) {
        for event in self.rig.logic.apply_remote(delta) {
            self.hear(&event);
        }
        self.answer();
        self.settle();
    }
}

/// Where two texts part, with a little of each.
fn parted(was: &str, now: &str) -> String {
    let at = was
        .chars()
        .zip(now.chars())
        .take_while(|(a, b)| a == b)
        .count();
    let cut = |s: &str| {
        s.chars()
            .skip(at.saturating_sub(60))
            .take(160)
            .collect::<String>()
    };
    format!("shows    {}\n    afresh   {}", cut(was), cut(now))
}

/// How the user does a write: a command a surface sends, or an input.
enum Act {
    Send(ProseCommand),
    Input(ProseInput),
}

impl From<ProseCommand> for Act {
    fn from(command: ProseCommand) -> Self {
        Self::Send(command)
    }
}

impl From<ProseInput> for Act {
    fn from(input: ProseInput) -> Self {
        Self::Input(input)
    }
}

impl From<ProseKey> for Act {
    fn from(key: ProseKey) -> Self {
        Self::Input(ProseInput::Key {
            key,
            mods: ModifierKeys::NONE,
        })
    }
}

/// Whether a command writes the document, and which case covers it.
enum Kind {
    Writes(Case),
    /// The role gate counts the command as a write, and no open page runs it
    /// to a change. The reason stands beside its arm in [`kind_of`].
    Idle,
    /// The command writes nothing, so no answer can leave the view behind.
    Reads,
}

/// Declares the write commands, each with the case that covers it. A name
/// cannot exist without its case, nor a case without its place in `ALL`.
macro_rules! writes {
    ($ids:ident; $($name:ident => $case:expr,)+) => {
        #[derive(Clone, Copy, Debug, PartialEq)]
        enum Case { $($name,)+ }
        impl Case {
            const ALL: &'static [Self] = &[$(Self::$name,)+];
            /// What the user does, over the shared document.
            fn case($ids: &Ids, write: Self) -> Act {
                match write { $(Self::$name => Act::from($case),)+ }
            }
        }
    };
}

fn mark(root: MarkRoot, value: &str) -> Option<crate::message::MarkValue> {
    validate_value(&root.key(), Some(value)).ok()
}

/// A command over the selection the panel captured.
macro_rules! over {
    ($ids:ident, $name:ident $(, $field:ident: $value:expr)*) => {
        ProseCommand::$name { anchor: $ids.held.0, focus: $ids.held.1, $($field: $value,)* }
    };
    ($ids:ident, in $family:ident $command:ident, $name:ident $(, $field:ident: $value:expr)*) => {
        ProseCommand::$family($command::$name {
            anchor: $ids.held.0, focus: $ids.held.1, $($field: $value,)*
        })
    };
}

writes! { ids;
    InsertText => ProseInput::Text("my ".to_owned()),
    DeleteText => ProseKey::Backspace,
    DeleteRange => ProseKey::Backspace,
    SplitBlock => ProseKey::Enter,
    ApplyMark => ProseCommand::ApplyMark {
        block_id: ids.first, range: span(0, 8), key: MarkRoot::Bold.key(), value: None,
    },
    RemoveMark => ProseCommand::RemoveMark {
        block_id: ids.first, range: span(22, 25), key: MarkRoot::Link.key(),
    },
    InsertBlock => ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(ids.title),
        init: BlockInit::Heading { level: HeadingLevel::H2 },
        style_id: None,
    },
    DeleteBlock => ProseCommand::DeleteBlock { block_id: ids.closing },
    MoveBlock => ProseCommand::MoveBlock {
        block_id: ids.closing, new_parent: None, after_id: Some(ids.title),
    },
    Typeset => ProseCommand::Typeset(crate::message::Typeset {
        block_id: ids.first,
        at: Pos::ZERO,
        typed: "'".to_owned(),
        form: "\u{2019}",
    }),
    SetHeadingLevel => ProseCommand::SetHeadingLevel {
        block_id: ids.first, level: Some(HeadingLevel::H2),
    },
    SetCodeLang => ProseCommand::SetCodeLang { block_id: ids.code, lang: Validated::parse("python").ok() },
    SetListStyle => ProseCommand::SetListStyle {
        block_id: ids.item, style: ListStyle::Ordered(OrderedStyle::LowerRoman),
    },
    StartTypedList => ProseCommand::StartTypedList {
        block_id: ids.first, marker: crate::message::TypedMarker::Hyphen,
    },
    IndentList => ProseCommand::IndentList { block_id: ids.next_item },
    UnindentList => ProseCommand::UnindentList { block_id: ids.next_item },
    SetParagraphStyle => ProseCommand::SetParagraphStyle {
        block_id: ids.first,
        style: ParagraphStyle {
            align: Some(Align::Center),
            indent_left: Some(points(36.0)),
            ..ParagraphStyle::default()
        },
    },
    SetTabStop => ProseCommand::SetTabStop {
        block_id: ids.first,
        from: None,
        to: Some(TabStop {
            position: points(400.0),
            alignment: TabAlignment::Right,
            leader: TabLeader::Dotted,
        }),
    },
    InsertTable => ProseCommand::InsertTable {
        parent_id: None,
        after_id: Some(ids.title),
        rows: Len::<Row>::new(2),
        cols: Len::<Col>::new(2),
    },
    InsertTableRow => ProseCommand::InsertTableRow {
        table_id: ids.table, after_row: Some(ids.rows[0]),
    },
    DeleteTableRow => ProseCommand::DeleteTableRow { row_id: ids.rows[2] },
    InsertTableCol => ProseCommand::InsertTableCol {
        table_id: ids.table, at_col: Pos::<Col>::new(1), width: None,
    },
    DeleteTableCol => ProseCommand::DeleteTableCol {
        table_id: ids.table, col_index: Pos::<Col>::new(2),
    },
    ResizeTableCol => ProseCommand::ResizeTableCol {
        table_id: ids.table, col_index: Pos::<Col>::new(1), width: points(90.0),
    },
    MergeTableCells => ProseCommand::MergeTableCells {
        table_id: ids.table, start: pos((1, 1)), end: pos((1, 2)), mode: MergeMode::All,
    },
    UnmergeTableCell => ProseCommand::UnmergeTableCell { cell_id: ids.merged },
    SetCellStyle => ProseCommand::SetCellStyle {
        cell_id: ids.cell,
        bg: Some(ambre_core::Rgb::from_bits(0x00ff_8800)),
        valign: None,
        border: None,
        padding: Some(points(6.0)),
    },
    DrawTableBorders => ProseCommand::DrawTableBorders(crate::message::TableBorders {
        table_id: ids.table,
        start: pos((1, 1)),
        end: pos((1, 1)),
        preset: ambre_core::BorderPreset::All,
        pen: ambre_core::BorderPen {
            line: ambre_core::BorderLine::Dashed,
            colour: Some(ambre_core::Rgb::from_bits(0x001f_4e79)),
        },
    }),
    FormatTableCells => ProseCommand::FormatTableCells {
        table_id: ids.table,
        start: pos((1, 1)),
        end: pos((1, 2)),
        format: CellFormat::Fill(Some(ambre_core::Rgb::from_bits(0x0022_8833))),
    },
    InsertTableLines => ProseCommand::InsertTableLines {
        table_id: ids.table, start: pos((1, 1)), end: pos((1, 1)), side: LineSide::Above,
    },
    DeleteTableLines => ProseCommand::DeleteTableLines {
        table_id: ids.table, start: pos((1, 1)), end: pos((1, 1)), axis: LineAxis::Rows,
    },
    PickTable => ProseCommand::PickTable {
        after_id: ids.title, rows: Len::<Row>::new(2), cols: Len::<Col>::new(2),
    },
    DeleteTable => ProseCommand::DeleteTable { table_id: ids.table },
    ClearTableCells => ProseCommand::ClearTableCells {
        table_id: ids.table, start: pos((1, 0)), end: pos((1, 2)),
    },
    SizeTableCols => ProseCommand::SizeTableCols {
        table_id: ids.table,
        first: Pos::<Col>::ZERO,
        last: Pos::<Col>::new(1),
        size: ColSize::Width(points(80.0)),
    },
    ResizeTableRows => ProseCommand::ResizeTableRows {
        table_id: ids.table,
        first: Pos::<Row>::new(1),
        last: Pos::<Row>::new(1),
        height: points(60.0),
    },
    SetTableWidth => ProseCommand::SetTableWidth {
        table_id: ids.table, width: Some(points(200.0)),
    },
    SetTablePlace => ProseCommand::SetTablePlace {
        // A table as wide as the page has one place, so the ground narrows it.
        table_id: ids.table, place: TablePlace::Centre,
    },
    RepeatHeaderRows => ProseCommand::RepeatHeaderRows {
        table_id: ids.table, through: Pos::<Row>::ZERO,
    },
    StepTableCell => ProseCommand::StepTableCell {
        // Past the last cell, the step adds a row.
        cell_id: ids.corner, direction: ambre_core::StepDirection::Forward,
    },
    InsertToc => ProseCommand::InsertToc {
        parent_id: None,
        after_id: Some(ids.last),
        max_level: HeadingLevel::H1,
        numbered: TocNumbering::Plain,
    },
    UpdateTocConfig => ProseCommand::UpdateTocConfig {
        block_id: ids.toc, max_level: Some(HeadingLevel::H1), numbered: Some(TocNumbering::Plain),
    },
    InsertImage => ProseCommand::InsertImage {
        parent_id: None,
        after_id: Some(ids.title),
        content_hash: hash_of("b"),
        alt: Validated::new("A pier."),
        size: DisplaySize::new(Px::<Doc>::new(200.0), Px::<Doc>::new(300.0)),
    },
    ResizeImage => ProseCommand::ResizeImage {
        block_id: ids.picture,
        size: DisplaySize::new(Px::<Doc>::new(80.0), Px::<Doc>::new(60.0)),
        lock_aspect: AspectLock::Locked,
    },
    SetImageAlign => ProseCommand::SetImageAlign {
        block_id: ids.picture, align: ImageAlign::Right,
    },
    SetImageAlt => ProseCommand::SetImageAlt {
        block_id: ids.picture, alt: Validated::new("A lighthouse at dusk."),
    },
    SetImageCaption => ProseCommand::SetImageCaption {
        block_id: ids.picture, caption: Validated::new("At dusk"),
    },
    Paste => ProseInput::Paste {
        text: "bold\nword".to_owned(),
        html: Some("<p><b>bold</b></p><p>word</p>".to_owned()),
        rich: None,
    },
    FormatSelection => over!(ids, FormatSelection,
        key: MarkRoot::Italic.key(), action: MarkAction::Apply),
    SetHeaderEnabled => ProseCommand::SetHeaderEnabled { shown: BandState::On },
    SetFooterEnabled => ProseCommand::SetFooterEnabled { shown: BandState::Off },
    SetDifferentFirstPage => ProseCommand::SetDifferentFirstPage {
        first_page: FirstPage::OwnBands,
    },
    InsertHeaderField => ProseCommand::InsertHeaderField {
        field: HeaderField::PageNumber, target: HfTarget::Regular, pos: at(0),
    },
    InsertFooterField => ProseCommand::InsertFooterField {
        field: HeaderField::PageNumber, target: HfTarget::Regular, pos: at(0),
    },
    InsertPageNumber => ProseCommand::InsertPageNumber { target: HfTarget::Regular },
    SetBandAlign => ProseCommand::SetBandAlign {
        block_id: ids.footer, align: Align::Right,
    },
    StampModified => ProseCommand::StampModified {
        now: Instant::<Authored>::new(86_400_000_000),
    },
    SetDocumentLocale => ProseCommand::SetDocumentLocale {
        locale: ambre_client_core::DocumentLocale::parse("de").expect("a tag"),
    },
    SetPageFormat => ProseCommand::SetPageFormat {
        format: crate::ui::panel::with_orientation(
            crate::logic::document::PageFormat::default(),
            crate::logic::document::Orientation::Landscape,
        ),
    },
    ClearSelectionMarks => over!(ids, ClearSelectionMarks),
    MarkSelection => over!(ids, MarkSelection,
        key: MarkRoot::Ink.key(), value: mark(MarkRoot::Ink, "#c81e1eff")),
    SetSelectionParagraph => over!(ids, SetSelectionParagraph, style: ParagraphStyle {
        align: Some(Align::Right),
        ..ParagraphStyle::default()
    }),
    SetSelectionDropCap => over!(ids, SetSelectionDropCap, edit: DropCapEdit {
        place: Some(DropCapPlace::Dropped),
        ..DropCapEdit::default()
    }),
    SetSelectionKind => over!(ids, SetSelectionKind,
        kind: ParagraphKind::Heading(HeadingLevel::H3)),
    ToggleSelectionHeading => over!(ids, ToggleSelectionHeading, level: HeadingLevel::H4),
    SetSelectionList => over!(ids, SetSelectionList,
        style: ListStyle::Bullet,
        marker: ListMarker { before: None, after: None }),
    SetSelectionStyle => over!(ids, SetSelectionStyle, style: ids.style.clone()),
    CreateStyleFromSelection => over!(ids, in Style StyleCommand, CreateStyleFromSelection,
        name: Opaque::new("Aside".to_owned()), kind: StyleKind::Paragraph),
    EditStyle => ProseCommand::Style(StyleCommand::EditStyle {
        style: ids.style.clone(),
        edit: StyleEdit::SetMark {
            key: MarkRoot::FontSize.key(), value: mark(MarkRoot::FontSize, "18"),
        },
    }),
    CopyFormat => over!(ids, CopyFormat, step: FormatStep::Lay),
    UpdateStyleToMatch => over!(ids, in Style StyleCommand, UpdateStyleToMatch),
    RenameStyle => ProseCommand::Style(StyleCommand::RenameStyle {
        style: ids.style.clone(), name: Opaque::new("Lede".to_owned()),
    }),
    DeleteStyle => ProseCommand::Style(StyleCommand::DeleteStyle { style: ids.style.clone() }),
    RestoreStyle => ProseCommand::Style(StyleCommand::RestoreStyle { style: ids.style.clone() }),
    ClearSourceProperty => over!(ids, in Style StyleCommand, ClearSourceProperty,
        property: SourceProperty::Mark(MarkRoot::Underline.key())),
    IndentSelection => over!(ids, IndentSelection, step: IndentStep::In),
    SetDefaultFont => ProseCommand::SetDefaultFont {
        font: DefaultFont::Body(ambre_core::FontFamily::Serif),
    },
    ReplaceOne => ProseCommand::Find(FindCommand::ReplaceOne { replacement: "term".to_owned() }),
    ReplaceAll => ProseCommand::Find(FindCommand::ReplaceAll { replacement: "term".to_owned() }),
    CorrectSpelling => ProseCommand::Spelling(SpellingCommand::CorrectSpelling {
        block_id: ids.first,
        range: span(13, 16),
        replacement: Validated::<ambre_convert::spelling::SpellWord>::parse("the")
            .expect("a word"),
    }),
    InsertFootnote => ProseCommand::InsertFootnote {
        block_id: ids.first, pos: at(3), note_text: "another".to_owned(),
    },
    EditFootnote => ProseCommand::EditFootnote {
        footnote_id: ids.note, new_text: "a longer note".to_owned(),
    },
    DeleteFootnote => ProseCommand::DeleteFootnote { footnote_id: ids.note },
    AddComment => ProseCommand::AddComment {
        block_id: ids.second, range: span(1, 7), text: "how".to_owned(), now: NOW,
    },
    ReplyToComment => ProseCommand::ReplyToComment {
        comment_id: ids.thread, text: "because".to_owned(), now: NOW,
    },
    ResolveComment => ProseCommand::ResolveComment { comment_id: ids.thread },
    ReopenComment => ProseCommand::ReopenComment { comment_id: ids.thread },
    DeleteComment => ProseCommand::DeleteComment { comment_id: ids.thread },
    DeleteReply => ProseCommand::DeleteReply {
        comment_id: ids.thread, reply_id: ids.reply,
    },
    EditCommentReply => ProseCommand::EditCommentReply {
        comment_id: ids.thread, reply_id: ids.reply, new_text: "why not".to_owned(),
    },
    EnableTrackChanges => ProseCommand::EnableTrackChanges { mode: EditMode::Suggesting },
    AcceptSuggestion => ProseCommand::Suggestion(SuggestionVerdict::Accept { suggestion_id: ids.suggested }),
    RejectSuggestion => ProseCommand::Suggestion(SuggestionVerdict::Reject { suggestion_id: ids.suggested }),
    AcceptAllSuggestions => ProseCommand::Suggestion(SuggestionVerdict::AcceptAll),
    RejectAllSuggestions => ProseCommand::Suggestion(SuggestionVerdict::RejectAll),
    InsertCrossRef => ProseCommand::InsertCrossRef {
        block_id: ids.first,
        pos: at(0),
        target_block_id: ids.closing,
        kind: CrossRefKind::HeadingNumber,
    },
    Undo => ProseKey::Undo,
    Redo => ProseKey::Redo,
    Import => ProseCommand::Interop(InteropRequest::Import(ProseImport {
        format: ImportFormat::Markdown,
        data: Payload::new(b"# Added word\n\ntext".to_vec()),
        now: NOW,
        zone: crate::message::TimeZone::default(),
    })),
}

/// What the document needs before `write` can land.
fn ground(write: Case, ids: &Ids) -> Vec<ProseCommand> {
    let underline = over!(
        ids,
        FormatSelection,
        key: MarkRoot::Underline.key(),
        action: MarkAction::Apply
    );
    match write {
        Case::Typeset => vec![ProseCommand::InsertText {
            block_id: ids.first,
            pos: Pos::ZERO,
            text: "'".to_owned(),
        }],
        Case::StartTypedList => vec![ProseCommand::InsertText {
            block_id: ids.first,
            pos: Pos::ZERO,
            text: "- ".to_owned(),
        }],
        Case::UnindentList => vec![ProseCommand::IndentList {
            block_id: ids.next_item,
        }],
        Case::SetTablePlace => vec![ProseCommand::SetTableWidth {
            table_id: ids.table,
            width: Some(points(200.0)),
        }],
        Case::ClearSelectionMarks | Case::ClearSourceProperty => vec![underline],
        Case::UpdateStyleToMatch => vec![over!(
            ids,
            SetSelectionParagraph,
            style: ParagraphStyle {
                align: Some(Align::Right),
                ..ParagraphStyle::default()
            }
        )],
        Case::InsertHeaderField => vec![ProseCommand::SetHeaderEnabled {
            shown: BandState::On,
        }],
        Case::RestoreStyle => vec![ProseCommand::Style(StyleCommand::DeleteStyle {
            style: ids.style.clone(),
        })],
        Case::ReopenComment => vec![ProseCommand::ResolveComment {
            comment_id: ids.thread,
        }],
        _ => Vec::new(),
    }
}

/// The class of a command. No wildcard: a new variant does not build until it
/// names its case, or stands among the commands that write nothing.
fn kind_of(command: &ProseCommand) -> Kind {
    use ProseCommand as C;
    Kind::Writes(match command {
        C::InsertText { .. } => Case::InsertText,
        C::DeleteText { .. } => Case::DeleteText,
        C::DeleteRange { .. } => Case::DeleteRange,
        C::SplitBlock { .. } => Case::SplitBlock,
        C::ApplyMark { .. } => Case::ApplyMark,
        C::RemoveMark { .. } => Case::RemoveMark,
        C::InsertBlock { .. } => Case::InsertBlock,
        C::DeleteBlock { .. } => Case::DeleteBlock,
        C::MoveBlock { .. } => Case::MoveBlock,
        C::SetHeadingLevel { .. } => Case::SetHeadingLevel,
        C::SetCodeLang { .. } => Case::SetCodeLang,
        C::SetListStyle { .. } => Case::SetListStyle,
        C::StartTypedList { .. } => Case::StartTypedList,
        C::Typeset(_) => Case::Typeset,
        C::IndentList { .. } => Case::IndentList,
        C::UnindentList { .. } => Case::UnindentList,
        C::SetParagraphStyle { .. } => Case::SetParagraphStyle,
        C::SetTabStop { .. } => Case::SetTabStop,
        C::InsertTable { .. } => Case::InsertTable,
        C::InsertTableRow { .. } => Case::InsertTableRow,
        C::DeleteTableRow { .. } => Case::DeleteTableRow,
        C::InsertTableCol { .. } => Case::InsertTableCol,
        C::DeleteTableCol { .. } => Case::DeleteTableCol,
        C::ResizeTableCol { .. } => Case::ResizeTableCol,
        C::MergeTableCells { .. } => Case::MergeTableCells,
        C::UnmergeTableCell { .. } => Case::UnmergeTableCell,
        C::SetCellStyle { .. } => Case::SetCellStyle,
        C::DrawTableBorders(_) => Case::DrawTableBorders,
        C::FormatTableCells { .. } => Case::FormatTableCells,
        C::InsertTableLines { .. } => Case::InsertTableLines,
        C::DeleteTableLines { .. } => Case::DeleteTableLines,
        C::PickTable { .. } => Case::PickTable,
        C::DeleteTable { .. } => Case::DeleteTable,
        C::ClearTableCells { .. } => Case::ClearTableCells,
        C::SizeTableCols { .. } => Case::SizeTableCols,
        C::ResizeTableRows { .. } => Case::ResizeTableRows,
        C::SetTableWidth { .. } => Case::SetTableWidth,
        C::SetTablePlace { .. } => Case::SetTablePlace,
        C::RepeatHeaderRows { .. } => Case::RepeatHeaderRows,
        C::StepTableCell { .. } => Case::StepTableCell,
        C::InsertToc { .. } => Case::InsertToc,
        C::UpdateTocConfig { .. } => Case::UpdateTocConfig,
        C::InsertImage { .. } => Case::InsertImage,
        C::ResizeImage { .. } => Case::ResizeImage,
        C::SetImageAlign { .. } => Case::SetImageAlign,
        C::SetImageAlt { .. } => Case::SetImageAlt,
        C::SetImageCaption { .. } => Case::SetImageCaption,
        C::Paste { .. } => Case::Paste,
        C::FormatSelection { .. } => Case::FormatSelection,
        C::SetHeaderEnabled { .. } => Case::SetHeaderEnabled,
        C::SetFooterEnabled { .. } => Case::SetFooterEnabled,
        C::SetDifferentFirstPage { .. } => Case::SetDifferentFirstPage,
        C::InsertHeaderField { .. } => Case::InsertHeaderField,
        C::InsertFooterField { .. } => Case::InsertFooterField,
        C::InsertPageNumber { .. } => Case::InsertPageNumber,
        C::SetBandAlign { .. } => Case::SetBandAlign,
        C::StampModified { .. } => Case::StampModified,
        C::SetDocumentLocale { .. } => Case::SetDocumentLocale,
        C::SetPageFormat { .. } => Case::SetPageFormat,
        C::ClearSelectionMarks { .. } => Case::ClearSelectionMarks,
        C::MarkSelection { .. } => Case::MarkSelection,
        C::SetSelectionParagraph { .. } => Case::SetSelectionParagraph,
        C::SetSelectionDropCap { .. } => Case::SetSelectionDropCap,
        C::SetSelectionKind { .. } => Case::SetSelectionKind,
        C::ToggleSelectionHeading { .. } => Case::ToggleSelectionHeading,
        C::SetSelectionList { .. } => Case::SetSelectionList,
        C::SetSelectionStyle { .. } => Case::SetSelectionStyle,
        C::Style(StyleCommand::CreateStyleFromSelection { .. }) => Case::CreateStyleFromSelection,
        C::Style(StyleCommand::EditStyle { .. }) => Case::EditStyle,
        C::CopyFormat { step: FormatStep::Lay, .. } => Case::CopyFormat,
        C::Style(StyleCommand::UpdateStyleToMatch { .. }) => Case::UpdateStyleToMatch,
        C::Style(StyleCommand::RenameStyle { .. }) => Case::RenameStyle,
        C::Style(StyleCommand::DeleteStyle { .. }) => Case::DeleteStyle,
        C::Style(StyleCommand::RestoreStyle { .. }) => Case::RestoreStyle,
        C::Style(StyleCommand::ClearSourceProperty { .. }) => Case::ClearSourceProperty,
        C::IndentSelection { .. } => Case::IndentSelection,
        C::SetDefaultFont { .. } => Case::SetDefaultFont,
        C::Find(FindCommand::ReplaceOne { .. }) => Case::ReplaceOne,
        C::Find(FindCommand::ReplaceAll { .. }) => Case::ReplaceAll,
        C::Spelling(SpellingCommand::CorrectSpelling { .. }) => Case::CorrectSpelling,
        C::InsertFootnote { .. } => Case::InsertFootnote,
        C::EditFootnote { .. } => Case::EditFootnote,
        C::DeleteFootnote { .. } => Case::DeleteFootnote,
        C::AddComment { .. } => Case::AddComment,
        C::ReplyToComment { .. } => Case::ReplyToComment,
        C::ResolveComment { .. } => Case::ResolveComment,
        C::ReopenComment { .. } => Case::ReopenComment,
        C::DeleteComment { .. } => Case::DeleteComment,
        C::DeleteReply { .. } => Case::DeleteReply,
        C::EditCommentReply { .. } => Case::EditCommentReply,
        C::EnableTrackChanges { .. } => Case::EnableTrackChanges,
        C::Suggestion(SuggestionVerdict::Accept { .. }) => Case::AcceptSuggestion,
        C::Suggestion(SuggestionVerdict::Reject { .. }) => Case::RejectSuggestion,
        C::Suggestion(SuggestionVerdict::AcceptAll) => Case::AcceptAllSuggestions,
        C::Suggestion(SuggestionVerdict::RejectAll) => Case::RejectAllSuggestions,
        C::InsertCrossRef { .. } => Case::InsertCrossRef,
        C::Undo => Case::Undo,
        C::Redo => Case::Redo,
        // The four formats land through one path, from one intermediate form.
        C::Interop(InteropRequest::Import(_)) => Case::Import,
        // The command waits for the Sync worker to store the bytes, then
        // lands as the block `InsertImage` writes.
        C::InsertImageFile { .. }
        | C::InsertPictures { .. }
        // The create path runs it before any page opens the document.
        | C::SeedNewDocument
        // A copy reads the document. The gate leaves it out of its reads.
        | C::CopyRange { .. }
        | C::CopyPicture(..) => return Kind::Idle,
        C::Sync { .. }
        | C::RetryImageLoad { .. }
        | C::ShowPages { .. }
        | C::ShowBlock { .. }
        | C::FlowWidth { .. }
        | C::SetDocumentName { .. }
        | C::CountWords
        | C::ReadMarks { .. }
        | C::CopyFormat { step: FormatStep::Take, .. }
        | C::ReadBlockKind { .. }
        | C::Style(StyleCommand::ListStyles)
        | C::Style(StyleCommand::StopReadingStyle)
        | C::Style(StyleCommand::ReadStyle { .. })
        | C::Find(FindCommand::FindStart { .. })
        | C::Find(FindCommand::FindNext)
        | C::Find(FindCommand::FindPrev)
        | C::Find(FindCommand::FindClose)
        | C::Spelling(SpellingCommand::SuggestSpelling { .. })
        | C::Spelling(SpellingCommand::IgnoreSpelling { .. })
        | C::Spelling(SpellingCommand::AddToDictionary { .. })
        | C::FollowCrossRef { .. }
        | C::UpdateCursor { .. }
        | C::Interop(InteropRequest::Export(_)) => return Kind::Reads,
    })
}

/// Run `write` under `focus` in both members, and collect what is stale.
fn run(write: Case, focus: Focus, speller: &Speller, stale: &mut Vec<String>) {
    let (mut logic, mut ids) = document();
    let (cursor, held) = match (write, focus) {
        // The key deletes a range only when one is selected.
        (Case::DeleteRange, _) | (_, Focus::Range) => {
            let held = ((ids.first, at(2)), (ids.second, at(4)));
            (held.1, held)
        }
        (_, Focus::Caret) => ((ids.first, at(3)), ids.held),
        (_, Focus::Cell) => {
            let held = ((ids.in_cell, at(0)), (ids.in_cell, at(4)));
            (held.1, held)
        }
    };
    ids.held = held;
    let selected =
        write != Case::DeleteText && (focus == Focus::Range || write == Case::DeleteRange);
    let cursor = Some(CursorPosition {
        block_id: cursor.0,
        offset: cursor.1,
        anchor: selected.then_some(held.0),
    });
    for command in ground(write, &ids) {
        let named = format!("{command:?}");
        assert!(
            logic.handle_command(command).update.is_some(),
            "{named} lands"
        );
    }
    // The style a write restores is a deleted one, which has no edit view.
    let style = (write != Case::RestoreStyle).then_some(&ids.style);
    // Each member opens the document, so no write of the ground is unseen.
    let logic = opened(&logic, NEAR.0, NEAR.1);
    let mut far = Member::opening(opened(&logic, FAR.0, FAR.1), FAR.1, cursor, style, speller);
    let mut near = Member::opening(logic, NEAR.1, cursor, style, speller);
    if write == Case::Undo {
        // The undo needs a write to take back.
        let typed = near.act(Act::from(ProseInput::Text("my ".to_owned())));
        far.receive(&typed.expect("the text is written"));
    }
    if write == Case::CopyFormat {
        // The format belongs to the session, so the member takes it.
        near.act(Act::from(ProseCommand::CopyFormat {
            anchor: (ids.title, at(0)),
            focus: (ids.title, at(1)),
            step: FormatStep::Take,
        }));
    }
    let before = near.check("before any write", stale);
    let steps = [
        ("the command", Case::case(&ids, write)),
        ("its undo", Act::from(ProseKey::Undo)),
        ("its redo", Act::from(ProseKey::Redo)),
    ];
    for (n, (step, act)) in steps.into_iter().enumerate() {
        let delta = near.act(act);
        if n == 0 && !near.ran.contains(&write) {
            stale.push(format!(
                "{write:?}, {focus:?} in focus: it ran {:?} instead",
                near.ran
            ));
        }
        let step = format!("{write:?}, {focus:?} in focus, {step}");
        let after = near.check(&step, stale);
        if n == 0 && unseen(write).is_none() {
            if delta.is_none() {
                stale.push(format!("{step}: the case writes nothing"));
            } else if after == before {
                stale.push(format!("{step}: the case changes nothing on screen"));
            }
        }
        if let Some(delta) = delta {
            far.receive(&delta);
        }
        far.check(&format!("{step}, seen by a peer"), stale);
    }
}

/// Why `write` changes nothing on screen, when it changes nothing.
fn unseen(write: Case) -> Option<&'static str> {
    match write {
        Case::Redo => Some("the redo of each other case covers it"),
        Case::EnableTrackChanges => Some("the mode belongs to the session, so no peer sees it"),
        Case::RepeatHeaderRows => Some("the table fits on one page, so no row repeats"),
        Case::StampModified => Some("no surface shows the stamp"),
        _ => None,
    }
}

/// Run every write under `focus`, and fail with each surface that is stale.
fn holds(focus: Focus) {
    let family = ambre_core::ConverterFamily::SpellEn;
    let speller = Converter::load(family, &Payload::new(Vec::new()));
    let speller = std::rc::Rc::new(speller.expect("the host links the spelling engine"));
    let mut stale = Vec::new();
    for &write in Case::ALL {
        run(write, focus, &speller, &mut stale);
    }
    assert!(
        stale.is_empty(),
        "{} surfaces are stale:\n{}",
        stale.len(),
        stale.join("\n")
    );
}

/// `PROSE-UI-490`: after any write, its undo, its redo and a peer's update,
/// the view shows what a page opened afresh shows. The caret is in a
/// paragraph.
#[test]
fn every_write_shows_with_a_caret_in_the_text() {
    holds(Focus::Caret);
}

/// `PROSE-UI-490`: the same with text selected over two paragraphs.
#[test]
fn every_write_shows_with_text_selected() {
    holds(Focus::Range);
}

/// `PROSE-UI-490`: the same with the caret in a cell of a table.
#[test]
fn every_write_shows_with_a_caret_in_a_cell() {
    holds(Focus::Cell);
}

/// `PROSE-UI-502`: each command a surface sends runs on the shared document.
/// One that adds or takes away a live block, or that answers a caret, holds
/// the inputs after it. The import is left out: it lands once it is read.
#[test]
fn every_command_that_changes_the_blocks_holds_the_inputs_after_it() {
    use crate::logic::document;
    use crate::ui::input::sent::Sent;

    let blocks = |st: &ProseState| {
        let tree = document::blocks(st.crdt());
        let mut live: Vec<_> = tree.nodes();
        live.retain(|id| document::live(&tree, id).is_some());
        live.sort();
        live
    };
    let mut early = Vec::new();
    for &write in Case::ALL {
        let (mut logic, ids) = document();
        let command = match Case::case(&ids, write) {
            Act::Send(ProseCommand::Interop(_)) | Act::Input(_) => continue,
            Act::Send(command) => command,
        };
        for before in ground(write, &ids) {
            logic.handle_command(before);
        }
        let holds = matches!(Sent::of(&command), Some(Sent::Barrier));
        let was = blocks(&logic);
        let outcome = logic.handle_command(command);
        let caret = outcome.display.iter().any(|event| {
            matches!(
                event,
                ProseEvent::CaretPlaced { .. }
                    | ProseEvent::CellEntered { .. }
                    | ProseEvent::BlockSplit { .. }
            )
        });
        if (caret || blocks(&logic) != was) && !holds {
            early.push(write);
        }
    }
    assert!(early.is_empty(), "they hold nothing: {early:?}");
}

/// `PROSE-UI-503`: each command that turns a block into another kind is
/// classed so, and Tab then asks for the kind.
#[test]
fn every_command_that_changes_a_kind_makes_the_layout_late() {
    use crate::logic::document;
    use crate::ui::input::sent::Sent;

    let kinds = |st: &ProseState| {
        let tree = document::blocks(st.crdt());
        let mut kinds: Vec<_> = tree
            .nodes()
            .into_iter()
            .filter_map(|id| Some((id, document::block_type_of(&tree, &id)?)))
            .collect();
        kinds.sort_by_key(|(id, _)| *id);
        kinds
    };
    let mut missed = Vec::new();
    for &write in Case::ALL {
        let (mut logic, ids) = document();
        let command = match Case::case(&ids, write) {
            Act::Send(ProseCommand::Interop(_)) | Act::Input(_) => continue,
            Act::Send(command) => command,
        };
        for before in ground(write, &ids) {
            logic.handle_command(before);
        }
        let told = matches!(Sent::of(&command), Some(Sent::Barrier | Sent::Kind));
        let was = kinds(&logic);
        logic.handle_command(command);
        if kinds(&logic) != was && !told {
            missed.push(write);
        }
    }
    assert!(missed.is_empty(), "the view keeps the old kind: {missed:?}");
}
