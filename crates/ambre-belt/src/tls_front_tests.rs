use super::*;
use ml_kem::{EncapsulationKey, TryKeyInit};

/// `SRV-402`: the client side of the hybrid group meets a server side built
/// from the same two primitives, and both hold one secret.
#[test]
fn the_hybrid_group_agrees_with_a_server_of_the_same_layout() {
    let client = HYBRID.start().expect("a client share");
    let share = client.pub_key().to_vec();
    assert_eq!(share.len(), 1184 + X25519_KEY);
    assert_eq!(client.group(), NamedGroup::X25519MLKEM768);

    let (ek, x) = share.split_at(1184);
    let ek = EncapsulationKey::<MlKem768>::new_from_slice(ek).expect("an encapsulation key");
    let (ciphertext, kem) = ek.encapsulate_deterministic(&[7u8; 32].into());
    let server = x25519_dalek::StaticSecret::from([9u8; X25519_KEY]);
    let x: [u8; X25519_KEY] = x.try_into().expect("an X25519 key");
    let ecdh = server.diffie_hellman(&x25519_dalek::PublicKey::from(x));
    let mut reply = ciphertext.to_vec();
    reply.extend_from_slice(x25519_dalek::PublicKey::from(&server).as_bytes());

    let secret = client.complete(&reply).expect("a shared secret");
    let mut wanted = kem.to_vec();
    wanted.extend_from_slice(ecdh.as_bytes());
    assert_eq!(secret.secret_bytes(), wanted.as_slice());
}

/// `SRV-402`: a server share of another length is refused.
#[test]
fn a_server_share_of_another_length_is_refused() {
    let client = HYBRID.start().expect("a client share");
    assert!(client.complete(&[0u8; X25519_KEY]).is_err());
}

/// `SRV-402`, audit `PQ-07`: the web front of the stack under test negotiates
/// `X25519MLKEM768` with a client that offers it alone (`just chart-test`).
#[test]
#[ignore = "needs the self-hosted stack; run just chart-test"]
fn the_web_front_negotiates_the_hybrid_group() {
    let origin =
        std::env::var("SELFHOST_ORIGIN").unwrap_or_else(|_| "https://localhost".to_owned());
    let host = origin.trim_start_matches("https://").trim_end_matches('/');
    let group = negotiated_group(host, 443).expect("a handshake");
    assert_eq!(group, NamedGroup::X25519MLKEM768);
}
