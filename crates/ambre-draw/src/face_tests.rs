use super::{FaceRegistry, FontFace, faces_of};
use crate::text::{register_face, sealed_font_context};
use ambre_core::{FontBytes, Payload};

/// One shipped face, read off the tree.
fn shipped(file: &str) -> Payload<FontBytes> {
    let path = format!("{}/../ambre-app/fonts/{file}", env!("CARGO_MANIFEST_DIR"));
    Payload::new(std::fs::read(path).expect("the workspace ships the face"))
}

#[test]
fn a_context_seeded_from_the_registry_reads_the_registry_copy() {
    let mut registry = FaceRegistry::new();
    assert!(registry.admit(shipped("NotoSans-Regular.ttf")).is_some());
    assert!(registry.admit(shipped("DejaVuSerif.ttf")).is_some());
    let mut first = sealed_font_context();
    let mut second = sealed_font_context();
    registry.seed(&mut first);
    registry.seed(&mut second);
    for font_cx in [&mut first, &mut second] {
        let copies = faces_of(font_cx);
        assert_eq!(copies.len(), 2, "one copy per face");
        assert!(copies.iter().all(|face| registry.holds(face)));
    }
}

#[test]
fn equal_bytes_delivered_twice_are_held_once() {
    let mut registry = FaceRegistry::new();
    assert!(registry.admit(shipped("DejaVuSerif.ttf")).is_some());
    assert!(registry.admit(shipped("DejaVuSerif.ttf")).is_none());
    assert_eq!(registry.faces().len(), 1);
}

#[test]
fn a_face_built_apart_is_another_copy() {
    // The check the registry rests on tells a shared handle from an equal
    // copy, or a context holding its own copy would pass as shared.
    let registry = {
        let mut registry = FaceRegistry::new();
        registry.admit(shipped("DejaVuSerif.ttf"));
        registry
    };
    let apart = FontFace::new(shipped("DejaVuSerif.ttf"));
    assert!(!registry.holds(&apart));
    let mut font_cx = sealed_font_context();
    register_face(&mut font_cx, &apart);
    assert!(
        faces_of(&mut font_cx)
            .iter()
            .all(|face| !registry.holds(face))
    );
    assert!(
        registry
            .faces()
            .iter()
            .all(|face| face.clone().same_copy(face))
    );
}
