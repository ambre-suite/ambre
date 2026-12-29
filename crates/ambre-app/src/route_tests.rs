use super::*;
use wasm_bindgen_test::wasm_bindgen_test;

#[wasm_bindgen_test]
fn root_is_landing() {
    assert_eq!(parse("/"), Route::Landing);
    assert_eq!(parse(""), Route::Landing);
}

#[wasm_bindgen_test]
fn each_doc_type_slug_parses() {
    for doc_type in [
        DocType::Prose,
        DocType::Trame,
        DocType::Toile,
        DocType::Murmure,
    ] {
        let id = Id::<Document>::mint();
        let route = parse(&doc_path(doc_type, id));
        assert_eq!(
            route,
            Route::Doc {
                doc_type,
                document_id: id
            }
        );
        assert_eq!(route.doc(), Some((doc_type, id)));
    }
}

#[wasm_bindgen_test]
fn path_doc_roundtrip() {
    // `parse` is the exact inverse of `doc_path` on every doc type.
    let id = Id::<Document>::mint();
    assert_eq!(
        parse(&doc_path(DocType::Trame, id)),
        Route::Doc {
            doc_type: DocType::Trame,
            document_id: id
        }
    );
}

#[wasm_bindgen_test]
fn unknown_slug_falls_back_to_landing() {
    let id = Id::<Document>::mint();
    assert_eq!(parse(&format!("/widget/{id}")), Route::Landing);
}

#[wasm_bindgen_test]
fn malformed_id_falls_back_to_landing() {
    assert_eq!(parse("/trame/not-a-uuid"), Route::Landing);
}

#[wasm_bindgen_test]
fn trailing_and_extra_segments_tolerated() {
    // A trailing slash leaves the two leading segments intact.
    let id = Id::<Document>::mint();
    assert_eq!(
        parse(&format!("/trame/{id}/")),
        Route::Doc {
            doc_type: DocType::Trame,
            document_id: id
        }
    );
    // A bare type with no id is not a document route.
    assert_eq!(parse("/trame"), Route::Landing);
}

#[wasm_bindgen_test]
fn landing_route_has_no_doc() {
    assert_eq!(Route::Landing.doc(), None);
}

#[wasm_bindgen_test]
fn a_route_walk_reuses_the_one_engine() {
    // `ARCH-010`, `ARCH-016`: every route change is a close, an open and a
    // show on the live engine. A second engine has no step to come from.
    let (a, b) = (Id::<Document>::mint(), Id::<Document>::mint());
    let doc = |document_id| Route::Doc {
        doc_type: DocType::Trame,
        document_id,
    };
    let walk = [
        Route::Landing,
        doc(a),
        doc(b),
        doc(b),
        Route::Landing,
        doc(a),
    ];
    let mut prev: Option<&Route> = None;
    let mut steps = Vec::new();
    for cur in &walk {
        steps.push(step(prev, cur));
        prev = Some(cur);
    }
    let s = |close, open: Option<Id<Document>>, show| {
        Some(Step {
            close,
            open: open.map(|id| (DocType::Trame, id)),
            show,
        })
    };
    assert_eq!(
        steps,
        vec![
            s(None, None, None),
            s(None, Some(a), Some(a)),
            s(Some(a), Some(b), Some(b)),
            None,
            s(Some(b), None, None),
            s(None, Some(a), Some(a)),
        ]
    );
}

/// `CHROME-524`: the path a space of the home links to opens Murmure on
/// that space; no other path names one.
#[wasm_bindgen_test]
fn a_murmure_path_names_the_space_it_shows() {
    let space = Id::<ambre_core::id::Space>::mint();
    let path = doc_path(DocType::Murmure, space.document_id());
    assert_eq!(chosen_space(&parse(&path)), Some(space));
    let page = doc_path(DocType::Prose, space.document_id());
    assert_eq!(chosen_space(&parse(&page)), None);
    assert_eq!(chosen_space(&Route::Landing), None);
}

#[wasm_bindgen_test]
fn a_murmure_page_opens_no_document() {
    let page = Route::Doc {
        doc_type: DocType::Murmure,
        document_id: Id::<Document>::mint(),
    };
    assert_eq!(page.document(), None);
    assert_eq!(
        step(Some(&Route::Landing), &page),
        Some(Step {
            close: None,
            open: None,
            show: None
        })
    );
    assert_eq!(booted_kind(&page), DocType::Murmure);
    assert_eq!(booted_kind(&Route::Landing), DocType::Trame);
}

/// A Murmure page binds no document and still renders, so its composer
/// is drawn and takes a press. Home alone freezes the canvas.
#[wasm_bindgen_test]
fn a_murmure_page_renders_and_home_freezes() {
    let murmure = Route::Doc {
        doc_type: DocType::Murmure,
        document_id: Id::<Document>::mint(),
    };
    assert_eq!(cover(&murmure), ambre_canvas::Cover::Document);
    assert_eq!(cover(&Route::Landing), ambre_canvas::Cover::Launcher);
    let prose = Route::Doc {
        doc_type: DocType::Prose,
        document_id: Id::<Document>::mint(),
    };
    assert_eq!(cover(&prose), ambre_canvas::Cover::Document);
}

#[wasm_bindgen_test]
fn cross_kind_open_needs_reload() {
    // Same render kind as the booted view -> in-place swap, no reload.
    assert!(!needs_reload(DocType::Trame, DocType::Trame));
    assert!(!needs_reload(DocType::Toile, DocType::Toile));
    assert!(!needs_reload(DocType::Prose, DocType::Prose));
    // Different kind -> must hard-navigate to re-boot the right AppView.
    assert!(needs_reload(DocType::Toile, DocType::Trame));
    assert!(needs_reload(DocType::Trame, DocType::Toile));
    assert!(needs_reload(DocType::Prose, DocType::Trame));
}

/// Holds `SYNC-208` and `SYNC-209` at the address. The fragment of an
/// invite link reads back to the same pin, beside other fields. A fragment
/// with no pin, or a malformed one, pins nothing.
#[wasm_bindgen_test]
fn an_invite_fragment_reads_back_to_its_pin() {
    let pin = FixedBytes::<InviterPin>::from_array([0xA5; 32]);
    let fragment = invite_fragment(&pin);
    assert_eq!(inviter_in(&fragment), Some(pin));
    assert_eq!(inviter_in(&format!("#x=1&{}", &fragment[1..])), Some(pin));
    assert_eq!(inviter_in(""), None);
    assert_eq!(inviter_in("#inviter=zz"), None);
    assert_eq!(inviter_in("#inviter=a5a5"), None);
}

/// Holds `SYNC-236` on the route: the link of a Murmure page pins its
/// inviter for the session. A document route, the landing route and a
/// fragment with no pin pin nothing here.
#[wasm_bindgen_test]
fn a_murmure_link_pins_its_inviter_for_the_session() {
    let pin = FixedBytes::<InviterPin>::from_array([0x5A; 32]);
    let linked = inviter_in(&invite_fragment(&pin));
    let page = |doc_type| Route::Doc {
        doc_type,
        document_id: Id::<Document>::mint(),
    };
    assert_eq!(murmure_inviter(&page(DocType::Murmure), linked), Some(pin));
    assert_eq!(
        murmure_inviter(&page(DocType::Murmure), inviter_in("")),
        None
    );
    for doc_type in [DocType::Prose, DocType::Trame, DocType::Toile] {
        assert_eq!(murmure_inviter(&page(doc_type), linked), None);
    }
    assert_eq!(murmure_inviter(&Route::Landing, linked), None);
}

/// The page of a link to a message boots Murmure and binds no document, and
/// its path names nothing.
#[wasm_bindgen_test]
fn the_page_of_a_message_link_boots_murmure() {
    for path in ["/murmure", "/murmure/"] {
        let page = parse(path);
        assert_eq!(page, Route::Murmure, "{path}");
        assert_eq!(booted_kind(&page), DocType::Murmure);
        assert_eq!((page.document(), chosen_space(&page)), (None, None));
        assert_eq!(cover(&page), ambre_canvas::Cover::Document);
    }
    assert_eq!(parse("/murmure/nothing"), Route::Landing);
    assert_eq!(parse("/prose"), Route::Landing);
}
