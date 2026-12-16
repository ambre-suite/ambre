use super::*;

fn bytes(n: u64) -> Count<Octets> {
    Count::<Octets>::new(n)
}

/// `CANVAS-109`: a buffer grows to twice its need, never past the buffer
/// bound, and a need past the bound leaves it as it was.
#[test]
fn a_buffer_never_grows_past_its_bound() {
    assert_eq!(grown_size(bytes(1024), bytes(512)), Some(bytes(1024)));
    assert_eq!(grown_size(bytes(1024), bytes(3000)), Some(bytes(8192)));
    let near = BUFFER_MAX_BYTES.minus(bytes(1));
    assert_eq!(grown_size(bytes(1024), near), Some(BUFFER_MAX_BYTES));
    assert_eq!(
        grown_size(bytes(1024), BUFFER_MAX_BYTES),
        Some(BUFFER_MAX_BYTES)
    );
    assert_eq!(
        grown_size(bytes(1024), BUFFER_MAX_BYTES.plus(bytes(1))),
        None
    );
    assert_eq!(grown_size(bytes(1024), bytes(u64::MAX)), None);
}
