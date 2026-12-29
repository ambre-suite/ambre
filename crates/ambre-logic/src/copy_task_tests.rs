use super::*;
use crate::delta_cut::DELTA_GOAL;
use ambre_core::{Count, Octets};

/// `DUP-009`: a long document leaves in several deltas, each under the goal,
/// and they carry the whole of it.
#[test]
fn a_long_document_is_cut_into_deltas() {
    let doc = loro::LoroDoc::new();
    doc.set_peer_id(5).expect("a peer");
    let map = doc.get_map("cells");
    let mut noise: u64 = 1;
    for at in 0..60_000 {
        // Text no compression shrinks.
        noise = noise
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        map.insert(
            &at.to_string(),
            format!("{noise:x}{:x}", noise.rotate_left(29)),
        )
        .expect("a cell");
    }
    doc.commit();
    let end = doc.oplog_vv().get(&5).copied().expect("the end");
    let deltas = cut(&doc, loro::IdSpan::new(5, 0, end)).expect("the deltas");
    assert!(deltas.len() > 1);
    let read = loro::LoroDoc::new();
    for delta in &deltas {
        assert!(Count::<Octets>::of(delta.as_bytes().len()) <= DELTA_GOAL);
        read.import(delta.as_bytes()).expect("it imports");
    }
    assert_eq!(read.get_deep_value(), doc.get_deep_value());
}
