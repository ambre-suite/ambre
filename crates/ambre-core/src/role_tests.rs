use super::*;

#[test]
fn test_discriminants() {
    assert_eq!(Role::Owner as u8, 0);
    assert_eq!(Role::Editor as u8, 1);
    assert_eq!(Role::Viewer as u8, 2);
    assert_eq!(Role::Admin as u8, 3);
    assert_eq!(Role::Member as u8, 4);
}

#[test]
fn test_from_u8() {
    assert_eq!(Role::from_u8(0), Some(Role::Owner));
    assert_eq!(Role::from_u8(1), Some(Role::Editor));
    assert_eq!(Role::from_u8(2), Some(Role::Viewer));
    assert_eq!(Role::from_u8(3), Some(Role::Admin));
    assert_eq!(Role::from_u8(4), Some(Role::Member));
    assert_eq!(Role::from_u8(5), None);
}

#[test]
fn test_as_str() {
    assert_eq!(Role::Owner.as_str(), "owner");
    assert_eq!(Role::Editor.as_str(), "editor");
    assert_eq!(Role::Viewer.as_str(), "viewer");
    assert_eq!(Role::Admin.as_str(), "admin");
    assert_eq!(Role::Member.as_str(), "member");
}

#[test]
fn test_from_str() {
    assert_eq!(Role::from_str("owner"), Ok(Role::Owner));
    assert_eq!(Role::from_str("editor"), Ok(Role::Editor));
    assert_eq!(Role::from_str("viewer"), Ok(Role::Viewer));
    assert_eq!(Role::from_str("admin"), Ok(Role::Admin));
    assert_eq!(Role::from_str("member"), Ok(Role::Member));
    assert_eq!(
        Role::from_str("guest"),
        Err(RoleError::InvalidString("guest".to_string()))
    );
}

#[test]
fn test_from_str_is_case_sensitive() {
    assert_eq!(
        Role::from_str("EDITOR"),
        Err(RoleError::InvalidString("EDITOR".to_string()))
    );
    assert_eq!(
        Role::from_str("Viewer"),
        Err(RoleError::InvalidString("Viewer".to_string()))
    );
}

#[test]
fn test_valid_for_document() {
    assert!(Role::Owner.is_valid_for_document());
    assert!(Role::Editor.is_valid_for_document());
    assert!(Role::Viewer.is_valid_for_document());
    assert!(!Role::Admin.is_valid_for_document());
    assert!(!Role::Member.is_valid_for_document());
}

#[test]
fn test_valid_for_channel() {
    assert!(Role::Owner.is_valid_for_channel());
    assert!(!Role::Editor.is_valid_for_channel());
    assert!(!Role::Viewer.is_valid_for_channel());
    assert!(Role::Admin.is_valid_for_channel());
    assert!(Role::Member.is_valid_for_channel());
}

#[test]
fn test_serde() {
    let role = Role::Editor;
    let serialized = serde_json::to_string(&role).unwrap();
    assert_eq!(serialized, "\"editor\"");
    let deserialized: Role = serde_json::from_str(&serialized).unwrap();
    assert_eq!(role, deserialized);
}

#[test]
fn each_scope_keeps_its_own_grant_order() {
    assert!(Role::Owner.document_rank() > Role::Editor.document_rank());
    assert!(Role::Editor.document_rank() > Role::Viewer.document_rank());
    assert!(Role::Owner.organization_rank() > Role::Admin.organization_rank());
    assert!(Role::Admin.organization_rank() > Role::Member.organization_rank());
    // A role of the other scope has no rank, so it is never granted.
    for role in [Role::Admin, Role::Member] {
        assert_eq!(role.document_rank(), None);
    }
    for role in [Role::Editor, Role::Viewer] {
        assert_eq!(role.organization_rank(), None);
    }
}
