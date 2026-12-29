//! The walk over every control of a board, for each state of the user and
//! each kind of selection.

use super::toile_page::{Page, middle};
use super::walk::{Gap, Styled, Visit, Walked, Width, chords, settle, walk};
use ambre_bus::Role;
use ambre_chrome::commands::ModifierKeys;
use ambre_toile::message::{ElementKind, InitContent, MediaRef, ToileCommand};
use ambre_toile::ui::commands::COMMANDS;
use ambre_toile::ui::panel::PanelKind;
use leptos::prelude::*;
use wasm_bindgen_test::wasm_bindgen_test;

/// Whether `command` is one the view sends to draw the page or to follow the
/// selection, and no user asked for.
fn follows(command: &ToileCommand) -> bool {
    matches!(
        command,
        ToileCommand::SetViewport(_)
            | ToileCommand::RequestMedia { .. }
            | ToileCommand::Presence { .. }
            | ToileCommand::RequestSelectionStats { .. }
            | ToileCommand::RequestSelectionData { .. }
    )
}

impl Walked for Page {
    async fn settle(&mut self) {
        Page::settle(self).await;
    }

    fn sent(&self) -> usize {
        let acts = self.sent.iter().filter(|command| !follows(command));
        acts.count() + self.others - self.idle
    }

    fn writes(&self) -> usize {
        self.sent.iter().filter(|c| c.is_mutating()).count()
    }

    fn canvas(&self) -> String {
        format!(
            "{:?} {:?} {}",
            self.toile.active_tool.get_untracked(),
            self.toile.zoom.get_untracked(),
            self.drawn()
        )
    }
}

impl Page {
    /// What the selection is, as the panel reads it.
    fn selected(&self) -> PanelKind {
        self.toile
            .style_model
            .with_untracked(|model| PanelKind::of(model.as_ref()))
    }
}

/// What is selected when a walk starts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    /// Nothing.
    Board,
    Shape,
    Several,
    Group,
    Locked,
    Arrow,
    Frame,
    Note,
    Picture,
    /// The text of a shape, open under the caret.
    Edit,
}

/// Who walks the page, and on what.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    Editor,
    Reader,
    Phone,
}

/// The corner of an element put on the board below the rectangles.
const LONE: (f64, f64) = (-100.0, 100.0);
/// The size of that element.
const SIDE: (f64, f64) = (100.0, 100.0);

/// A page of three rectangles, with `kind` selected.
async fn open(kind: Kind, state: State) -> Page {
    super::walk::forget();
    let mut page = Page::open().await;
    let shown = match kind {
        Kind::Board => PanelKind::Board,
        Kind::Shape | Kind::Edit => {
            page.select_shapes(&[1]).await;
            PanelKind::Placed
        }
        Kind::Several => {
            page.select_shapes(&[0, 1]).await;
            PanelKind::Several
        }
        Kind::Group => {
            page.select_shapes(&[0, 1]).await;
            page.press_key("g", ModifierKeys::PRIMARY).await;
            PanelKind::Shape
        }
        Kind::Locked => {
            page.select_shapes(&[1]).await;
            page.choose_in_palette("Lock").await;
            PanelKind::Shape
        }
        Kind::Arrow => {
            page.put_arrow().await;
            page.press_board((-125.0, 0.0)).await;
            PanelKind::Connector
        }
        Kind::Frame => {
            page.put_frame((-100.0, 100.0), (200.0, 120.0)).await;
            page.press_board((-100.0, 160.0)).await;
            PanelKind::Placed
        }
        Kind::Note => {
            page.put(ElementKind::Sticky, InitContent::None, LONE, SIDE)
                .await;
            page.press_board((-50.0, 150.0)).await;
            PanelKind::Placed
        }
        Kind::Picture => {
            let stored = ambre_core::Validated::<ambre_core::ContentHash>::parse("a".repeat(64))
                .expect("a content address");
            let content = InitContent::Image(MediaRef::Stored(stored));
            page.put(ElementKind::Image, content, LONE, SIDE).await;
            page.press_board((-50.0, 150.0)).await;
            PanelKind::Placed
        }
    };
    assert_eq!(page.selected(), shown, "{kind:?}");
    if state == State::Reader {
        page.give_role(Role::Viewer).await;
    }
    if kind == Kind::Edit {
        page.double_press(middle(1)).await;
        assert_eq!(page.selected(), PanelKind::Text);
        // An empty text draws no caret, so nothing would show a key at work.
        page.type_in(".ambre-input", "one two").await;
        page.press_key("Home", ModifierKeys::NONE).await;
    }
    page.settle().await;
    let _ = super::page::el(".ambre-input").focus();
    page
}

type Known = Gap<(State, Kind)>;

/// Whether what is selected takes no text: the board draws none of its own.
const fn textless(kind: Kind) -> bool {
    matches!(kind, Kind::Group | Kind::Frame | Kind::Picture)
}

/// Whether what is selected was put last, so it stands in front of the rest.
const fn in_front(kind: Kind) -> bool {
    matches!(kind, Kind::Arrow | Kind::Frame | Kind::Note | Kind::Picture)
}

/// The controls that do nothing and must not. The list only shrinks.
const GAPS: &[Known] = &[
    Gap {
        cause: "no row says which of the three modes is on",
        at: |_| true,
        controls: &[
            "ambre-palette-row \"Pointer: automatic\"",
            "ambre-palette-row \"Pointer: mouse (wheel zooms)\"",
            "ambre-palette-row \"Pointer: trackpad (wheel pans)\"",
        ],
    },
    Gap {
        cause: "the marks of a text show enabled on what takes no text",
        at: |(state, kind)| {
            state != State::Reader && (textless(kind) || matches!(kind, Kind::Locked))
        },
        controls: &[
            "ambre-icon-button \"Bold\"",
            "ambre-icon-button \"Italic\"",
            "ambre-icon-button \"Strikethrough\"",
            "ambre-icon-button \"Underline\"",
        ],
    },
    Gap {
        cause: "a list needs a paragraph, and an empty text holds none",
        at: |(state, kind)| {
            state != State::Reader
                && matches!(
                    kind,
                    Kind::Shape | Kind::Several | Kind::Locked | Kind::Note
                )
        },
        controls: &[
            "ambre-icon-button \"Bulleted list\"",
            "ambre-icon-button \"Numbered list\"",
        ],
    },
    Gap {
        cause: "a locked shape refuses the edit that its panel offers",
        at: |(state, kind)| state != State::Reader && kind == Kind::Locked,
        controls: &[
            "ambre-icon-button \"Align bottom\"",
            "ambre-icon-button \"Align left\"",
            "ambre-icon-button \"Align right\"",
            "ambre-icon-button \"Align top\"",
            "ambre-icon-button \"Justify\"",
            "ambre-swatch \"Apricot\"",
            "chord Ctrl+Shift+L",
            "chord Ctrl+[",
            "chord Ctrl+]",
            "chord Ctrl+Shift+[",
            "chord Ctrl+Shift+]",
        ],
    },
    Gap {
        cause: "a locked shape refuses the edit that its panel offers",
        at: |at| at == (State::Phone, Kind::Locked),
        controls: &["ambre-quick-entry \"Bring to front\""],
    },
    Gap {
        cause: "a reader is offered the order of the slides",
        at: |(state, _)| state == State::Reader,
        controls: &["refused: ambre-menu-item \"Slide order\""],
    },
    Gap {
        cause: "the menu here holds no command a reader runs, so no menu opens",
        at: |(state, kind)| state == State::Reader && matches!(kind, Kind::Arrow | Kind::Board),
        controls: &["chord Menu"],
    },
];

/// The controls whose press rightly changes nothing: the page already stands
/// where they lead, or a rule says so.
const STANDS: &[Known] = &[
    Gap {
        cause: "nothing is undone yet, so a chord finds nothing to redo",
        at: |(state, kind)| state != State::Reader && kind != Kind::Edit,
        controls: &["chord Ctrl+Y", "chord Ctrl+Shift+Z"],
    },
    Gap {
        cause: "the board is at 100 % already",
        at: |(_, kind)| kind != Kind::Edit,
        controls: &["chord Ctrl+0"],
    },
    Gap {
        cause: "the tool in hand is Select already",
        at: |(state, _)| state != State::Phone,
        controls: &["ambre-icon-button \"Select\""],
    },
    // On a shape or a note the letter opens the text.
    Gap {
        cause: "the tool in hand is Select already",
        at: |(_, kind)| !matches!(kind, Kind::Shape | Kind::Note | Kind::Edit),
        controls: &["chord V"],
    },
    Gap {
        cause: "the selection holds no group to take apart",
        at: |(state, kind)| match state {
            State::Reader => matches!(kind, Kind::Board | Kind::Arrow),
            State::Editor | State::Phone => !matches!(kind, Kind::Group | Kind::Edit),
        },
        controls: &["chord Ctrl+Shift+G"],
    },
    Gap {
        cause: "a group takes two elements, and the selection holds one",
        at: |(state, kind)| {
            state != State::Reader
                && !matches!(kind, Kind::Board | Kind::Several | Kind::Arrow | Kind::Edit)
        },
        controls: &["chord Ctrl+G"],
    },
    Gap {
        cause: "nothing is selected",
        at: |(_, kind)| kind == Kind::Board,
        controls: &["chord Del", "chord Shift+Del"],
    },
    Gap {
        cause: "the element is in front already (`TOILE-127`)",
        at: |(state, kind)| state != State::Reader && in_front(kind),
        controls: &[
            "ambre-action-icon \"Bring to front\"",
            "ambre-ctx-item \"Bring to front\"",
            "ambre-palette-row \"Bring forward\"",
            "ambre-palette-row \"Bring to front\"",
            "chord Ctrl+]",
            "chord Ctrl+Shift+]",
        ],
    },
    Gap {
        cause: "the element is in front already (`TOILE-127`)",
        at: |(state, kind)| state != State::Reader && in_front(kind) && kind != Kind::Arrow,
        controls: &["ambre-action-icon \"Bring forward\""],
    },
    Gap {
        cause: "the element is in front already (`TOILE-127`)",
        at: |(state, kind)| state == State::Editor && in_front(kind),
        controls: &["ambre-icon-button \"Bring to front\""],
    },
    Gap {
        cause: "the element is in front already (`TOILE-127`)",
        at: |(state, kind)| state == State::Phone && in_front(kind) && kind != Kind::Arrow,
        controls: &["ambre-quick-entry \"Bring to front\""],
    },
    Gap {
        cause: "the group is at the back already (`TOILE-127`)",
        at: |(state, kind)| state != State::Reader && kind == Kind::Group,
        controls: &[
            "ambre-action-icon \"Send backward\"",
            "ambre-action-icon \"Send to back\"",
            "ambre-ctx-item \"Send to back\"",
            "ambre-palette-row \"Send backward\"",
            "ambre-palette-row \"Send to back\"",
            "chord Ctrl+[",
            "chord Ctrl+Shift+[",
        ],
    },
    Gap {
        cause: "the arrow is straight already",
        at: |(state, kind)| state != State::Reader && kind == Kind::Arrow,
        controls: &[
            "ambre-action-icon \"Straight line\"",
            "ambre-ctx-item \"Straight line\"",
        ],
    },
    Gap {
        cause: "the arrow is straight already",
        at: |at| at == (State::Editor, Kind::Arrow),
        controls: &["ambre-icon-button \"Straight line\""],
    },
    Gap {
        cause: "the board has its default colour, and its slides their order",
        at: |(state, kind)| state != State::Reader && kind == Kind::Board,
        controls: &[
            "ambre-swatch \"Default\"",
            "toile-slides-by-position \"Order by position\"",
        ],
    },
];

/// Walk the page of `state` with `kind` selected.
async fn walk_toile(state: State, kind: Kind) {
    let width = match state {
        State::Editor | State::Reader => Width::Desktop,
        State::Phone => Width::Phone,
    };
    let _styled = Styled::whole(width).await;
    let visit = Visit {
        width,
        reads: state == State::Reader,
        common: kind == Kind::Shape,
        head: None,
    };
    let report = Box::pin(walk(
        async || Box::pin(open(kind, state)).await,
        &chords(COMMANDS),
        visit,
    ))
    .await;
    settle(&report, (state, kind), &[GAPS, STANDS]);
    super::look::settle_look("toile", width, &report);
}

/// Declare the walks of the night, each a test of its own.
macro_rules! walks {
    ($($name:ident: $state:ident, $kind:ident;)+) => { $(
        #[wasm_bindgen_test]
        #[ignore = "a walk of 20 to 120 s, run by `just walk`"]
        async fn $name() {
            Box::pin(super::walk_toile(super::State::$state, super::Kind::$kind)).await;
        }
    )+ };
}

/// The walks that run each night.
mod each_night {
    use super::wasm_bindgen_test;

    walks! {
        editor_with_an_empty_selection: Editor, Board;
        editor_with_a_shape: Editor, Shape;
        editor_with_two_shapes: Editor, Several;
        editor_with_a_group: Editor, Group;
        editor_with_a_locked_shape: Editor, Locked;
        editor_with_an_arrow: Editor, Arrow;
        editor_with_a_frame: Editor, Frame;
        editor_with_a_note: Editor, Note;
        editor_with_a_picture: Editor, Picture;
        editor_with_an_open_text: Editor, Edit;
        reader_with_an_empty_selection: Reader, Board;
        reader_with_a_shape: Reader, Shape;
        reader_with_two_shapes: Reader, Several;
        reader_with_a_group: Reader, Group;
        reader_with_a_locked_shape: Reader, Locked;
        reader_with_an_arrow: Reader, Arrow;
        reader_with_a_frame: Reader, Frame;
        reader_with_a_note: Reader, Note;
        reader_with_a_picture: Reader, Picture;
        phone_with_an_empty_selection: Phone, Board;
        phone_with_a_shape: Phone, Shape;
        phone_with_two_shapes: Phone, Several;
        phone_with_a_group: Phone, Group;
        phone_with_a_locked_shape: Phone, Locked;
        phone_with_an_arrow: Phone, Arrow;
        phone_with_a_frame: Phone, Frame;
        phone_with_a_note: Phone, Note;
        phone_with_a_picture: Phone, Picture;
        phone_with_an_open_text: Phone, Edit;
    }
}
