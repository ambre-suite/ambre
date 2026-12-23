use kurbo::{Point, Size};

use crate::logic::command::{InitContent, ToileCommand, ToileEvent};
use crate::logic::document::values::ElementKind;
use crate::logic::state::ToileState;
use ambre_core::id::{Element, Frame, Id};

fn create(st: &mut ToileState, kind: ElementKind) -> Id<Element> {
    let out = st.handle_command(ToileCommand::CreateElement {
        kind,
        at: Point::ZERO,
        size: Size::new(100.0, 100.0),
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
        .expect("creation yields an id")
}

/// A frame reads back as its frame id; a sticky and an unknown id do not.
#[test]
fn only_an_existing_frame_reads_as_a_frame() {
    let mut st = ToileState::new();
    let frame = create(&mut st, ElementKind::Frame);
    let sticky = create(&mut st, ElementKind::Sticky);
    assert_eq!(
        st.frame(&frame),
        Some(Id::<Frame>::from_text(frame.as_str().to_owned()))
    );
    assert_eq!(st.frame(&sticky), None, "a sticky is not a frame");
    assert_eq!(
        st.frame(&Id::<Element>::from_text("ghost".to_owned())),
        None,
        "an unknown id is not a frame"
    );
}

/// Create a frame at `x`, on the top row of the board.
fn frame_at(st: &mut ToileState, x: f64) -> Id<Element> {
    let out = st.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Frame,
        at: Point::new(x, 0.0),
        size: Size::new(100.0, 100.0),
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
        .expect("creation yields an id")
}

/// The slide number each frame carries in the derived viewport, by its id.
fn numbers(st: &ToileState, frames: &[&Id<Element>]) -> Vec<Option<usize>> {
    let vp = st.debug_viewport();
    frames
        .iter()
        .map(|id| {
            vp.slides
                .get(*id)
                .and_then(|rank| rank.to_index())
                .map(|at| at + 1)
        })
        .collect()
}

/// `TOILE-UI-492`: each frame of the show carries its slide number, in
/// reading order before any order is written, then in the written order. A
/// frame the written deck leaves out carries none.
#[test]
fn each_frame_of_the_show_carries_its_slide_number() {
    let mut st = ToileState::new();
    let a = frame_at(&mut st, 0.0);
    let b = frame_at(&mut st, 200.0);
    let c = frame_at(&mut st, 400.0);
    assert_eq!(
        numbers(&st, &[&a, &b, &c]),
        vec![Some(1), Some(2), Some(3)],
        "with no order, every frame plays in reading order"
    );
    let frame = |id: &Id<Element>| st.frame(id).expect("a frame");
    let order = vec![frame(&c), frame(&a)];
    st.handle_command(ToileCommand::SetSlideOrder { order });
    assert_eq!(
        numbers(&st, &[&a, &b, &c]),
        vec![Some(2), None, Some(1)],
        "the written order numbers its slides, and the rest carry none"
    );
}
