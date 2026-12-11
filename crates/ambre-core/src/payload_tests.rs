use super::{
    Becomes, DeltaBytes, EphemeralBytes, LoroPayload, MediaBytes, Payload, PayloadKind,
    PlaintextContainer, RgbaPixels, SnapshotBytes,
};

/// A role whose bytes go on under [`Arrived`] alone.
enum Received {}

impl PayloadKind for Received {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Received");
}

/// The role [`Received`] becomes.
enum Arrived {}

impl PayloadKind for Arrived {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Arrived");
}

impl Becomes<Arrived> for Received {}

/// A declared pair changes role and keeps every byte. The doctest of
/// `crate::payload::Becomes` proves that an undeclared pair does not
/// compile.
#[test]
fn a_declared_pair_changes_role_and_keeps_its_bytes() {
    let received = Payload::<Received>::new(vec![7, 8, 9]);
    let arrived: Payload<Arrived> = received.into_role();
    assert_eq!(arrived, [7, 8, 9]);
    assert_eq!(format!("{arrived:?}"), "Arrived(3 bytes)");
}

/// The constructor runs in a constant.
#[test]
fn a_payload_builds_in_a_constant() {
    const EMPTY: Payload<DeltaBytes> = Payload::new(Vec::new());
    assert!(EMPTY.is_empty());
}

#[test]
fn debug_prints_the_length_alone() {
    assert_eq!(
        format!("{:?}", Payload::<DeltaBytes>::new(b"secret".to_vec())),
        "DeltaBytes(6 bytes)"
    );
    assert_eq!(
        format!("{:?}", Payload::<SnapshotBytes>::new(vec![1, 2])),
        "SnapshotBytes(2 bytes)"
    );
    assert_eq!(
        format!("{:?}", Payload::<EphemeralBytes>::default()),
        "EphemeralBytes(0 bytes)"
    );
    assert_eq!(
        format!("{:?}", Payload::<RgbaPixels>::new(vec![9, 8, 7, 255])),
        "RgbaPixels(4 bytes)"
    );
    assert_eq!(
        format!("{:?}", Payload::<MediaBytes>::new(b"a photo".to_vec())),
        "MediaBytes(7 bytes)"
    );
    assert_eq!(
        format!(
            "{:?}",
            Payload::<PlaintextContainer>::new(b"AMBRE".to_vec())
        ),
        "PlaintextContainer(5 bytes)"
    );
}

#[test]
fn a_payload_keeps_its_kind_and_its_bytes() {
    let delta = LoroPayload::Delta(Payload::new(vec![1, 2]));
    assert_eq!(delta.as_bytes(), [1, 2]);
    assert_eq!(delta.borrowed().to_payload(), delta);
    let snapshot = LoroPayload::Snapshot(Payload::new(vec![1, 2]));
    assert_ne!(snapshot, delta);
}

/// Each serde form is the bare byte string, in JSON and in postcard, and
/// it reads back. The serde impl reads no role, so the form holds for
/// every role: a role folded from a transparent `Vec<u8>` newtype keeps
/// its bytes.
#[test]
fn serde_sees_the_bare_bytes() {
    let bytes = vec![0xab, 0xcd];
    let snapshot = Payload::<SnapshotBytes>::new(bytes.clone());
    let json = serde_json::to_string(&snapshot).unwrap();
    assert_eq!(json, serde_json::to_string(&bytes).unwrap());
    let back: Payload<SnapshotBytes> = serde_json::from_str(&json).unwrap();
    assert_eq!(back, snapshot);
    let array: Payload<SnapshotBytes> = serde_json::from_str("[171,205]").unwrap();
    assert_eq!(array, snapshot);
    let wire = postcard::to_allocvec(&snapshot).unwrap();
    assert_eq!(wire, postcard::to_allocvec(&bytes).unwrap());
    let back: Payload<SnapshotBytes> = postcard::from_bytes(&wire).unwrap();
    assert_eq!(back, snapshot);
}
