//! The box of a checklist item, pressed as a host presses it.

use ambre_commands::{KeyState, ModifierFold as _, ModifierKeys};
use ambre_core::Flag as _;
use ambre_core::index::Pos;
use ambre_core::{Instant, PageLoad, Point, Px, View};

use super::*;
use crate::logic::ProseState;
use crate::message::{BlockInit, DocChar, ListMarker};
use crate::ui::input::ProseInput;
use crate::ui::tests::append;

/// Two paragraphs around the items of `styles`, laid out and in view.
struct Rig {
    logic: ProseState,
    ui: ProseUiState,
    items: Vec<BlockId>,
}

impl Rig {
    fn new(styles: &[ListStyle]) -> Self {
        let mut logic =
            ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
        logic.load_faces(&crate::logic::layout::fonts::shipped_faces());
        append(&mut logic, BlockInit::Paragraph, "above");
        for (n, style) in styles.iter().enumerate() {
            let init = BlockInit::ListItem { style: *style };
            append(&mut logic, init, &format!("item {n}"));
        }
        append(&mut logic, BlockInit::Paragraph, "below");
        let items = logic.root_blocks()[2..2 + styles.len()].to_vec();
        let mut ui = ProseUiState::default();
        ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
        let mut rig = Self { logic, ui, items };
        rig.lay();
        rig
    }

    fn lay(&mut self) {
        if let Some(event) = self.logic.layout_event() {
            self.ui.apply_event(&event);
        }
    }

    /// The point `left` pixels before the text of `block`, half way down its
    /// first line.
    fn before(&self, block: BlockId, left: f32) -> Point<Px<View>> {
        let line = self
            .ui
            .run_of(block)
            .expect("the block is laid out")
            .caret_box(Pos::<RunChar>::ZERO);
        let middle = Px::<Doc>::new((line.y0 + line.y1) as f32 / 2.0);
        let text = self
            .ui
            .run_to_screen(block, Point::new(Px::<Doc>::ZERO, middle))
            .expect("the block is on the canvas");
        Point::new(text.x - Px::<View>::new(left), text.y)
    }

    /// Press, take the commands in, and answer them.
    fn press(&mut self, at: Point<Px<View>>, shift: bool) -> Vec<ProseCommand> {
        self.input(&ProseInput::Press {
            at,
            mods: ModifierKeys::NONE.shift_if(KeyState::from_bool(shift)),
            now: Instant::<PageLoad>::new(0.0),
        })
    }

    fn input(&mut self, input: &ProseInput) -> Vec<ProseCommand> {
        let mut sent = Vec::new();
        let _ = self.ui.handle_input(input, &mut |command| {
            sent.push(command);
            SendResult::Sent
        });
        for command in &sent {
            for event in &self.logic.handle_view_command(command.clone()).display {
                self.ui.apply_event(event);
            }
        }
        self.lay();
        sent
    }

    fn style(&self, block: BlockId) -> Option<ListStyle> {
        self.logic.list_style_of(&block)
    }
}

const OPEN: ListStyle = ListStyle::Todo(TodoMark::Open);
const DONE: ListStyle = ListStyle::Todo(TodoMark::Done);

/// `PROSE-UI-570`, `PROSE-UI-574`: a press on the box ticks the item and a second one clears
/// it. The caret stays where it was, the other item keeps its state, and one
/// undo takes one press back.
#[test]
fn a_press_on_the_box_ticks_and_clears_its_item() {
    let mut rig = Rig::new(&[OPEN, OPEN]);
    let (first, second) = (rig.items[0], rig.items[1]);
    rig.ui.set_caret((second, Pos::<DocChar>::new(3)));
    let caret = rig.ui.cursor;
    let at = rig.before(first, 20.0);
    rig.press(at, false);
    assert_eq!(
        (rig.style(first), rig.style(second)),
        (Some(DONE), Some(OPEN))
    );
    assert_eq!(rig.ui.cursor, caret, "a press on a box moves no caret");
    rig.press(at, false);
    assert_eq!(rig.style(first), Some(OPEN));
    rig.logic.handle_command(ProseCommand::Undo);
    assert_eq!(rig.style(first), Some(DONE), "one undo, one press");
}

/// `PROSE-UI-570`: two presses faster than the answer to the first tick the
/// item, then clear it.
#[test]
fn two_presses_before_an_answer_tick_the_item_and_clear_it() {
    let mut rig = Rig::new(&[OPEN]);
    let item = rig.items[0];
    let press = ProseInput::Press {
        at: rig.before(item, 20.0),
        mods: ModifierKeys::NONE,
        now: Instant::<PageLoad>::new(0.0),
    };
    let mut sent = std::collections::VecDeque::new();
    for _ in 0..2 {
        let _ = rig.ui.handle_input(&press, &mut |command| {
            sent.push_back(command);
            SendResult::Sent
        });
    }
    let mut seen = Vec::new();
    while let Some(command) = sent.pop_front() {
        for event in &rig.logic.handle_view_command(command).display {
            rig.ui.apply_event(event);
        }
        rig.lay();
        if seen.last() != Some(&rig.style(item)) {
            seen.push(rig.style(item));
        }
        let _ = rig.ui.replay(&mut |command| {
            sent.push_back(command);
            SendResult::Sent
        });
    }
    assert_eq!(seen, [Some(DONE), Some(OPEN)]);
}

/// `PROSE-UI-571`: a finger that lands beside the box still ticks it, over
/// 44 pixels. The text, the paragraph above and the margin past the area
/// place a caret.
#[test]
fn the_area_of_the_box_fits_a_finger_and_takes_no_other_press() {
    let mut rig = Rig::new(&[OPEN]);
    let item = rig.items[0];
    let above = rig.logic.root_blocks()[1];
    for left in [1.0, 43.0] {
        let before = rig.style(item);
        let at = rig.before(item, left);
        rig.input(&ProseInput::Tap {
            at,
            now: Instant::<PageLoad>::new(0.0),
        });
        assert_ne!(rig.style(item), before, "{left} pixels before the text");
    }
    let state = rig.style(item);
    let elsewhere = [
        (rig.before(item, -4.0), item),
        (rig.before(item, 60.0), item),
        (rig.before(above, -4.0), above),
    ];
    for (at, block) in elsewhere {
        assert_eq!(rig.press(at, false), Vec::new());
        assert_eq!(rig.style(item), state);
        assert_eq!(rig.ui.cursor.map(|c| c.block_id), Some(block));
    }
    // Shift with a press extends the selection, on a box too.
    let at = rig.before(item, 20.0);
    rig.press(at, true);
    assert_eq!(rig.style(item), state);
}

/// `PROSE-UI-570`: a bullet drawn as a box is a bullet, and a press beside it
/// writes nothing.
#[test]
fn a_bullet_that_looks_like_a_box_is_not_ticked() {
    let mut rig = Rig::new(&[ListStyle::Bullet]);
    let item = rig.items[0];
    let mut style = rig.logic.paragraph_style_of(&item);
    style.list_marker = Some(ListMarker {
        before: Some('\u{2610}'),
        after: None,
    });
    rig.logic.handle_command(ProseCommand::SetParagraphStyle {
        block_id: item,
        style,
    });
    rig.lay();
    let (drawn, _) = &rig.ui.shaped.markers[&tree_id(item)];
    assert_eq!(drawn, "\u{2610}");
    let at = rig.before(item, 20.0);
    assert_eq!(rig.press(at, false), Vec::new());
    assert_eq!(rig.style(item), Some(ListStyle::Bullet));
}
