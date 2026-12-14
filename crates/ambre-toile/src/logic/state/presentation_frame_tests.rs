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
