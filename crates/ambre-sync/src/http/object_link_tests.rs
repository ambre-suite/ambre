use super::{LinkRefusal, vet_object_link};

const PAGE: &str = "app.example.com";

/// `SYNC-360`, audit `W629`: a link of the store passes on `https` and a
/// public host. A plain scheme, a private or loopback host, a link with
/// credentials and a text with no host are refused, before any request.
#[test]
fn an_object_link_names_https_and_a_public_host() {
    assert_eq!(
        vet_object_link("https://store.example.com/b/o?X-Amz-Signature=1", PAGE),
        Ok(())
    );
    for (link, refusal) in [
        ("http://store.example.com/b/o", LinkRefusal::PlainScheme),
        ("https://127.0.0.1/b/o", LinkRefusal::PrivateHost),
        ("https://localhost:3900/b/o", LinkRefusal::PrivateHost),
        ("https://10.1.2.3/b/o", LinkRefusal::PrivateHost),
        ("https://192.168.1.1:9000/b/o", LinkRefusal::PrivateHost),
        ("https://169.254.169.254/latest", LinkRefusal::PrivateHost),
        ("https://[::1]/b/o", LinkRefusal::PrivateHost),
        ("https://[fd00::1]/b/o", LinkRefusal::PrivateHost),
        ("https://[::ffff:10.0.0.1]/b/o", LinkRefusal::PrivateHost),
        (
            "https://user:pass@store.example.com/b/o",
            LinkRefusal::Credentials,
        ),
        ("store.example.com/b/o", LinkRefusal::Malformed),
        ("https:///b/o", LinkRefusal::Malformed),
    ] {
        assert_eq!(vet_object_link(link, PAGE), Err(refusal), "{link}");
    }
}

/// A development stack serves the store on the host of the page, over plain
/// `http` and on the loopback. A link there passes: the relay serves the page,
/// so the link teaches it nothing.
#[test]
fn a_link_on_the_host_of_the_page_passes() {
    assert_eq!(
        vet_object_link("http://localhost:3900/b/o", "localhost:8080"),
        Ok(())
    );
    assert_eq!(
        vet_object_link("http://localhost:9000/b/o", "127.0.0.1:41234"),
        Ok(()),
        "a page on the loopback is a development stack"
    );
    assert_eq!(
        vet_object_link("http://localhost:3900/b/o", "app.example.com"),
        Err(LinkRefusal::PlainScheme)
    );
}

/// The text of a refusal is all the log keeps of the link, so each one names
/// its own reason.
#[test]
fn each_refusal_names_its_reason() {
    for (refusal, reason) in [
        (LinkRefusal::Malformed, "no address"),
        (LinkRefusal::Credentials, "credentials"),
        (LinkRefusal::PlainScheme, "not https"),
        (LinkRefusal::PrivateHost, "private host"),
    ] {
        assert!(refusal.to_string().contains(reason), "{refusal:?}");
    }
}

/// A store may sit at a public address with no name, and one next to a private
/// range is public. Each private range is refused at its bounds: loopback,
/// private, link-local, unspecified, broadcast and carrier NAT.
#[test]
fn a_public_address_passes_and_each_private_range_does_not() {
    let vet = |host: &str| vet_object_link(&format!("https://{host}/b/o"), PAGE);
    for host in [
        "203.0.113.7",
        "100.63.255.255",
        "100.128.0.0",
        "101.64.0.0",
        "[2001:db8::1]",
        "[fec0::1]",
        "[::ffff:203.0.113.7]",
    ] {
        assert_eq!(vet(host), Ok(()), "{host}");
    }
    for host in [
        "127.0.0.1",
        "172.16.0.1",
        "169.254.0.1",
        "0.0.0.0",
        "255.255.255.255",
        "100.64.0.0",
        "100.127.255.255",
        "[::1]",
        "[::]",
        "[fc00::1]",
        "[fdff::1]",
        "[fe80::1]",
        "[febf::1]",
        "[::ffff:127.0.0.1]",
    ] {
        assert_eq!(vet(host), Err(LinkRefusal::PrivateHost), "{host}");
    }
}
