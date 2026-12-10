use super::*;

/// An id part steps to the next value and ends at the top, never back to
/// a value it gave. It crosses the wire as the bare number.
#[test]
fn an_id_counter_ends_at_the_top_and_crosses_the_wire_bare() {
    assert_eq!(IdCounter::ZERO.next(), Some(IdCounter::new(1)));
    assert_eq!(
        IdCounter::new(u32::MAX - 1).next(),
        Some(IdCounter::new(u32::MAX))
    );
    assert_eq!(IdCounter::new(u32::MAX).next(), None);
    let bytes = postcard::to_allocvec(&IdCounter::new(7)).unwrap();
    assert_eq!(bytes, postcard::to_allocvec(&7_u32).unwrap());
}

#[test]
fn an_entry_reads_back_and_a_truncated_one_does_not() {
    let entry = PeerEntry {
        user: Id::<User>::from_bytes([3; 16]),
        nonce: FixedBytes::from_array([5; SESSION_NONCE_LEN]),
        signature: FixedBytes::from_array([7; ENTRY_SIGNATURE_LEN]),
    };
    let bytes = entry.to_bytes();
    assert_eq!(bytes.len(), PEER_ENTRY_LEN);
    assert_eq!(PeerEntry::from_bytes(&bytes), Some(entry));
    assert_eq!(PeerEntry::from_bytes(&bytes[1..]), None);
    assert_eq!(PeerKey::of(PeerId(0xab)).as_str(), "00000000000000ab");
}

/// An entry crosses the bus as the byte string the registry stores, and
/// bytes that are not one entry do not decode as one. An entry a snapshot
/// holds is read only by the reader that verifies it.
#[test]
fn an_entry_crosses_the_bus_as_its_registry_bytes() {
    let entry = PeerEntry {
        user: Id::<User>::from_bytes([3; 16]),
        nonce: FixedBytes::from_array([5; SESSION_NONCE_LEN]),
        signature: FixedBytes::from_array([7; ENTRY_SIGNATURE_LEN]),
    };
    let wire = postcard::to_allocvec(&entry).unwrap();
    assert_eq!(wire, postcard::to_allocvec(&entry.to_bytes()).unwrap());
    assert_eq!(postcard::from_bytes::<PeerEntry>(&wire).unwrap(), entry);
    let short = postcard::to_allocvec(&entry.to_bytes()[1..].to_vec()).unwrap();
    assert!(postcard::from_bytes::<PeerEntry>(&short).is_err());
    assert_eq!(Payload::<PeerEntryBytes>::from(&entry).read(), Some(entry));
    assert_eq!(Payload::<PeerEntryBytes>::new(vec![7; 4]).read(), None);
}

/// Unread registry bytes write the bytes the transparent `Vec<u8>` form
/// wrote, in postcard and in JSON, and read back.
#[test]
fn unread_entry_bytes_keep_their_serde_bytes() {
    let bytes = vec![3, 0, 0xff];
    let unread = Payload::<PeerEntryBytes>::new(bytes.clone());
    let wire = postcard::to_allocvec(&unread).unwrap();
    assert_eq!(wire, postcard::to_allocvec(&bytes).unwrap());
    assert_eq!(
        postcard::from_bytes::<Payload<PeerEntryBytes>>(&wire).unwrap(),
        unread
    );
    let json = serde_json::to_string(&unread).unwrap();
    assert_eq!(json, serde_json::to_string(&bytes).unwrap());
    assert_eq!(
        serde_json::from_str::<Payload<PeerEntryBytes>>(&json).unwrap(),
        unread
    );
}
