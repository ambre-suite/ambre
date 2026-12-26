use super::*;

/// Holds `SRV-182`: the wire and a parse spell every refusal code as
/// `as_str` does. An unknown word or a lowercase one is serde's unknown
/// variant, which Sync reads as a newer relay's.
#[test]
fn every_refusal_code_reads_and_writes_as_its_word_alone() {
    for &code in RefusalCode::ALL {
        let json = serde_json::to_value(code).unwrap();
        assert_eq!(json, serde_json::json!(code.as_str()));
        assert_eq!(serde_json::from_value::<RefusalCode>(json).unwrap(), code);
        assert_eq!(code.as_str().parse(), Ok(code));
        assert_eq!(code.to_string(), code.as_str());
    }
    for word in ["forbidden", "QUOTA_EXCEEDED"] {
        let refused = serde_json::from_value::<RefusalCode>(serde_json::json!(word));
        let error = refused.unwrap_err();
        assert!(error.is_data(), "{error}");
        assert!(
            error
                .to_string()
                .starts_with(&format!("unknown variant `{word}`")),
            "{error}"
        );
        assert_eq!(
            word.parse::<RefusalCode>(),
            Err(Refused::new(word.to_string()))
        );
    }
    assert!(serde_json::from_value::<RefusalCode>(serde_json::json!(3)).is_err());
}

/// Holds `SRV-182`: each refusal code keeps the word the relay answered
/// before it was typed. A code added to the set must add its row here.
#[test]
fn each_refusal_code_keeps_its_word() {
    use RefusalCode::*;
    let frozen = [
        (Unauthorized, "UNAUTHORIZED"),
        (SessionEnded, "SESSION_ENDED"),
        (AccountDeleted, "ACCOUNT_DELETED"),
        (Forbidden, "FORBIDDEN"),
        (SetupRequired, "SETUP_REQUIRED"),
        (NotFound, "NOT_FOUND"),
        (Conflict, "CONFLICT"),
        (ClockMismatch, "CLOCK_MISMATCH"),
        (RotationOwed, "ROTATION_OWED"),
        (SegmentLocked, "SEGMENT_LOCKED"),
        (MembersChanged, "MEMBERS_CHANGED"),
        (KeyChanged, "KEY_CHANGED"),
        (LogMoved, "LOG_MOVED"),
        (InvalidSignature, "INVALID_SIGNATURE"),
        (SnapshotRequired, "SNAPSHOT_REQUIRED"),
        (CompactionLockHeld, "COMPACTION_LOCK_HELD"),
        (UnknownProvider, "UNKNOWN_PROVIDER"),
        (BadRequest, "BAD_REQUEST"),
        (PayloadTooLarge, "PAYLOAD_TOO_LARGE"),
        (StorageFull, "STORAGE_FULL"),
        (InTrash, "IN_TRASH"),
        (RateLimited, "RATE_LIMITED"),
        (RateLimiterUnavailable, "RATE_LIMITER_UNAVAILABLE"),
        (InternalError, "INTERNAL_ERROR"),
    ];
    assert_eq!(
        frozen.len(),
        RefusalCode::ALL.len(),
        "a code has no frozen word"
    );
    for (code, word) in frozen {
        assert_eq!(code.as_str(), word);
    }
}

/// Holds `SRV-180`: every snapshot status reads back from its word, on the
/// wire and from a row, and an unknown word is refused.
#[test]
fn each_snapshot_status_reads_back_from_its_word_only() {
    use SnapshotStatus::{Confirmed, Pending, SelfConfirmed};
    for status in [Pending, SelfConfirmed, Confirmed] {
        assert_eq!(status.as_str().parse(), Ok(status));
        let json = serde_json::to_value(status).unwrap();
        assert_eq!(json, serde_json::json!(status.as_str()));
        assert_eq!(
            serde_json::from_value::<SnapshotStatus>(json).unwrap(),
            status
        );
    }
    assert_eq!(
        "Self".parse::<SnapshotStatus>(),
        Err(Refused::new("Self".to_string()))
    );
    assert!(serde_json::from_value::<SnapshotStatus>(serde_json::json!("vouched")).is_err());
}

/// Holds `SRV-180`: the rotation answer reads its one word and no other.
#[test]
fn the_rotation_status_reads_its_one_word() {
    let json = serde_json::to_value(RotationStatus::Rotated).unwrap();
    assert_eq!(json, serde_json::json!("rotated"));
    assert_eq!(
        serde_json::from_value::<RotationStatus>(json).unwrap(),
        RotationStatus::Rotated
    );
    assert!(serde_json::from_value::<RotationStatus>(serde_json::json!("done")).is_err());
}

/// Holds `SRV-181`: each write status keeps the word the relay answered
/// before it was typed, and reads back from it alone.
#[test]
fn each_write_status_keeps_its_word() {
    use WriteStatus::*;
    for (status, word) in [
        (LoggedOut, "logged_out"),
        (Renamed, "renamed"),
        (Deleted, "deleted"),
        (RoleUpdated, "role_updated"),
        (Stored, "stored"),
        (Confirmed, "confirmed"),
        (Added, "added"),
        (Removed, "removed"),
        (Updated, "updated"),
        (Revoked, "revoked"),
        (Recovered, "recovered"),
        (Restored, "restored"),
    ] {
        let json = serde_json::to_value(status).unwrap();
        assert_eq!(json, serde_json::json!(word));
        assert_eq!(serde_json::from_value::<WriteStatus>(json).unwrap(), status);
    }
    assert!(serde_json::from_value::<WriteStatus>(serde_json::json!("done")).is_err());
}

/// The written `Debug` of [`LocalFailure`] reads as the derive did.
#[test]
fn a_local_failure_debugs_as_its_derive_did() {
    let id = crate::id::Id::<crate::id::User>::mint();
    assert_eq!(format!("{:?}", LocalFailure::NoRelay), "NoRelay");
    assert_eq!(
        format!("{:?}", LocalFailure::PinMismatch(id)),
        format!("PinMismatch({id:?})")
    );
    assert_eq!(
        format!("{:#?}", LocalFailure::KeyReplaced(id)),
        format!("KeyReplaced(\n    {id:#?},\n)")
    );
}
