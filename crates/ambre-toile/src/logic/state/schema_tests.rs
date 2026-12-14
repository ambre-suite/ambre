//! The two schema rules that need a live board rather than a payload.
//!
//! * A refused read must leave the board it refused exactly as it was
//!   (`SCHEMA-012`).
//! * A register this build cannot decode must reach the user
//!   (`SCHEMA-003`).
use ambre_core::crdt::CrdtName as _;

use kurbo::{Point, Size};
use loro::{ExportMode, LoroDoc};

use crate::message::ToileEvent;
use ambre_core::schema::SchemaError;

use crate::logic::command::{InitContent, ToileCommand};
use crate::logic::document::schema::SCHEMA_VERSION;
use crate::logic::document::values::{ElementKind, ShapeKind};
use crate::logic::state::{ElementKey, Root, ToileState};

fn board_with_one_rect() -> ToileState {
    let mut st = ToileState::new();
    st.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Shape(ShapeKind::Rect),
        at: Point::ZERO,
        size: Size::new(10.0, 10.0),
        content: InitContent::None,
        fill: None,
        correlate: None,
    });
    st
}

/// `SCHEMA-008` + `SCHEMA-012`: the refusal is the whole document, and the
/// board the user was already looking at survives it intact.
#[test]
fn a_board_from_a_newer_client_is_refused_and_changes_nothing() {
    // A snapshot stamped one version ahead of this build.
    let newer = {
        let doc = LoroDoc::new();
        doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
            .insert(
                ambre_core::schema::MetaKey::SchemaVersion.as_str(),
                i64::from(SCHEMA_VERSION.next().get()),
            )
            .expect("stamp");
        doc.get_map(Root::Elements.as_str())
            .insert_container("xx", loro::LoroMap::new())
            .expect("an element the refusal must not import");
        doc.commit();
        doc.export(ExportMode::Snapshot).expect("snapshot")
    };

    let mut st = board_with_one_rect();
    let before = st.export_snapshot();
    let err = st
        .import_snapshot(&ambre_core::Payload::<ambre_core::SnapshotBytes>::new(
            newer.to_vec(),
        ))
        .expect_err("refused");

    assert_eq!(
        err,
        SchemaError::DocumentTooNew {
            document: SCHEMA_VERSION.next(),
            binary: SCHEMA_VERSION,
        }
    );
    assert_eq!(
        st.element_count(),
        ambre_core::Count::<ambre_core::Elements>::new(1),
        "nothing was merged in"
    );
    assert_eq!(
        st.export_snapshot(),
        before,
        "a refused read must not write the document back"
    );
}

/// `SCHEMA-003`: the painter unavoidably draws a style register this build
/// cannot decode plain. The user hears about it, instead of reading a
/// document that looks intact and is not.
#[test]
fn a_register_that_cannot_be_decoded_reaches_the_user() {
    let source = board_with_one_rect();
    let crate::logic::document::values::NodeId::Element(id) = source.layer_order()[0].clone()
    else {
        panic!("the board holds one element");
    };
    let em = source.element_map(&id).expect("the rect is there");
    // A blob no `ElementStyle` layout can produce: a register written by a
    // client this build does not know.
    em.insert(
        ElementKey::Style,
        loro::LoroValue::Binary(vec![0xFFu8; 8].into()),
    )
    .expect("overwrite the style register");
    source.doc.commit();
    let payload = source.export_snapshot();

    let mut st = ToileState::new();
    let events = st.import_snapshot(&payload).expect("the board still opens");

    assert!(
        events
            .iter()
            .any(|e| matches!(e, ToileEvent::UndecodableRecords)),
        "an unreadable register must be reported, not defaulted in silence"
    );
    // Once per import, not once per repaint: the read drains the flag.
    assert!(st.undecodable_notice().is_none());
}

/// The same board, written by this build, says nothing -- otherwise the
/// notice is noise and the user learns to ignore it.
#[test]
fn a_board_this_build_wrote_raises_no_notice() {
    let payload = board_with_one_rect().export_snapshot();
    let mut st = ToileState::new();
    let events = st.import_snapshot(&payload).expect("opens");
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, ToileEvent::UndecodableRecords))
    );
}
