use ambre_core::crdt::CrdtName as _;
use kurbo::{Point, Size};

use crate::logic::command::{ClipValue, ClipboardPayload, InitContent, ToileCommand, ToileEvent};
use crate::logic::document::values::{ElementKind, ShapeKind};
use crate::logic::state::ToileState;

/// `TOILE-281`: a pasted payload is read through the schema of the map it lands in. A
/// field the schema does not name is skipped as the clipboard bytes are
/// read. A paste never writes a key the board does not read.
#[test]
fn a_paste_writes_only_the_keys_the_schema_names() {
    let mut st = ToileState::new();
    let out = st.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Shape(ShapeKind::Rect),
        at: Point::new(10.0, 10.0),
        size: Size::new(20.0, 20.0),
        content: InitContent::None,
        fill: None,
        correlate: None,
    });
    let Some(id) = out.display.into_iter().find_map(|e| match e {
        ToileEvent::ElementCreated { id, .. } => Some(id),
        _ => None,
    }) else {
        panic!("no ElementCreated");
    };
    let copy = st.handle_command(ToileCommand::CopyElements { ids: vec![id] });
    let Some(copied) = copy.display.into_iter().find_map(|e| match e {
        ToileEvent::Clipboard(p) => Some(p),
        _ => None,
    }) else {
        panic!("no Clipboard");
    };
    // The bytes a board that names one more key would put on the
    // clipboard: each key as the word it stores, then the stray one.
    let mut fields: Vec<(String, ClipValue)> = copied.elements[0]
        .fields
        .iter()
        .map(|(key, value)| (key.as_str().to_owned(), value.clone()))
        .collect();
    fields.push(("stray".to_owned(), ClipValue::Bool(true)));
    let raw = (
        vec![(fields, copied.elements[0].notes.clone())],
        &copied.connectors,
        &copied.membership,
        copied.origin,
    );
    let bytes = postcard::to_allocvec(&raw).expect("a payload encodes");
    let payload: ClipboardPayload = postcard::from_bytes(&bytes).expect("the payload reads");
    assert_eq!(
        payload, copied,
        "the stray key is dropped as the bytes are read"
    );
    let paste = st.handle_command(ToileCommand::PasteElements {
        payload,
        at: Point::new(100.0, 100.0),
    });
    let Some(pasted) = paste.display.into_iter().find_map(|e| match e {
        ToileEvent::ElementCreated { id, .. } => Some(id),
        _ => None,
    }) else {
        panic!("the paste created nothing");
    };
    let Some(em) = st.element_map(&pasted) else {
        panic!("no pasted map");
    };
    assert!(em.map().get("stray").is_none(), "the stray key is skipped");
    assert_eq!(
        st.bounds_of(&pasted),
        Some(kurbo::Rect::new(100.0, 100.0, 120.0, 120.0)),
        "the schema keys land, offset to the cursor"
    );
}
