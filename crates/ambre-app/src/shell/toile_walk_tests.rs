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
    }
    page.settle().await;
    let _ = super::page::el(".ambre-input").focus();
    page
}

type Known = Gap<(State, Kind)>;

/// The controls that do nothing and must not. The list only shrinks.
const GAPS: &[Known] = &[];

/// The controls whose press rightly changes nothing: the page already stands
/// where they lead, or a rule says so.
const STANDS: &[Known] = &[];

/// Walk the page of `state` with `kind` selected.
async fn walk_toile(state: State, kind: Kind) {
    let _styled = Styled::of(match state {
        State::Editor | State::Reader => Width::Desktop,
        State::Phone => Width::Phone,
    });
    let visit = Visit {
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
