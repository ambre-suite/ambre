use super::*;

use p256::ecdsa::VerifyingKey;
use p256::ecdsa::signature::Verifier;

fn key_of(byte: u8) -> VapidKey {
    VapidKey::from_scalar(|scalar| {
        scalar.fill(byte);
        Ok(())
    })
    .expect("a scalar below the order")
}

/// The header carries an ES256 token that the public half it names verifies,
/// for the audience, the expiry and the subject it was asked for.
#[test]
fn the_header_carries_a_token_its_own_public_key_verifies() {
    let key = key_of(7);
    let subject = VapidSubject::parse("mailto:ops@example.org").expect("a mail subject");
    let header = key.authorization(
        "https://fcm.googleapis.com",
        &subject,
        ambre_core::Instant::new(1_900_000_000),
    );

    let rest = header.strip_prefix("vapid t=").expect("the vapid scheme");
    let (token, public) = rest.split_once(", k=").expect("the key parameter");
    assert_eq!(public, key.public_key());
    let (signed, signature) = token.rsplit_once('.').expect("a signed token");
    let (_, claims) = signed.split_once('.').expect("a header and claims");
    let claims: serde_json::Value =
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(claims).expect("base64url"))
            .expect("json claims");
    assert_eq!(claims["aud"], "https://fcm.googleapis.com");
    assert_eq!(claims["exp"], 1_900_000_000);
    assert_eq!(claims["sub"], "mailto:ops@example.org");

    let point = URL_SAFE_NO_PAD.decode(public).expect("base64url key");
    assert_eq!(point.len(), 65, "an uncompressed P-256 point");
    let verifying = VerifyingKey::from_sec1_bytes(&point).expect("a point on the curve");
    let signature = p256::ecdsa::Signature::from_slice(
        &URL_SAFE_NO_PAD
            .decode(signature)
            .expect("base64url signature"),
    )
    .expect("64 bytes of r and s");
    assert!(verifying.verify(signed.as_bytes(), &signature).is_ok());
}

/// A zero scalar and a subject that names no contact are refused, and the
/// debug form prints the public half alone.
#[test]
fn a_key_or_a_subject_that_names_nothing_is_refused() {
    assert_eq!(
        VapidKey::from_scalar(|_| Ok(())).err(),
        Some(VapidRefusal::NotScalar)
    );
    assert_eq!(
        VapidKey::from_scalar(|scalar| {
            scalar.fill(0xff);
            Ok(())
        })
        .err(),
        Some(VapidRefusal::NotScalar)
    );
    for text in ["", "ops@example.org", "http://example.org", "mailto:"] {
        assert_eq!(
            VapidSubject::parse(text),
            Err(VapidRefusal::Subject),
            "{text}"
        );
    }
    assert!(VapidSubject::parse("https://ambre.example.org").is_ok());
    let key = key_of(9);
    assert_eq!(
        format!("{key:?}"),
        format!("VapidKey({})", key.public_key())
    );
}

/// Two draws give two keys.
#[test]
fn a_drawn_key_is_fresh() {
    let a = VapidKey::generate().expect("randomness");
    let b = VapidKey::generate().expect("randomness");
    assert_ne!(a.public_key(), b.public_key());
}
