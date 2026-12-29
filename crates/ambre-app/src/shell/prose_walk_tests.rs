//! The walk over every control of a text document, for each state of the user
//! and each kind of selection.

use super::prose_page::{Page, append};
use super::walk::{Gap, Styled, Visit, Walked, Width, calm, chords, settle, walk};
use ambre_bus::Role;
use ambre_canvas::PointerButton;
use ambre_chrome::commands::ModifierKeys;
use ambre_core::index::Len;
use ambre_core::{Point, Px, Size, Validated};
use ambre_prose::ProseState;
use ambre_prose::message::{BlockInit, HeadingLevel, ProseCommand, TocNumbering};
use ambre_prose::ui::commands::COMMANDS;
use ambre_prose::ui::panel::PanelKind;
use wasm_bindgen_test::wasm_bindgen_test;

const NONE: ambre_core::Flags<ModifierKeys> = ModifierKeys::NONE;
const SHIFT: ambre_core::Flags<ModifierKeys> = ModifierKeys::SHIFT;

impl Walked for Page {
    async fn settle(&mut self) {
        Page::settle(self).await;
    }

    fn sent(&self) -> usize {
        // What the view asks to draw the page, and no user asked for.
        let follows = |command: &&ProseCommand| {
            !matches!(
                command,
                ProseCommand::UpdateCursor { .. }
                    | ProseCommand::ReadMarks { .. }
                    | ProseCommand::ReadBlockKind { .. }
                    | ProseCommand::CountWords
                    | ProseCommand::ShowPages { .. }
                    | ProseCommand::ShowBlock { .. }
                    | ProseCommand::FlowWidth { .. }
            )
        };
        self.sent.iter().filter(follows).count() + self.others - self.idle
    }

    fn writes(&self) -> usize {
        self.sent.iter().filter(|c| c.is_mutating()).count()
    }

    fn canvas(&self) -> String {
        self.view(|view| {
            let s = view.state();
            format!(
                "{:?} {:?} {:?} {:?} {:?} {:?}",
                s.cursor, s.cell_pick, s.viewport, s.formatting_marks, s.ruler_shown, s.page_breaks
            )
        })
    }
}

/// What is selected when a walk starts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Page,
    Caret,
    Text,
    CaretInCell,
    Cells,
    Table,
    Band,
    Contents,
    Picture,
    Code,
    Note,
}

impl Kind {
    /// The kind of the panel, and what its head must read. A kind the panel
    /// gains has no walk until this match names one.
    fn of(panel: PanelKind) -> (Self, &'static str) {
        match panel {
            PanelKind::Page => (Self::Page, "Document"),
            PanelKind::Caret => (Self::Caret, "Caret"),
            PanelKind::Text => (Self::Text, "Selection"),
            PanelKind::CaretInCell => (Self::CaretInCell, "Caret"),
            PanelKind::Cells => (Self::Cells, "Cells"),
            PanelKind::Table => (Self::Table, "Table"),
            PanelKind::Band(..) => (Self::Band, "Header"),
            PanelKind::Contents => (Self::Contents, "Table of contents"),
            PanelKind::Picture => (Self::Picture, "Picture"),
            PanelKind::Code => (Self::Code, "Code"),
            PanelKind::Note(_) => (Self::Note, "Footnote"),
        }
    }
}

/// Who walks the page, and on what.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    Editor,
    Reader,
    Phone,
}

/// Write one paragraph, then the block `kind` stands in. That block is a table
/// for a kind with none of its own.
fn fill(state: &mut ProseState, kind: Kind) {
    append(state, BlockInit::Paragraph, "one two three");
    let after_id = state.root_blocks().last().copied();
    match kind {
        Kind::Code => {
            append(state, BlockInit::CodeBlock { lang: None }, "let a = 1;");
        }
        Kind::Contents => {
            let _ = state.handle_command(ProseCommand::InsertToc {
                parent_id: None,
                after_id,
                max_level: HeadingLevel::H3,
                numbered: TocNumbering::Plain,
            });
            let level = HeadingLevel::H1;
            append(state, BlockInit::Heading { level }, "head");
        }
        Kind::Picture => {
            let _ = state.insert_picture(
                None,
                after_id,
                &Validated::parse("a".repeat(64)).unwrap(),
                &Validated::default(),
                Size::new(Px::new(200.0), Px::new(100.0)),
            );
        }
        _ => {
            let _ = state.handle_command(ProseCommand::InsertTable {
                parent_id: None,
                after_id,
                rows: Len::new(2),
                cols: Len::new(2),
            });
        }
    }
}

/// A page of one paragraph and one block, with `kind` selected.
async fn open(kind: Kind, state: State) -> Page {
    super::walk::forget();
    let mut page = Page::of(|state| fill(state, kind)).await;
    page.press_key("ArrowDown", NONE).await;
    match kind {
        Kind::Page => page.choose_in_palette("Page setup").await,
        Kind::Caret => {}
        Kind::Text => shift_right(&mut page, 3).await,
        Kind::CaretInCell => {
            page.press_key("ArrowDown", NONE).await;
            write(&mut page, "cell").await;
        }
        Kind::Cells => {
            page.press_key("ArrowDown", NONE).await;
            shift_right(&mut page, 2).await;
        }
        Kind::Table => {
            page.press_key("ArrowDown", NONE).await;
            page.choose_in_menu("Select table").await;
        }
        Kind::Band => {
            page.choose_in_palette("Header").await;
            write(&mut page, "head").await;
        }
        Kind::Code => page.press_key("ArrowDown", NONE).await,
        Kind::Contents => {
            // The view lists the headings at a pause.
            calm(&mut page).await;
            page.press_key("ArrowDown", NONE).await;
        }
        Kind::Picture => {
            let above = page.point_of(page.state.root_blocks()[1], 3);
            let at = Point::new(above.x, above.y + Px::new(60.0));
            page.press_at(at, PointerButton::Primary).await;
        }
        Kind::Note => {
            page.choose_in_palette("Footnote").await;
            write(&mut page, "why").await;
        }
    }
    if state == State::Reader {
        page.give_role(Role::Viewer).await;
    }
    page.settle().await;
    // The keyboard is up, as after a press in the text.
    let _ = super::page::el(".ambre-input").focus();
    page
}

/// Write `text`, and leave the caret before its last character.
async fn write(page: &mut Page, text: &str) {
    page.write(text).await;
    page.press_key("ArrowLeft", NONE).await;
}

async fn shift_right(page: &mut Page, times: usize) {
    for _ in 0..times {
        page.press_key("ArrowRight", SHIFT).await;
    }
}

type Known = Gap<(State, Kind)>;

const MARKS: &str = "no code keeps a mark for the text typed next at a caret. The owner ruled on \
                     2026-12-26 that the next letters take it.";
/// The controls that do nothing and must not. The list only shrinks.
const GAPS: &[Known] = &[
    Known {
        cause: MARKS,
        at: |(state, kind)| state != State::Reader && takes_no_mark(kind),
        controls: &[
            "chord Ctrl+B",
            "chord Ctrl+I",
            "chord Ctrl+U",
            "chord Ctrl+Shift+X",
            "chord Ctrl+E",
            "ambre-palette-row \"Bold\"",
            "ambre-palette-row \"Italic\"",
            "ambre-palette-row \"Underline\"",
            "ambre-palette-row \"Strikethrough\"",
            "ambre-palette-row \"Inline code\"",
            "ambre-palette-row \"Superscript\"",
            "ambre-palette-row \"Subscript\"",
        ],
    },
    Known {
        cause: MARKS,
        at: |(state, kind)| state != State::Reader && takes_no_mark(kind),
        controls: &[
            "ambre-icon-button \"Bold\"",
            "ambre-icon-button \"Italic\"",
            "ambre-icon-button \"Underline\"",
            "ambre-icon-button \"Strikethrough\"",
            "ambre-icon-button \"Inline code\"",
            "ambre-icon-button \"Superscript\"",
            "ambre-icon-button \"Subscript\"",
        ],
    },
    Known {
        cause: MARKS,
        at: |(state, kind)| state == State::Phone && on_text_bar(kind),
        controls: &["ambre-action-icon \"Bold\"", "ambre-action-icon \"Italic\""],
    },
    Known {
        cause: MARKS,
        at: |(state, kind)| state == State::Phone && on_text_bar(kind) && kind != Kind::Note,
        controls: &["ambre-action-icon \"Underline\""],
    },
    Known {
        cause: "empty cells hold no text to mark, and no code keeps a mark for it.",
        at: |(state, kind)| state != State::Reader && kind == Kind::Cells,
        controls: &[
            "chord Ctrl+B",
            "chord Ctrl+I",
            "chord Ctrl+U",
            "chord Ctrl+Shift+X",
            "chord Ctrl+E",
            "ambre-palette-row \"Bold\"",
            "ambre-palette-row \"Italic\"",
            "ambre-palette-row \"Underline\"",
            "ambre-palette-row \"Strikethrough\"",
            "ambre-palette-row \"Inline code\"",
            "ambre-palette-row \"Superscript\"",
            "ambre-palette-row \"Subscript\"",
            "ambre-icon-button \"Bold\"",
            "ambre-icon-button \"Italic\"",
            "ambre-icon-button \"Underline\"",
            "ambre-icon-button \"Strikethrough\"",
            "ambre-icon-button \"Inline code\"",
            "ambre-icon-button \"Superscript\"",
            "ambre-icon-button \"Subscript\"",
        ],
    },
    Known {
        cause: "the built-in style of a paragraph is not deleted, and a paragraph that sets \
                nothing gives its style nothing. No word says so.",
        at: |(state, kind)| state != State::Reader && kind == Kind::Page,
        controls: &[
            "ambre-palette-row \"Delete style\"",
            "ambre-palette-row \"Update style to match selection\"",
        ],
    },
];

/// The controls whose press rightly changes nothing: the page already stands
/// where they lead, or a rule says so. A press in another walk proves each
/// one, save the menu key of a reader.
const STANDS: &[Known] = &[
    Known {
        cause: "a chord with nothing to redo stays silent, as in other editors. Over a picture \
                it gives the text the caret back.",
        at: |(state, kind)| state != State::Reader && kind != Kind::Picture,
        controls: &["chord Ctrl+Shift+Z", "chord Ctrl+Y"],
    },
    Known {
        cause: "a chord with nothing to undo stays silent, as in other editors.",
        at: |(state, kind)| state != State::Reader && !has_written(kind) && kind != Kind::Picture,
        controls: &["chord Ctrl+Z"],
    },
    Known {
        cause: "the text selected carries no format to clear.",
        at: |(state, kind)| state != State::Reader && matches!(kind, Kind::Text | Kind::Cells),
        controls: &["ambre-palette-row \"Clear formatting\""],
    },
    Known {
        cause: "the text selected carries no format to clear.",
        at: |(state, kind)| state != State::Reader && kind == Kind::Text,
        controls: &[
            "ambre-action-text \"Clear formatting\"",
            "ambre-ctx-item \"Clear formatting\"",
        ],
    },
    Known {
        cause: "a menu left with no row does not open for a reader (`CHROME-697`).",
        at: |(state, kind)| {
            state == State::Reader
                && !matches!(kind, Kind::Text | Kind::Cells | Kind::Note | Kind::Picture)
        },
        controls: &["chord Menu"],
    },
    Known {
        cause: "the whole table is selected, and it is the row, the column and the table.",
        at: |(state, kind)| state != State::Reader && kind == Kind::Table,
        controls: &[
            "ambre-action-text \"Select row\"",
            "ambre-action-text \"Select column\"",
            "ambre-action-text \"Select table\"",
            "ambre-ctx-item \"Select row\"",
            "ambre-ctx-item \"Select column\"",
            "ambre-ctx-item \"Select table\"",
            "ambre-palette-row \"Select row\"",
            "ambre-palette-row \"Select column\"",
            "ambre-palette-row \"Select table\"",
        ],
    },
    Known {
        cause: "the picture stands on the left already.",
        at: |(state, kind)| state != State::Reader && kind == Kind::Picture,
        controls: &["chord Ctrl+Shift+L", "ambre-palette-row \"Align left\""],
    },
    Known {
        cause: "the panel is open already.",
        at: |(_, kind)| kind == Kind::Page,
        controls: &["ambre-palette-row \"Show the panel\""],
    },
    Known {
        cause: "the panel shows the page already.",
        at: |(state, kind)| state != State::Reader && kind == Kind::Page,
        controls: &["ambre-palette-row \"Page setup...\""],
    },
    Known {
        cause: "the panel shows the page already. A phone shows no menu bar.",
        at: |(state, kind)| state == State::Editor && kind == Kind::Page,
        controls: &["ambre-menu-item \"Page setup...\""],
    },
    Known {
        cause: "the panel covers the page of a phone, and the keyboard is down.",
        at: |(state, kind)| state == State::Phone && kind == Kind::Page,
        controls: &[
            "ambre-doc-props \"Document properties\"",
            "ambre-action-icon \"Hide the keyboard\"",
        ],
    },
];

/// Whether the user wrote before the walk started, so an undo has a step.
fn has_written(kind: Kind) -> bool {
    matches!(kind, Kind::CaretInCell | Kind::Band | Kind::Note)
}

/// Whether the caret stands in a text with none of it selected.
fn takes_no_mark(kind: Kind) -> bool {
    !matches!(
        kind,
        Kind::Text | Kind::Cells | Kind::Picture | Kind::Contents
    )
}

/// Whether the text bar of a phone shows with nothing selected.
fn on_text_bar(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Page | Kind::Caret | Kind::CaretInCell | Kind::Code | Kind::Note
    )
}

/// Walk the page of `state` with the selection `panel` names.
async fn walk_prose(state: State, kind: Kind) {
    let panel = PanelKind::ALL.into_iter().map(Kind::of);
    let (_, head) = panel.into_iter().find(|(of, _)| *of == kind).unwrap();
    let width = match state {
        State::Editor | State::Reader => Width::Desktop,
        State::Phone => Width::Phone,
    };
    let _styled = Styled::whole(width).await;
    let visit = Visit {
        width,
        reads: state == State::Reader,
        common: kind == Kind::Caret,
        head: (state == State::Editor).then_some(head),
    };
    let report = Box::pin(walk(
        async || Box::pin(open(kind, state)).await,
        &chords(COMMANDS),
        visit,
    ))
    .await;
    settle(&report, (state, kind), &[GAPS, STANDS]);
    super::look::settle_look("prose", width, &report);
}

/// Declare the walks of the night, each a test of its own.
macro_rules! walks {
    ($($name:ident: $state:ident, $kind:ident;)+) => { $(
        #[wasm_bindgen_test]
        #[ignore = "a walk of 20 to 120 s, run by `just walk`"]
        async fn $name() {
            Box::pin(super::walk_prose(super::State::$state, super::Kind::$kind)).await;
        }
    )+ };
}

/// The walks that run with each branch.
mod each_branch {
    use super::{Kind, State, walk_prose, wasm_bindgen_test};

    /// `CHROME-726`, `CHROME-022`: with a caret, each control an editor meets
    /// has a name, and its press does something or is a known gap.
    #[wasm_bindgen_test]
    #[ignore = "a walk of 60 s, run by `just walk-branch`"]
    async fn editor_with_a_caret() {
        Box::pin(walk_prose(State::Editor, Kind::Caret)).await;
    }

    /// `CHROME-726`, `CHROME-022`, `CHROME-696`: the same for a reader, whom
    /// the page refuses no control it shows.
    #[wasm_bindgen_test]
    #[ignore = "a walk of 20 s, run by `just walk-branch`"]
    async fn reader_with_a_caret() {
        Box::pin(walk_prose(State::Reader, Kind::Caret)).await;
    }
}

/// The walks that run each night.
mod each_night {
    use super::wasm_bindgen_test;

    walks! {
        editor_with_a_text: Editor, Text;
        editor_with_a_caret_in_a_cell: Editor, CaretInCell;
        editor_with_cells: Editor, Cells;
        editor_with_a_table: Editor, Table;
        editor_with_a_header: Editor, Band;
        editor_with_contents: Editor, Contents;
        editor_with_a_picture: Editor, Picture;
        editor_with_code: Editor, Code;
        editor_with_a_note: Editor, Note;
        editor_with_the_page: Editor, Page;
        reader_with_a_text: Reader, Text;
        reader_with_a_caret_in_a_cell: Reader, CaretInCell;
        reader_with_cells: Reader, Cells;
        reader_with_a_table: Reader, Table;
        reader_with_a_header: Reader, Band;
        reader_with_contents: Reader, Contents;
        reader_with_a_picture: Reader, Picture;
        reader_with_code: Reader, Code;
        reader_with_a_note: Reader, Note;
        reader_with_the_page: Reader, Page;
        phone_with_a_caret: Phone, Caret;
        phone_with_a_text: Phone, Text;
        phone_with_a_caret_in_a_cell: Phone, CaretInCell;
        phone_with_cells: Phone, Cells;
        phone_with_a_table: Phone, Table;
        phone_with_a_header: Phone, Band;
        phone_with_contents: Phone, Contents;
        phone_with_a_picture: Phone, Picture;
        phone_with_code: Phone, Code;
        phone_with_a_note: Phone, Note;
        phone_with_the_page: Phone, Page;
    }
}
