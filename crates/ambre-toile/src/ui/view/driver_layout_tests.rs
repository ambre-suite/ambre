//! A frame that lays out its content, from the press or the key to the board.

use super::*;
use crate::logic::InitContent;
use crate::message::{Direction, LayoutEdit, Sizing};
use crate::ui::panel::PanelEdit;

/// A laid-out frame at the origin, 400 by 200, and three cards of 60 in it.
struct Laid {
    wired: Wired,
    frame: Id<Element>,
    cards: [Id<Element>; 3],
}

impl Laid {
    /// The frame leaves each card where it is put, 40 lower than a row would.
    fn free() -> Self {
        let mut wired = Wired::selecting(0);
        let all = wired.elements().into_iter().map(|e| e.id).collect();
        wired
            .state
            .handle_command(ToileCommand::DeleteElements { ids: all });
        let mut create = |kind, at: (f64, f64), size: (f64, f64)| {
            let out = wired.state.handle_command(ToileCommand::CreateElement {
                kind,
                at: at.into(),
                size: size.into(),
                content: InitContent::None,
                fill: None,
                correlate: None,
            });
            out.display
                .into_iter()
                .find_map(|e| match e {
                    ToileEvent::ElementCreated { id, .. } => Some(id),
                    _ => None,
                })
                .expect("the board creates it")
        };
        let frame = create(ElementKind::Frame, (0.0, 0.0), (400.0, 200.0));
        let rect = ElementKind::Shape(ShapeKind::Rect);
        let cards = [20.0, 120.0, 220.0].map(|x| create(rect, (x, 56.0), (60.0, 60.0)));
        wired.rig.view.queue_viewport();
        wired.settle();
        let mut laid = Self {
            wired,
            frame: frame.clone(),
            cards,
        };
        laid.select(&frame);
        laid
    }

    fn ruled() -> Self {
        let mut laid = Self::free();
        laid.edit(LayoutEdit::Direction(Some(Direction::Horizontal)));
        laid
    }

    fn select(&mut self, id: &Id<Element>) {
        self.wired.rig.view.selection = vec![id.clone()];
        self.wired.settle();
    }

    /// One press in the Layout section.
    fn edit(&mut self, edit: LayoutEdit) {
        let write = PanelEdit::Layout(self.frame.clone(), edit);
        self.wired.rig.view.apply_panel_edit(write);
        self.wired.settle();
    }

    fn at(&self, id: &Id<Element>) -> Rect {
        let all = self.wired.elements();
        all.iter()
            .find(|e| e.id == *id)
            .expect("the board shows it")
            .bounds
    }

    fn lefts(&self) -> [f64; 3] {
        self.cards.each_ref().map(|id| self.at(id).x0)
    }

    /// Hold `card` by its middle and move it there, without the release.
    fn drag(&mut self, card: usize, to: (f64, f64)) -> (f64, f64) {
        let from = self.at(&self.cards[card]).center();
        let rig = &mut self.wired.rig;
        let from = rig.screen(from.x, from.y);
        rig.press(from);
        let to = rig.screen(to.0, to.1);
        rig.input(InputEvent::PointerMove {
            at: pointer(to.0, to.1),
        });
        to
    }

    fn drop(&mut self, card: usize, to: (f64, f64)) {
        let at = self.drag(card, to);
        self.wired.rig.release(at);
        self.wired.settle();
    }

    fn bars(&self) -> Vec<kurbo::Line> {
        match &self.wired.rig.view.preview {
            Some(Preview::Frames { bars, .. }) => bars.clone(),
            _ => Vec::new(),
        }
    }
}

const ROW: [f64; 3] = [16.0, 92.0, 168.0];

/// `TOILE-UI-572`: a press on a direction lays the content out, and a press on
/// Free places leaves each card where the frame had put it.
#[test]
fn the_panel_gives_a_frame_a_rule_and_takes_it_back() {
    let mut laid = Laid::free();
    assert_eq!(laid.lefts(), [20.0, 120.0, 220.0]);
    laid.edit(LayoutEdit::Direction(Some(Direction::Horizontal)));
    assert_eq!(laid.lefts(), ROW);
    laid.edit(LayoutEdit::Sizing(Sizing::Hug));
    assert_eq!(laid.at(&laid.frame), Rect::new(0.0, 0.0, 244.0, 92.0));
    laid.edit(LayoutEdit::Sizing(Sizing::Fixed));
    laid.edit(LayoutEdit::Direction(None));
    assert_eq!(laid.lefts(), ROW);
    let first = laid.cards[0].clone();
    laid.drop(0, (300.0, 150.0));
    assert_eq!(laid.at(&first).center(), kurbo::Point::new(300.0, 150.0));
}

/// `TOILE-UI-586`: a bar shows the place a dragged card takes, and the release
/// puts it there. A drag back restores the order.
#[test]
fn a_dragged_card_lands_where_the_bar_stood() {
    let mut laid = Laid::ruled();
    let at = laid.drag(0, (140.0, 60.0));
    // Between the second card and the third, in the middle of the gap.
    let bar = laid.bars();
    assert_eq!(bar.len(), 1);
    assert_eq!((bar[0].p0.x, bar[0].p1.x), (160.0, 160.0));
    laid.wired.rig.release(at);
    laid.wired.settle();
    assert!(laid.bars().is_empty());
    assert_eq!(laid.lefts(), [92.0, 16.0, 168.0]);
    laid.drop(0, (20.0, 60.0));
    assert_eq!(laid.lefts(), ROW);
}

/// `TOILE-UI-586`: a card dropped outside leaves the frame, and the others
/// close the gap. Dropped back at the end, it comes last.
#[test]
fn a_card_dropped_outside_leaves_the_frame() {
    let mut laid = Laid::ruled();
    laid.drop(0, (-100.0, 100.0));
    assert_eq!(laid.lefts()[1..], [16.0, 92.0]);
    assert_eq!(laid.at(&laid.cards[0]).center().x, -100.0);
    laid.drop(0, (380.0, 60.0));
    assert_eq!(laid.lefts(), [168.0, 16.0, 92.0]);
}

/// `TOILE-UI-577`: an arrow moves a laid-out card one place, the other arrow
/// moves it back, and the ends hold it.
#[test]
fn an_arrow_moves_a_card_one_place() {
    let mut laid = Laid::ruled();
    let first = laid.cards[0].clone();
    laid.select(&first);
    for (key, lefts) in [
        (Key::ArrowLeft, ROW),
        (Key::ArrowRight, [92.0, 16.0, 168.0]),
        (Key::ArrowRight, [168.0, 16.0, 92.0]),
        (Key::ArrowRight, [168.0, 16.0, 92.0]),
        (Key::ArrowLeft, [92.0, 16.0, 168.0]),
        (Key::ArrowLeft, ROW),
    ] {
        assert!(laid.wired.rig.key(key, ModifierKeys::NONE));
        laid.wired.settle();
        assert_eq!(laid.lefts(), lefts, "{key:?}");
    }
}

/// `TOILE-UI-572`, `TOILE-UI-578`: the panel shows the Layout section for one
/// unlocked frame, and says that the frame places a card.
#[test]
fn the_panel_model_names_the_rule_and_who_places() {
    use crate::message::PlacedBy;
    let mut laid = Laid::ruled();
    let frame = laid.frame.clone();
    let model = |laid: &Laid| laid.wired.rig.view.panel_model().expect("one selected");
    laid.select(&frame);
    let shown = model(&laid).layout.expect("a frame has the section");
    assert_eq!(shown.rule.map(|r| r.direction), Some(Direction::Horizontal));
    let card = laid.cards[1].clone();
    laid.select(&card);
    assert!(model(&laid).layout.is_none());
    let placed = model(&laid).placement.expect("a card has a place");
    assert_eq!(placed.placed_by, PlacedBy::Rule);
    laid.select(&frame);
    laid.edit(LayoutEdit::Direction(None));
    laid.select(&card);
    let placed = model(&laid).placement.expect("a card has a place");
    assert_eq!(placed.placed_by, PlacedBy::User);
}
