use super::ProviderUrls;
use crate::Opaque;

#[test]
fn a_provider_address_prints_no_byte_and_serializes_as_its_text() {
    let url = Opaque::<ProviderUrls>::new("https://idp.test/auth?state=s");
    assert_eq!(format!("{url:?}"), "ProviderUrl(29 bytes)");
    assert_eq!(
        serde_json::to_string(&url).unwrap(),
        "\"https://idp.test/auth?state=s\""
    );
}
