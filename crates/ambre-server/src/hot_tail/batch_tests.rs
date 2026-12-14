use super::*;

fn tail(n: usize, size: usize) -> Vec<(ambre_core::Seq<ambre_core::Relay>, StoredPayload)> {
    (1..=n)
        .map(|s| {
            (
                ambre_core::Seq::<ambre_core::Relay>::new(u64::try_from(s).unwrap()),
                StoredPayload::new(vec![0u8; size]),
            )
        })
        .collect()
}

/// `SRV-151`: the move starts at three quarters of the count or the bytes.
#[test]
fn a_move_starts_at_three_quarters_of_either_bound() {
    assert!(!past_watermark(
        Count::<Deltas>::new(191),
        Count::<Octets>::new(0)
    ));
    assert!(past_watermark(
        Count::<Deltas>::new(192),
        Count::<Octets>::new(0)
    ));
    assert!(!past_watermark(
        Count::<Deltas>::new(1),
        Count::<Octets>::new(192 * 1024 - 1)
    ));
    assert!(past_watermark(
        Count::<Deltas>::new(1),
        Count::<Octets>::new(192 * 1024)
    ));
}

/// `SRV-151`: a move keeps the newest quarter of either bound inline.
#[test]
fn a_move_keeps_a_quarter_of_the_cap() {
    assert_eq!(kept_after_move(&tail(200, 10)).get(), 64);
    assert_eq!(kept_after_move(&tail(200, 16 * 1024)).get(), 4);
    assert_eq!(kept_after_move(&tail(3, 10)).get(), 3);
}

/// `SRV-153`: a batch decodes to the numbers and frames it was built from.
#[test]
fn a_batch_keeps_each_number_and_frame() {
    let frames = vec![(3, vec![1, 2]), (7, vec![]), (9, vec![5; 300])];
    let sealed: Vec<(ambre_core::Seq<ambre_core::Relay>, StoredPayload)> = frames
        .iter()
        .map(|(s, f)| {
            (
                ambre_core::Seq::<ambre_core::Relay>::new(*s),
                StoredPayload::new(f.clone()),
            )
        })
        .collect();
    let back = decode_batch(&encode_batch(&sealed).unwrap()).unwrap();
    let back: Vec<(u64, Vec<u8>)> = back
        .into_iter()
        .map(|(s, f)| (s.get(), f.expose_bytes().to_vec()))
        .collect();
    assert_eq!(back, frames);
}
