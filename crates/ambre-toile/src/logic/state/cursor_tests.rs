use loro::VersionVector;

use super::ToileState;

/// `TOILE-090`: a failed export keeps the cursor where it is, so the next
/// flush offers the range again. A successful one takes the cursor past
/// everything it exported.
#[test]
fn a_failed_export_keeps_the_range_for_the_next_flush() {
    // A cursor the board has actually reached, so the two vectors differ
    // the way they do in a real flush.
    let st = ToileState::new();
    let current = st.doc.oplog_vv();
    let mut cursor = VersionVector::default();

    let out = ToileState::take_delta(
        &mut cursor,
        current.clone(),
        Err::<ambre_core::Payload<ambre_core::DeltaBytes>, &str>("the exporter said no"),
    );
    assert!(out.is_none(), "a failed export broadcasts nothing");
    assert_eq!(
        cursor,
        VersionVector::default(),
        "a failed export must not advance the cursor"
    );

    // The next flush offers the same range, and this time it lands.
    let out = ToileState::take_delta(
        &mut cursor,
        current.clone(),
        Ok::<_, &str>(vec![1, 2, 3].into()),
    );
    assert_eq!(out, Some(vec![1, 2, 3].into()));
    assert_eq!(cursor, current, "a successful export advances the cursor");
}

/// An export that succeeds with nothing in it still advances the cursor.
/// An empty range is not a failure, and it holds nothing to offer again.
#[test]
fn an_empty_export_is_not_a_failure() {
    let st = ToileState::new();
    let current = st.doc.oplog_vv();
    let mut cursor = VersionVector::default();

    let out = ToileState::take_delta(
        &mut cursor,
        current.clone(),
        Ok::<_, &str>(ambre_core::Payload::<ambre_core::DeltaBytes>::default()),
    );
    assert!(out.is_none(), "an empty delta is not broadcast");
    assert_eq!(cursor, current);
}

/// A flush with nothing new answers `None` and touches nothing: the guard
/// that keeps an idle command off the exporter.
#[test]
fn a_flush_with_nothing_new_exports_nothing() {
    let mut st = ToileState::new();
    assert!(
        st.flush_delta().is_some(),
        "the scaffolding is ours to send"
    );
    assert!(st.flush_delta().is_none(), "and it is sent only once");
}
