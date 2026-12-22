use super::{Protocol, Version};

#[test]
fn test_new() {
    assert_eq!(Version::<Protocol>::try_new(0).unwrap().get(), 0);
    assert_eq!(Version::<Protocol>::try_new(127).unwrap().get(), 127);
    assert!(Version::<Protocol>::try_new(128).is_err());
    assert!(Version::<Protocol>::try_new(255).is_err());
}

#[test]
fn test_constants() {
    assert_eq!(Version::<Protocol>::MIN.get(), 0);
    assert_eq!(Version::<Protocol>::MAX.get(), 127);
    assert_eq!(Version::<Protocol>::V0.get(), 0);
    assert_eq!(Version::<Protocol>::V1.get(), 1);
    assert_eq!(Version::<Protocol>::CURRENT, Version::V10);
}

#[test]
fn test_compatible_with() {
    let v1 = Version::<Protocol>::try_new(1).unwrap();
    let v2 = Version::<Protocol>::try_new(2).unwrap();
    assert!(v1.compatible_with(v1));
    assert!(!v1.compatible_with(v2));
}

#[test]
fn test_serde() {
    let v = Version::<Protocol>::try_new(42).unwrap();
    let serialized = serde_json::to_string(&v).unwrap();
    assert_eq!(serialized, "42");
    let deserialized: Version<Protocol> = serde_json::from_str(&serialized).unwrap();
    assert_eq!(v, deserialized);
    assert_eq!(format!("{v:?}"), "Version(42)");
}
