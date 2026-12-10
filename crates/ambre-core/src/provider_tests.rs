use super::OidcProvider;

/// A provider reads back from its word, and a word that could reach
/// another relay route names no provider.
#[test]
fn a_provider_parses_from_its_word_alone() {
    for provider in OidcProvider::ALL {
        assert_eq!(OidcProvider::parse(provider.as_str()), Some(provider));
    }
    for bad in [
        "",
        "Google",
        "OIDC",
        "../keys/master",
        "google/x",
        "dev",
        "gitlab",
    ] {
        assert_eq!(OidcProvider::parse(bad), None, "{bad:?} was accepted");
    }
}

/// `CHROME-139`: each provider names the one host of its authorization
/// endpoint, the host its discovery document publishes. The provider the
/// deployment names pins none here: the client build names its issuer.
#[test]
fn each_provider_pins_the_host_of_its_authorization_endpoint() {
    assert_eq!(
        OidcProvider::ALL.map(OidcProvider::authorization_host),
        [Some("accounts.google.com"), None]
    );
}
