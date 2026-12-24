use super::*;
use crate::http::scripted::{Scripted, session};

fn root() -> crate::http::Url<crate::http::ApiRoot> {
    crate::http::Url::<crate::http::ApiRoot>::of(
        crate::http::UrlScheme::Https,
        &crate::http::Url::<crate::http::RelayHost>::new("relay.test".to_owned()),
    )
}

const NEW_PASSPHRASE: &str = "anchovy glider ruckus tadpole";

fn new_passphrase() -> ambre_core::Confidential<ambre_core::Passphrase> {
    ambre_core::Confidential::<ambre_core::Passphrase>::new(NEW_PASSPHRASE.to_owned())
}

/// The seed of the first BIP39 vector, read back from its words.
fn recovered_seed() -> MasterSeed {
    let words = ambre_core::Confidential::<ambre_core::RecoveryWords>::new(format!(
        "{}art",
        "abandon ".repeat(23)
    ));
    MasterSeed::from_recovery_words(&words).expect("valid words")
}

fn signing_pubkey(seed: &MasterSeed) -> ambre_core::FixedBytes<ambre_core::PublicKey> {
    ambre_core::FixedBytes::from_array(seed.derive_signing_key().verifying_key().to_bytes())
}

/// The master material the relay answers, under the signing key `signer`.
fn stored(signer: Option<ambre_core::FixedBytes<ambre_core::PublicKey>>) -> serde_json::Value {
    serde_json::json!({
        "master_key_enc": ambre_core::Encoded::<ambre_core::WrappedMasterKey>::new(vec![1; 73]),
        "master_key_salt": stored_salt(),
        "signing_pubkey": signer,
        "exchange_pubkey": null,
    })
}

/// The salt of the master material `stored` answers.
fn stored_salt() -> ambre_core::FixedBytes<ambre_core::MasterKeySalt> {
    ambre_core::FixedBytes::from_array([2; 32])
}

/// The names of the fields of the JSON object `value`, sorted.
fn fields_of(value: &serde_json::Value) -> Vec<&str> {
    let mut fields: Vec<&str> = value
        .as_object()
        .expect("an object")
        .keys()
        .map(String::as_str)
        .collect();
    fields.sort_unstable();
    fields
}

/// `SYNC-254`: the re-seal `body` names the seal salted `replaces`, and
/// the signing key of `seed` signs it, as the relay verifies it.
fn assert_proves(body: &serde_json::Value, seed: &MasterSeed, replaces: &serde_json::Value) {
    assert_eq!(&body["replaces"], replaces);
    let rotation: MasterRotation = serde_json::from_value(body.clone()).expect("a rotation");
    let key =
        ed25519_dalek::VerifyingKey::from_bytes(signing_pubkey(seed).as_array()).expect("a key");
    let signature = ed25519_dalek::Signature::from_bytes(rotation.signature.as_array());
    assert!(
        key.verify_strict(rotation.transcript().as_bytes(), &signature)
            .is_ok()
    );
    // Another key does not sign it.
    let other =
        ed25519_dalek::VerifyingKey::from_bytes(signing_pubkey(&MasterSeed::generate()).as_array())
            .expect("a key");
    assert!(
        other
            .verify_strict(rotation.transcript().as_bytes(), &signature)
            .is_err()
    );
}

/// `SYNC-248`, `SYNC-254`: a recovery reads the account, then writes the
/// seed sealed under the new passphrase. The write holds the sealed seed,
/// its salt and the proof the seed's signing key signed over the seal it
/// replaces. The unlock path opens it under the new passphrase.
#[tokio::test]
async fn a_recovery_re_seals_the_seed_that_a_later_unlock_opens() {
    let seed = recovered_seed();
    let transport = Scripted::new([
        Ok((200, stored(Some(signing_pubkey(&seed))))),
        Ok((200, serde_json::json!({ "status": "rotated" }))),
    ]);
    let auth = session("access-1", "refresh-1");
    let chosen = ambre_crypto::strength::ChosenPassphrase::check(new_passphrase()).expect("strong");

    let outcome = reseal_recovered_seed(&transport, &auth, &root(), &seed, &chosen).await;
    assert!(outcome.is_ok());
    assert_eq!(
        transport.calls(),
        [
            (
                http::Method::Get,
                "https://relay.test/api/keys/master".to_owned()
            ),
            (
                http::Method::Put,
                "https://relay.test/api/keys/master/rotate".to_owned()
            ),
        ]
    );

    let sent = transport.sent.borrow();
    let body: serde_json::Value =
        serde_json::from_slice(sent[1].body.as_ref().expect("a body").1.as_bytes()).expect("json");
    assert_eq!(fields_of(&body), ["replaces", "sealed", "signature"]);
    assert_eq!(
        fields_of(&body["sealed"]),
        ["master_key_enc", "master_key_salt"]
    );
    assert_proves(&body, &seed, &serde_json::json!(stored_salt()));

    // The unlock reads the stored material through `open_stored_seed`.
    let resealed = http::MasterKeyResponse {
        signing_pubkey: Some(signing_pubkey(&seed)),
        ..serde_json::from_value(body["sealed"].clone()).expect("material")
    };

    let opened = open_stored_seed(&resealed, &new_passphrase()).expect("the unlock opens");
    assert_eq!(signing_pubkey(&opened), signing_pubkey(&seed));
    let wrong = ambre_core::Confidential::<ambre_core::Passphrase>::new("not it".to_owned());
    assert!(matches!(
        open_stored_seed(&resealed, &wrong),
        Err(AuthFailure::BadPassphrase)
    ));
}

/// `SYNC-249`: words whose seed is not the account's, and an account that
/// holds no key, draw the refusal after the one read. Nothing is written.
#[tokio::test]
async fn recovery_words_of_another_account_write_nothing() {
    let seed = recovered_seed();
    for signer in [Some(signing_pubkey(&MasterSeed::generate())), None] {
        let transport = Scripted::new([
            Ok((200, stored(signer))),
            Ok((200, serde_json::json!({ "status": "rotated" }))),
        ]);
        let auth = session("access-1", "refresh-1");
        let chosen =
            ambre_crypto::strength::ChosenPassphrase::check(new_passphrase()).expect("strong");

        let outcome = reseal_recovered_seed(&transport, &auth, &root(), &seed, &chosen).await;
        assert!(matches!(
            outcome,
            Err(KeyWriteFailure::Auth(AuthFailure::ForeignRecoveryWords))
        ));
        assert_eq!(
            transport.calls(),
            [(
                http::Method::Get,
                "https://relay.test/api/keys/master".to_owned()
            )]
        );
    }
}

/// `SYNC-293`: a recovery re-seals, then reads who the account is under
/// the pair the session holds, so the session opens on the recovered seed.
/// A refused re-seal reads no identity.
#[tokio::test]
async fn a_recovery_reads_the_identity_its_session_opens_with() {
    let seed = recovered_seed();
    let user = "77777777-7777-7777-7777-777777777777";
    let transport = Scripted::new([
        Ok((200, stored(Some(signing_pubkey(&seed))))),
        Ok((200, serde_json::json!({ "status": "rotated" }))),
        Ok((
            200,
            serde_json::json!({
                "user_id": user,
                "display_name": "Ada",
                "email": "ada@example.org",
            }),
        )),
    ]);
    let auth = session("access-1", "refresh-1");
    let chosen = ambre_crypto::strength::ChosenPassphrase::check(new_passphrase()).expect("strong");
    let Ok(me) = recover_session(&transport, &auth, &root(), &seed, &chosen).await else {
        panic!("the recovery read no identity");
    };
    assert_eq!(me.user_id.to_string(), user);
    assert_eq!(me.display_name.as_str(), "Ada");
    let calls: Vec<String> = transport.calls().into_iter().map(|(_, url)| url).collect();
    assert_eq!(
        calls,
        [
            "https://relay.test/api/keys/master",
            "https://relay.test/api/keys/master/rotate",
            "https://relay.test/api/auth/me",
        ]
    );

    let transport = Scripted::new([
        Ok((200, stored(Some(signing_pubkey(&seed))))),
        Ok((409, serde_json::json!({ "code": "CONFLICT" }))),
    ]);
    let outcome = recover_session(&transport, &auth, &root(), &seed, &chosen).await;
    assert!(matches!(
        outcome,
        Err(KeyWriteFailure::Auth(AuthFailure::StaleReseal))
    ));
    assert_eq!(transport.calls().len(), 2, "a refused re-seal read on");
}

/// `SYNC-295`: a re-seal the relay refuses as stale, after a recovery or
/// a passphrase change, draws a refusal of its own on the bus. Another
/// refusal of the write stays an HTTP failure.
#[tokio::test]
async fn a_stale_re_seal_is_refused_as_stale() {
    let chosen = ambre_crypto::strength::ChosenPassphrase::check(new_passphrase()).expect("strong");
    let auth = session("access-1", "refresh-1");
    let conflict = || -> Result<(u16, serde_json::Value), String> {
        Ok((409, serde_json::json!({ "code": "CONFLICT" })))
    };

    let seed = recovered_seed();
    let transport = Scripted::new([Ok((200, stored(Some(signing_pubkey(&seed))))), conflict()]);
    let recovered = reseal_recovered_seed(&transport, &auth, &root(), &seed, &chosen).await;

    let seed = MasterSeed::generate();
    let transport = Scripted::new([Ok((200, sealed_under_current(&seed))), conflict()]);
    let changed =
        reseal_changed_passphrase(&transport, &auth, &root(), &current_passphrase(), &chosen).await;

    for outcome in [recovered, changed] {
        let Err(failure) = outcome else {
            panic!("a stale re-seal succeeded");
        };
        assert!(matches!(
            reseal_refused(failure),
            LogicEvent::AuthError {
                cause: AuthFailure::StaleReseal
            }
        ));
    }
    assert_eq!(
        AuthFailure::StaleReseal.passphrase_verdict(),
        ambre_bus::PassphraseVerdict::Other,
        "a stale seal blames the passphrase"
    );
    assert_eq!(format!("{:?}", AuthFailure::StaleReseal), "StaleReseal");

    let transport = Scripted::new([
        Ok((200, sealed_under_current(&seed))),
        Ok((500, serde_json::json!({ "code": "INTERNAL_ERROR" }))),
    ]);
    let failed =
        reseal_changed_passphrase(&transport, &auth, &root(), &current_passphrase(), &chosen).await;
    assert!(matches!(failed, Err(KeyWriteFailure::Http(_))));
}

const CURRENT_PASSPHRASE: &str = "pelican harbor voltage minnow";

fn current_passphrase() -> ambre_core::Confidential<ambre_core::Passphrase> {
    ambre_core::Confidential::<ambre_core::Passphrase>::new(CURRENT_PASSPHRASE.to_owned())
}

/// The master material the relay answers for `seed`, sealed under the
/// current passphrase through the seal of the setup.
fn sealed_under_current(seed: &MasterSeed) -> serde_json::Value {
    let chosen =
        ambre_crypto::strength::ChosenPassphrase::check(current_passphrase()).expect("strong");
    let mut material =
        serde_json::to_value(seal_seed(seed, &chosen).expect("sealed")).expect("json");
    material["signing_pubkey"] = serde_json::to_value(signing_pubkey(seed)).expect("json");
    material["exchange_pubkey"] = serde_json::Value::Null;
    material["xwing_pubkey"] =
        serde_json::to_value(seed.derive_xwing_key().public_key()).expect("json");
    material["mldsa_pubkey"] =
        serde_json::to_value(seed.derive_mldsa_key().public_key()).expect("json");
    material
}

/// `SYNC-251`, `SYNC-253`, `SYNC-254`: a change opens the seed under the
/// current passphrase. It then writes the seed sealed under the new one
/// and a fresh salt, with the proof over the seal it replaces. The unlock path opens the write under the new passphrase
/// alone.
#[tokio::test]
async fn a_passphrase_change_re_seals_the_seed_that_a_later_unlock_opens() {
    let seed = MasterSeed::generate();
    let before = sealed_under_current(&seed);
    let transport = Scripted::new([
        Ok((200, before.clone())),
        Ok((200, serde_json::json!({ "status": "rotated" }))),
    ]);
    let auth = session("access-1", "refresh-1");
    let chosen = ambre_crypto::strength::ChosenPassphrase::check(new_passphrase()).expect("strong");

    let outcome =
        reseal_changed_passphrase(&transport, &auth, &root(), &current_passphrase(), &chosen).await;
    assert!(outcome.is_ok());
    assert_eq!(
        transport.calls(),
        [
            (
                http::Method::Get,
                "https://relay.test/api/keys/master".to_owned()
            ),
            (
                http::Method::Put,
                "https://relay.test/api/keys/master/rotate".to_owned()
            ),
        ]
    );

    let sent = transport.sent.borrow();
    let body: serde_json::Value =
        serde_json::from_slice(sent[1].body.as_ref().expect("a body").1.as_bytes()).expect("json");
    assert_eq!(fields_of(&body), ["replaces", "sealed", "signature"]);
    assert_eq!(
        fields_of(&body["sealed"]),
        ["master_key_enc", "master_key_salt"]
    );
    assert_ne!(body["sealed"]["master_key_salt"], before["master_key_salt"]);
    assert_proves(&body, &seed, &before["master_key_salt"]);

    // The unlock reads the stored material through `open_stored_seed`.
    let resealed = http::MasterKeyResponse {
        signing_pubkey: Some(signing_pubkey(&seed)),
        ..serde_json::from_value(body["sealed"].clone()).expect("material")
    };
    let opened = open_stored_seed(&resealed, &new_passphrase()).expect("the unlock opens");
    assert_eq!(signing_pubkey(&opened), signing_pubkey(&seed));
    assert!(matches!(
        open_stored_seed(&resealed, &current_passphrase()),
        Err(AuthFailure::BadPassphrase)
    ));
}

/// `SYNC-270`: an unlock only reads. Stored keys open after two reads; an
/// account that owes its keys hears a setup owed after one read. Neither
/// unlock writes a key to the relay.
#[tokio::test]
async fn an_unlock_opens_stored_keys_and_creates_none() {
    let seed = MasterSeed::generate();
    let user = "66666666-6666-6666-6666-666666666666";
    let transport = Scripted::new([
        Ok((200, sealed_under_current(&seed))),
        Ok((
            200,
            serde_json::json!({
                "user_id": user,
                "display_name": "Ada",
                "email": "ada@example.org",
            }),
        )),
    ]);
    let auth = session("access-1", "refresh-1");
    let Ok(OpenedKeys { master_seed, me }) =
        open_keys(&transport, &auth, &root(), &current_passphrase()).await
    else {
        panic!("the unlock did not open the stored keys");
    };
    assert_eq!(signing_pubkey(&master_seed), signing_pubkey(&seed));
    assert_eq!(me.user_id.to_string(), user);
    let reads = [
        (
            http::Method::Get,
            "https://relay.test/api/keys/master".to_owned(),
        ),
        (
            http::Method::Get,
            "https://relay.test/api/auth/me".to_owned(),
        ),
    ];
    assert_eq!(transport.calls(), reads);

    let owed = serde_json::json!({
        "master_key_enc": null,
        "master_key_salt": null,
        "signing_pubkey": null,
        "exchange_pubkey": null,
    });
    let transport = Scripted::new([Ok((200, owed))]);
    let outcome = open_keys(&transport, &auth, &root(), &current_passphrase()).await;
    assert!(matches!(outcome, Err(UnlockFailure::SetupOwed)));
    assert_eq!(transport.calls(), reads[..1]);
}

/// `SYNC-370`: an account the relay holds with no post-quantum key registers
/// the two its seed derives at the unlock. A proof of its signing key over
/// the account and the four keys rides along. A store the relay refuses
/// still unlocks.
#[tokio::test]
async fn an_unlock_registers_the_post_quantum_keys_of_an_older_account() {
    let seed = MasterSeed::generate();
    let user = "66666666-6666-6666-6666-666666666666";
    let mut legacy = sealed_under_current(&seed);
    legacy["xwing_pubkey"] = serde_json::Value::Null;
    legacy["mldsa_pubkey"] = serde_json::Value::Null;
    let me = serde_json::json!({
        "user_id": user,
        "display_name": "Ada",
        "email": "ada@example.org",
    });
    for (answer, status) in [
        (serde_json::json!({ "status": "stored" }), 200),
        (serde_json::json!({ "error": "CONFLICT" }), 409),
    ] {
        let transport = Scripted::new([
            Ok((200, legacy.clone())),
            Ok((200, me.clone())),
            Ok((status, answer)),
        ]);
        let auth = session("access-1", "refresh-1");
        let Ok(OpenedKeys { master_seed, .. }) =
            open_keys(&transport, &auth, &root(), &current_passphrase()).await
        else {
            panic!("the unlock did not open the stored keys");
        };
        assert_eq!(signing_pubkey(&master_seed), signing_pubkey(&seed));
        let calls = transport.calls();
        assert_eq!(
            calls[2],
            (
                http::Method::Put,
                "https://relay.test/api/keys/post-quantum".to_owned()
            )
        );
        let sent = transport.sent.borrow();
        let body: serde_json::Value =
            serde_json::from_slice(sent[2].body.as_ref().expect("a body").1.as_bytes())
                .expect("json");
        assert_eq!(
            fields_of(&body),
            ["mldsa_pubkey", "signature", "xwing_pubkey"]
        );
        let xwing = seed.derive_xwing_key().public_key();
        let mldsa = seed.derive_mldsa_key().public_key();
        assert_eq!(body["xwing_pubkey"], serde_json::to_value(xwing).unwrap());
        assert_eq!(body["mldsa_pubkey"], serde_json::to_value(mldsa).unwrap());
        let account = Id::<User>::parse_str(user).unwrap();
        let transcript = ambre_protocol::key_registration::registration_transcript(
            &account,
            ambre_protocol::key_registration::RegisteredKeys {
                signing: &signing_pubkey(&seed),
                exchange: &crate::sharing::own_exchange_key(&seed.derive_exchange_key()),
                xwing: &xwing,
                mldsa: &mldsa,
            },
        );
        let signature: ambre_core::FixedBytes<ambre_core::Signature> =
            serde_json::from_value(body["signature"].clone()).expect("a signature");
        let key = ed25519_dalek::VerifyingKey::from_bytes(signing_pubkey(&seed).as_array())
            .expect("a key");
        key.verify_strict(
            transcript.as_bytes(),
            &ed25519_dalek::Signature::from_bytes(signature.as_array()),
        )
        .expect("the proof verifies");
    }
}

/// An account that holds one post-quantum key of the two registers both at the
/// unlock, whichever is missing. A member needs the two to be invited.
#[tokio::test]
async fn an_unlock_registers_the_keys_of_an_account_that_misses_one() {
    let seed = MasterSeed::generate();
    for missing in ["xwing_pubkey", "mldsa_pubkey"] {
        let mut stored = sealed_under_current(&seed);
        stored[missing] = serde_json::Value::Null;
        let transport = Scripted::new([
            Ok((200, stored)),
            Ok((
                200,
                serde_json::json!({
                    "user_id": "66666666-6666-6666-6666-666666666666",
                    "display_name": "Ada",
                    "email": "ada@example.org",
                }),
            )),
            Ok((200, serde_json::json!({ "status": "stored" }))),
        ]);
        let auth = session("access-1", "refresh-1");
        let opened = open_keys(&transport, &auth, &root(), &current_passphrase()).await;
        assert!(opened.is_ok());
        let calls = transport.calls();
        let last = calls.last().map(|(method, _)| *method);
        assert_eq!(last, Some(http::Method::Put), "{missing}");
    }
}

/// `SYNC-252`: a current passphrase that does not open the stored seed,
/// and an account that owes its setup, draw the refusal after the one
/// read. Nothing is written.
#[tokio::test]
async fn a_wrong_current_passphrase_writes_nothing() {
    let seed = MasterSeed::generate();
    let owed = serde_json::json!({
        "master_key_enc": null,
        "master_key_salt": null,
        "signing_pubkey": null,
        "exchange_pubkey": null,
    });
    for (material, refusal) in [
        (sealed_under_current(&seed), AuthFailure::BadPassphrase),
        (owed, AuthFailure::CorruptAccount),
    ] {
        let transport = Scripted::new([
            Ok((200, material)),
            Ok((200, serde_json::json!({ "status": "rotated" }))),
        ]);
        let auth = session("access-1", "refresh-1");
        let chosen =
            ambre_crypto::strength::ChosenPassphrase::check(new_passphrase()).expect("strong");

        let outcome =
            reseal_changed_passphrase(&transport, &auth, &root(), &new_passphrase(), &chosen).await;
        assert!(
            matches!(&outcome, Err(KeyWriteFailure::Auth(cause)) if *cause == refusal),
            "{refusal:?}"
        );
        assert_eq!(
            transport.calls(),
            [(
                http::Method::Get,
                "https://relay.test/api/keys/master".to_owned()
            )],
            "{refusal:?}"
        );
    }
}

/// `SYNC-255`, `SYNC-256`: the first store of a signed-in account writes
/// one body under the held pair. The body holds the sealed seed, its salt
/// and the two public keys. The identity is then read under the pair the
/// relay bound to the new key, and a later unlock opens the stored seed.
#[tokio::test]
async fn a_key_setup_stores_a_seed_that_a_later_unlock_opens() {
    let seed = MasterSeed::generate();
    let user = "55555555-5555-5555-5555-555555555555";
    let transport = Scripted::new([
        Ok((
            200,
            serde_json::json!({
                "status": "stored",
                "access_token": "access-2",
                "refresh_token": "refresh-2",
                "access_expires_in": 900,
            }),
        )),
        Ok((
            200,
            serde_json::json!({
                "user_id": user,
                "display_name": "Ada",
                "email": "ada@example.org",
            }),
        )),
    ]);
    let auth = session("access-1", "refresh-1");
    let chosen = ambre_crypto::strength::ChosenPassphrase::check(new_passphrase()).expect("strong");
    let account = Id::<User>::parse_str(user).expect("an id");
    let keys = NewKeys {
        account,
        master_seed: seed,
        passphrase: &chosen,
        typed: &new_passphrase(),
    };

    // The seed comes back with the answer: it is the seed the relay holds.
    let Ok(StoredKeys {
        master_seed: seed,
        tokens,
        me,
    }) = store_new_keys(&transport, &auth, &root(), keys).await
    else {
        panic!("the setup did not land");
    };
    assert_eq!(
        transport.calls(),
        [
            (
                http::Method::Put,
                "https://relay.test/api/keys/master".to_owned()
            ),
            (
                http::Method::Get,
                "https://relay.test/api/auth/me".to_owned()
            ),
        ]
    );
    let sent = transport.sent.borrow();
    let bearer = |at: usize| {
        sent[at]
            .bearer
            .as_ref()
            .map(|token| token.secret().expose().clone())
    };
    assert_eq!(bearer(0).as_deref(), Some("access-1"), "the store");
    assert_eq!(bearer(1).as_deref(), Some("access-2"), "the identity");
    assert_eq!(tokens.access_token().secret().expose(), "access-2");
    assert_eq!(me.display_name.as_str(), "Ada");
    assert_eq!(me.user_id.to_string(), user);

    let body: serde_json::Value =
        serde_json::from_slice(sent[0].body.as_ref().expect("a body").1.as_bytes()).expect("json");
    let mut fields: Vec<&str> = body
        .as_object()
        .expect("an object")
        .keys()
        .map(String::as_str)
        .collect();
    fields.sort_unstable();
    assert_eq!(
        fields,
        [
            "exchange_pubkey",
            "master_key_enc",
            "master_key_salt",
            "mldsa_pubkey",
            "signature",
            "signing_pubkey",
            "xwing_pubkey"
        ]
    );
    let stored: http::MasterKeyResponse = serde_json::from_value(body.clone()).expect("material");
    assert_eq!(stored.signing_pubkey, Some(signing_pubkey(&seed)));
    // `SRV-294`: the signing key of the seed signs the account and the
    // four keys, as the relay verifies it.
    let exchange_key: ambre_core::FixedBytes<ambre_core::ExchangePublicKey> =
        serde_json::from_value(body["exchange_pubkey"].clone()).expect("a key");
    // `SYNC-344`: the two post-quantum keys are the ones the seed derives.
    let xwing: ambre_core::FixedBytes<ambre_core::XWingPublicKey> =
        serde_json::from_value(body["xwing_pubkey"].clone()).expect("an X-Wing key");
    let mldsa: ambre_core::FixedBytes<ambre_core::MlDsaPublicKey> =
        serde_json::from_value(body["mldsa_pubkey"].clone()).expect("an ML-DSA key");
    assert_eq!(xwing, seed.derive_xwing_key().public_key());
    assert_eq!(mldsa, seed.derive_mldsa_key().public_key());
    let proof: ambre_core::FixedBytes<ambre_core::Signature> =
        serde_json::from_value(body["signature"].clone()).expect("a signature");
    let transcript = ambre_protocol::key_registration::registration_transcript(
        &account,
        ambre_protocol::key_registration::RegisteredKeys {
            signing: &signing_pubkey(&seed),
            exchange: &exchange_key,
            xwing: &xwing,
            mldsa: &mldsa,
        },
    );
    let key =
        ed25519_dalek::VerifyingKey::from_bytes(signing_pubkey(&seed).as_array()).expect("a key");
    let signature = ed25519_dalek::Signature::from_bytes(proof.as_array());
    assert!(key.verify_strict(transcript.as_bytes(), &signature).is_ok());
    let opened = open_stored_seed(&stored, &new_passphrase()).expect("the unlock opens");
    assert_eq!(signing_pubkey(&opened), signing_pubkey(&seed));
    let exchange: ambre_core::FixedBytes<ambre_core::ExchangePublicKey> =
        serde_json::from_value(body["exchange_pubkey"].clone()).expect("a key");
    assert_eq!(
        exchange,
        crate::sharing::own_exchange_key(&seed.derive_exchange_key())
    );
}

/// A first key store of a new seed, sealed under `chosen`.
fn new_keys<'a>(
    chosen: &'a ambre_crypto::strength::ChosenPassphrase,
    typed: &'a ambre_core::Confidential<ambre_core::Passphrase>,
) -> NewKeys<'a> {
    NewKeys {
        account: Id::<User>::mint(),
        master_seed: MasterSeed::generate(),
        passphrase: chosen,
        typed,
    }
}

/// A store the relay refuses ends the setup with its error, and reads no
/// identity.
#[tokio::test]
async fn a_refused_key_store_reads_no_identity() {
    let transport = Scripted::new([Ok((500, serde_json::json!({ "code": "INTERNAL" })))]);
    let auth = session("access-1", "refresh-1");
    let chosen = ambre_crypto::strength::ChosenPassphrase::check(new_passphrase()).expect("strong");
    let typed = new_passphrase();
    let outcome = store_new_keys(&transport, &auth, &root(), new_keys(&chosen, &typed)).await;
    assert!(matches!(outcome, Err(KeyWriteFailure::Http(_))));
    assert_eq!(transport.calls().len(), 1);
}

/// The master material of a seed `seed` sealed under the passphrase
/// `typed`, as the relay answers it.
fn sealed_material(seed: &MasterSeed, typed: &str) -> serde_json::Value {
    let chosen = ambre_crypto::strength::ChosenPassphrase::check(ambre_core::Confidential::<
        ambre_core::Passphrase,
    >::new(typed.to_owned()))
    .expect("strong");
    let sealed = seal_seed(seed, &chosen).expect("sealed");
    serde_json::json!({
        "master_key_enc": sealed.master_key_enc,
        "master_key_salt": sealed.master_key_salt,
        "signing_pubkey": signing_pubkey(seed),
        "exchange_pubkey": crate::sharing::own_exchange_key(&seed.derive_exchange_key()),
    })
}

/// `SYNC-296`: a second store, sent after a first one landed, answers
/// with the keys the relay holds. The worker opens the stored seed under
/// the typed passphrase, renews the pair so it carries the registered key,
/// and reads the identity under it. It writes nothing more, and announces
/// the stored seed, never the one it sealed.
#[tokio::test]
async fn a_second_key_store_answers_the_keys_the_relay_holds() {
    let first = MasterSeed::generate();
    let user = "66666666-6666-6666-6666-666666666666";
    let transport = Scripted::new([
        Ok((409, serde_json::json!({ "code": "CONFLICT" }))),
        Ok((200, sealed_material(&first, NEW_PASSPHRASE))),
        Ok((200, crate::http::scripted::renewed("access-2"))),
        Ok((
            200,
            serde_json::json!({
                "user_id": user,
                "display_name": "Ada",
                "email": "ada@example.org",
            }),
        )),
    ]);
    let auth = session("access-1", "refresh-1");
    let chosen = ambre_crypto::strength::ChosenPassphrase::check(new_passphrase()).expect("strong");
    let typed = new_passphrase();

    let Ok(StoredKeys {
        master_seed,
        tokens,
        me,
    }) = store_new_keys(&transport, &auth, &root(), new_keys(&chosen, &typed)).await
    else {
        panic!("the second store did not answer the held keys");
    };
    assert_eq!(signing_pubkey(&master_seed), signing_pubkey(&first));
    assert_eq!(tokens.access_token().secret().expose(), "access-2");
    assert_eq!(me.user_id.to_string(), user);
    assert_eq!(
        transport.calls(),
        [
            (
                http::Method::Put,
                "https://relay.test/api/keys/master".to_owned()
            ),
            (
                http::Method::Get,
                "https://relay.test/api/keys/master".to_owned()
            ),
            (
                http::Method::Post,
                "https://relay.test/api/auth/refresh".to_owned()
            ),
            (
                http::Method::Get,
                "https://relay.test/api/auth/me".to_owned()
            ),
        ]
    );
}

/// `SYNC-296`: a second store under a passphrase that does not open the
/// stored seed fails as a wrong passphrase. It renews nothing and writes
/// nothing more. A conflict on an account that still owes its keys fails
/// with the refusal.
#[tokio::test]
async fn a_second_key_store_under_another_passphrase_opens_nothing() {
    let transport = Scripted::new([
        Ok((409, serde_json::json!({ "code": "CONFLICT" }))),
        Ok((
            200,
            sealed_material(
                &MasterSeed::generate(),
                "violet-harbor-quietly-folds-ninety-kites",
            ),
        )),
    ]);
    let auth = session("access-1", "refresh-1");
    let chosen = ambre_crypto::strength::ChosenPassphrase::check(new_passphrase()).expect("strong");
    let typed = new_passphrase();
    let outcome = store_new_keys(&transport, &auth, &root(), new_keys(&chosen, &typed)).await;
    assert!(matches!(
        outcome,
        Err(KeyWriteFailure::Auth(AuthFailure::BadPassphrase))
    ));
    assert_eq!(transport.calls().len(), 2);

    let owed = Scripted::new([
        Ok((409, serde_json::json!({ "code": "CONFLICT" }))),
        Ok((
            200,
            serde_json::json!({
                "master_key_enc": null,
                "master_key_salt": null,
                "signing_pubkey": null,
                "exchange_pubkey": null,
            }),
        )),
    ]);
    let outcome = store_new_keys(&owed, &auth, &root(), new_keys(&chosen, &typed)).await;
    assert!(matches!(outcome, Err(KeyWriteFailure::Http(_))));
    assert_eq!(owed.calls().len(), 2);
}
