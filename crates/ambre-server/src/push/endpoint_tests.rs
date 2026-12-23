use super::*;

// --- PUSH-005 ---

/// Each vendor's service is admitted, and its origin is the token audience.
#[test]
fn the_endpoint_of_each_browser_vendor_is_admitted() {
    let services = PushServices::standard();
    for text in [
        "https://fcm.googleapis.com/fcm/send/abc",
        "https://updates.push.services.mozilla.com/wpush/v2/abc",
        "https://web.push.apple.com/QGx",
        "https://wns2-par02p.notify.windows.com/w/?token=abc",
    ] {
        assert!(services.admit(text).is_ok(), "{text}");
    }
    let endpoint = services
        .admit("https://fcm.googleapis.com/fcm/send/abc")
        .expect("a listed endpoint");
    assert_eq!(endpoint.audience(), "https://fcm.googleapis.com");
}

/// An address off the list, off HTTPS, on another port, with a credential,
/// or behind a look-alike host is refused (`PUSH-005`).
#[test]
fn an_endpoint_outside_the_listed_services_is_refused() {
    let services = PushServices::standard();
    let refused = [
        (
            "http://fcm.googleapis.com/fcm/send/abc",
            EndpointRefusal::NotHttps,
        ),
        (
            "https://fcm.googleapis.com:8443/x",
            EndpointRefusal::NotHttps,
        ),
        (
            "https://user@fcm.googleapis.com/x",
            EndpointRefusal::NotHttps,
        ),
        ("https://169.254.169.254/latest", EndpointRefusal::Unlisted),
        ("https://localhost/x", EndpointRefusal::Unlisted),
        (
            "https://fcm.googleapis.com.evil.example/x",
            EndpointRefusal::Unlisted,
        ),
        ("https://evilpush.apple.com/x", EndpointRefusal::Unlisted),
        ("not a url", EndpointRefusal::NotUrl),
    ];
    for (text, refusal) in refused {
        assert_eq!(services.admit(text), Err(refusal), "{text}");
    }
    let long = format!(
        "https://fcm.googleapis.com/{}",
        "a".repeat(ENDPOINT_MAX_LEN)
    );
    assert_eq!(services.admit(&long), Err(EndpointRefusal::TooLong));
}

/// An operator's list replaces the standard one, and an empty one keeps it.
#[test]
fn an_operator_list_replaces_the_standard_services() {
    let own = PushServices::from_setting(Some(" push.example.org , .example.net"));
    assert!(own.admit("https://push.example.org/x").is_ok());
    assert!(own.admit("https://a.example.net/x").is_ok());
    assert!(own.admit("https://fcm.googleapis.com/x").is_err());
    assert_eq!(
        PushServices::from_setting(Some(" ")),
        PushServices::standard()
    );
    assert_eq!(PushServices::from_setting(None), PushServices::standard());
}
