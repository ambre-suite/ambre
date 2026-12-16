//! The address a presigned link may name (`SYNC-360`, audit `W629`).
//!
//! The relay mints every link to the object store, and the worker fetches it
//! from the network position of the user. A link to a loopback, intranet or
//! plain `http` address would make the browser a probe of the relay's choice.
//! So a link names `https` and a public host. A link on the host of the page
//! passes anyway. So does any link of a page served from a private host, which
//! only a development stack does.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// Why a link was refused before any request left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LinkRefusal {
    /// The text is no absolute address with a host.
    Malformed,
    /// The link carries a user name or a password before its host.
    Credentials,
    /// The link is not `https`, and its host is not the page's.
    PlainScheme,
    /// The host is a loopback, private, link-local or unspecified address,
    /// and not the page's.
    PrivateHost,
}

impl std::fmt::Display for LinkRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Malformed => "the object link is no address",
            Self::Credentials => "the object link carries credentials",
            Self::PlainScheme => "the object link is not https",
            Self::PrivateHost => "the object link names a private host",
        })
    }
}

/// Whether an address names a user before its host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UserPart {
    /// No user name and no password.
    Absent,
    /// A user name, a password or both, before an `@`.
    Present,
}

/// The parts of an address the rules read.
struct LinkParts<'a> {
    scheme: &'a str,
    /// The host, with no port and no brackets.
    host: &'a str,
    user: UserPart,
}

/// The parts of `link`, or `None` when it has no scheme or no host.
fn parts(link: &str) -> Option<LinkParts<'_>> {
    let (scheme, rest) = link.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    let (user, host_port) = match authority.rsplit_once('@') {
        Some((_, host_port)) => (UserPart::Present, host_port),
        None => (UserPart::Absent, authority),
    };
    let host = match host_port.strip_prefix('[') {
        Some(bracketed) => bracketed.split_once(']')?.0,
        None => host_port.split(':').next()?,
    };
    (!host.is_empty()).then_some(LinkParts { scheme, host, user })
}

/// Whether `host` names an address no public store sits at.
fn is_private(host: &str) -> bool {
    let lower = host.to_ascii_lowercase();
    if lower == "localhost" || lower.ends_with(".localhost") {
        return true;
    }
    match lower.parse::<IpAddr>() {
        Ok(IpAddr::V4(v4)) => private_v4(v4),
        Ok(IpAddr::V6(v6)) => private_v6(v6),
        Err(_) => false,
    }
}

fn private_v4(v4: Ipv4Addr) -> bool {
    v4.is_loopback()
        || v4.is_private()
        || v4.is_link_local()
        || v4.is_unspecified()
        || v4.is_broadcast()
        // 100.64.0.0/10, the shared space of carrier NAT.
        || (v4.octets()[0] == 100 && (v4.octets()[1] & 0xc0) == 64)
}

fn private_v6(v6: Ipv6Addr) -> bool {
    let first = v6.segments()[0];
    v6.is_loopback()
        || v6.is_unspecified()
        // fc00::/7, the unique local addresses.
        || (first & 0xfe00) == 0xfc00
        // fe80::/10, the link-local addresses.
        || (first & 0xffc0) == 0xfe80
        || v6.to_ipv4_mapped().is_some_and(private_v4)
}

/// Whether the worker may fetch or put `link`, from a page served at
/// `page_host`. A link on the page's own host passes whatever its scheme: the
/// relay serves the page, so it learns nothing new there. A page on a private
/// host is a development stack, whose store sits on the loopback too.
///
/// # Errors
///
/// The [`LinkRefusal`] that names the first rule the link breaks.
pub(crate) fn vet_object_link(link: &str, page_host: &str) -> Result<(), LinkRefusal> {
    let LinkParts { scheme, host, user } = parts(link).ok_or(LinkRefusal::Malformed)?;
    if user == UserPart::Present {
        return Err(LinkRefusal::Credentials);
    }
    let page = parts(&format!("x://{page_host}")).map(|parts| parts.host.to_ascii_lowercase());
    let same_host = page.as_deref() == Some(host.to_ascii_lowercase().as_str());
    if same_host || page.as_deref().is_some_and(is_private) {
        return Ok(());
    }
    if !scheme.eq_ignore_ascii_case("https") {
        return Err(LinkRefusal::PlainScheme);
    }
    if is_private(host) {
        return Err(LinkRefusal::PrivateHost);
    }
    Ok(())
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "object_link_tests.rs"]
mod tests;
