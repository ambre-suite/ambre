# AMBRE -- FEATURE: SIGNING IN, AND THE TOKEN PAIR

**Type:** Horizontal (framework)

> How a person proves who they are, and how the relay keeps believing it for the next fifteen
> minutes. Nothing here touches a document, and nothing here ever sees a passphrase.

An account is an address, a display name, and two public keys derived from a seed the relay only
ever holds sealed. This document owns the ways in, the pair of tokens a way in produces, and what
ends a session.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`. The prefix is `SRV`, shared with
`ambre-spec-server.md` and the four other documents of this layer.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `SRV-028` | `INV` | An address MUST resolve to exactly one account. | audit `N5` | `ambre_server::db::users::tests::create_user_duplicate_email_is_conflict` -- the first of the two collisions; `::verified_email_collision_is_conflict` -- the second; `::get_user_by_email_is_case_insensitive` -- the comparison that decides what counts as the same address | none | verified |
| `SRV-029` | `INV` | A self-asserted address MUST NOT lock out the provider-verified holder of it. | audit `N3` | `ambre_server::db::users::tests::oidc_login_reclaims_email_from_unverified_squatter`; `::verified_email_cannot_be_squatted_by_setup`; `::oidc_relogin_keeps_its_own_email` | none | verified |
| `SRV-024` | `INV` | Any instance MUST accept a token another instance minted. | `ambre-spec-server.md`, `SRV-021` | `ambre_server::routes::tests::handler_tests::a_session_crosses_instances_and_a_sign_out_ends_it_on_both` -- two instances on one seed, database tier: a token one mints opens a route on the other, and a pair the other renews opens a route on the first | none | verified |
| `SRV-025` | `INV` | An access token MUST expire within fifteen minutes. | this spec section 3; `ZK-006` | `jwt::tests::expired_token_is_rejected` -- an expiry is enforced; `ambre_server::routes::tests::handler_tests::an_access_token_never_outlives_fifteen_minutes` -- a configured day still mints a fifteen-minute token | none | verified |
| `SRV-235` | `INV` | The seed the access tokens are signed under MUST be wiped from memory when it is dropped. | this spec section 5; `ZK-006` | `jwt::tests::a_jwt_seed_is_wiped_and_never_printed` -- `JwtSeed` holds the `ed25519_dalek::SigningKey` in a `Box`, and the key wipes itself on drop (`ZK-019`). The hex text sits in a `SeedText`, is decoded inside `Secret::try_filled` and then wiped, so neither the text nor the seed is left behind, and a value that is not 32 bytes of hex is refused with a fixed message that quotes no character of it | none | verified |
| `SRV-236` | `INV` | The token signing seed MUST NOT reach a log. | this spec section 5; `ZK-006` | `jwt::tests::a_jwt_seed_is_wiped_and_never_printed` -- the `Debug` form of `JwtSeed` is `JwtSeed([REDACTED])`, with no byte and no length | none | verified |
| `SRV-027` | `INV` | A session MUST NOT be issued under a placeholder signing key. | this spec section 3; `SRV-007` | `ambre_server::routes::auth::tests::a_provider_account_without_keys_gets_no_signing_key`; `ambre_server::routes::auth::tests::a_stored_key_that_does_not_parse_mints_no_session`; `ambre_server::routes::tests::handler_tests::a_session_before_key_setup_carries_no_key`; `ambre_server::routes::tests::handler_tests::the_socket_refuses_a_session_without_keys` -- a provider account without keys gets a session with no key, which only the setup routes take and a refresh before the key store keeps keyless. The socket closes on it. A stored key that does not parse is refused | none | verified |
| `SRV-163` | `INV` | An account that has not registered its keys MUST NOT be offered as a recipient. | this spec section 3; `SRV-027` | `ambre_server::routes::tests::handler_tests::an_account_without_keys_is_offered_to_no_sharer`; `ambre_server::routes::tests::handler_tests::an_account_holds_both_keys_or_neither` -- the search, the key lookup and the invite pass over it until its keys are stored. A membership written before is left out of the list. The store refuses one key without the other | none | verified |
| `SRV-031` | `INV` | An access token MUST NOT reach a log, a proxy record or a browser history. | `ZK-006`; audit `M15` | `ambre_server::routes::tests::handler_tests::a_token_in_the_socket_address_opens_no_session`; `::a_token_in_the_first_frame_opens_the_session` -- the socket takes its token in its first frame and never reads its address; `ambre_sync::websocket::tests::the_socket_address_carries_no_token`; `ambre_sync::websocket::tests::an_opened_socket_authenticates_before_it_subscribes` -- the client sends it before any subscription | none | verified |
| `SRV-234` | `INV` | A display name the relay stores MUST be trimmed, non-blank and at most the cap of `ambre-spec-budgets.md section 6`. A provider's name past the cap MUST be cut to it, and a development sign-in under a name that does not fit MUST be refused. | this spec section 3; `SRV-023` | `ambre_server::routes::tests::handler_tests::a_dev_sign_in_stores_a_display_name_that_fits` -- a padded name is stored trimmed, and one past the cap is refused with no row; `ambre_server::routes::auth::tests::a_provider_name_is_trimmed_and_cut_to_the_cap` -- the provider's claims, a name past the cap among them | none | verified |
| `SRV-422` | `INV` | A display name MUST hold no control, no line break, no mark of writing direction and no character of no width. | this spec section 3; `SRV-234` | `ambre_core::name::tests::a_display_name_with_a_hidden_character_is_refused` -- a line break, a direction override and a zero-width space are each refused, and a name in another script stays | none | verified |
| `SRV-267` | `INV` | The ephemeral store MUST hold no refresh token and no sign-in state in the clear, only its SHA-256. | audit `N10`; this spec section 3 | `ambre_server::secrets::tests::a_store_key_holds_the_hash_of_the_token_and_never_the_token` -- the store key of each is its prefix and the hash, and the two keys are the only door to the store (`ARCH-049`) | none | verified |
| `SRV-291` | `INV` | The ephemeral store MUST NOT hold a refresh record or a sign-in state without its lifetime, at any instant. | this spec section 3; `SRV-267` | `ambre_server::redis_ops::redis_integration_tests::a_record_is_written_with_its_lifetime` -- database tier: one script writes each record and its lifetime, and both read back with a lifetime | none | verified |
| `SRV-344` | `INV` | A provider account MUST be keyed by the issuer and the subject the provider asserts, never by the address. | this spec section 3; `SRV-028` | `ambre_server::db::users::tests::an_account_is_keyed_by_its_issuer_and_subject` -- database tier: two issuers that assert one subject sign in to two accounts and Google's issuer to a third, a second sign-in through one issuer finds its account, and a third issuer that asserts the verified address of the first is a conflict | none | verified |

### 1.2 A request is authenticated

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `SRV-003` | `POST` | A route that needs a caller MUST verify the access token, its signature and its expiry. | this spec section 3 | `ambre_server::jwt::tests::expired_token_is_rejected` -- the refusal on the expiry; `::wrong_key_is_rejected` -- the refusal on the signature; `::mint_then_verify_roundtrips` -- the accepted case carries the identity through; `routes::tests::handler_tests::unauth_endpoints_return_401` -- one route's refusal end to end, one route and not the surface | none | verified |
| `SRV-090` | `FRAME` | The token check MUST NOT read a store: it is a local signature check and nothing else. | this spec section 3; `ambre-spec-budgets.md section 3` | `ambre_server::auth::tests::the_token_check_reads_no_store` -- both stores are closed before the extractor runs, and the session still resolves. The check is a function that cannot wait on a store | none | verified |
| `SRV-303` | `FAIL` | A socket MUST end when the access token that opened it expires. | audit `N45`; this spec section 3; `SRV-090` | `ambre_server::routes::tests::handler_tests::a_socket_ends_when_its_token_expires` -- database tier: a socket opened by a token of two seconds stays open before its expiry and is dropped after it | none | verified |
| `SRV-449` | `FAIL` | A call seat MUST end when the latest access token its member handed it expires. | this spec section 3; `SRV-303`; `audits/security-preaudit-call-path-2026-12-17.md`, finding `W720` | `ambre_server::ws::handler::call::tests::a_call_seat_ends_with_its_token_unless_the_member_refreshes_it` -- database tier: a seat opened under a token of three seconds closes after it, its admission expiring no later, a token of another member moves nothing, and a fresh token of the member keeps the seat; `ambre_sync::call_link::tests::a_renewed_token_reaches_the_seat_once_admitted` -- a renewal hands the admitted seat its token, and nothing before the admission | none | verified |

### 1.3 A person signs in, and sets up their account

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `SRV-091` | `FRAME` | A sign-in MUST NOT carry a passphrase, nor anything the relay could derive a key from. | `ZK-003`; this spec section 3 | cargo-deny -- `argon2` is granted to `ambre-crypto` alone, and `ambre-server` declares neither, so the relay has no way to turn a secret into a key: what it stores is the sealed master material and the sealed salt, and it opens neither | none | verified |
| `SRV-023` | `FAIL` | The development sign-in MUST be refused unless the deployment enables it. | this spec section 3 | `ambre_server::routes::tests::handler_tests::dev_login_rejected_when_dev_mode_off` -- the refusal; `::dev_login_creates_user_and_returns_token` -- the enabled case still works, so neither end can rot into the other | none | verified |
| `SRV-319` | `FRAME` | The relay MUST NOT create an account that no provider vouched for, except by the development sign-in. | this spec section 3; `SRV-029`; `SRV-023` | `ambre_server::routes::tests::handler_tests::the_relay_serves_no_anonymous_account_setup` -- database tier: the served router answers no setup body with success, and writes no account; type-level -- `ambre_bus::RestCommand` holds no command that creates an account, so no client path sends one | none | verified |
| `SRV-030` | `FAIL` | The sealed master material MUST be written once; a later write MUST be refused. | this spec section 3 | `ambre_server::routes::tests::handler_tests::store_master_keys_is_first_time_only` -- the first upload succeeds and the second answers a conflict rather than overwriting, and the re-seal route is the passphrase path and touches neither public key | none | verified |
| `SRV-293` | `FAIL` | Given a first key store under a signing key another account registered, the relay MUST refuse it and write nothing. | this spec section 3; `SRV-030`; `SYNC-215` | `ambre_server::routes::tests::handler_tests::a_signing_key_belongs_to_one_account` -- database tier: a first key store under a registered key answers 409, even with the proof of that key, and writes no master material | none | verified |
| `SRV-294` | `FAIL` | Given a first key store that the signing key it registers does not sign over the account and its four keys, the relay MUST refuse it and write nothing. | this spec section 3; `SRV-293` | `ambre_server::routes::tests::handler_tests::a_key_store_the_registered_key_does_not_sign_is_refused_and_writes_nothing` -- database tier: a proof another key signed answers `INVALID_SIGNATURE`, a proof over another account and a body with no proof are refused, and no key is written, nor is a post-quantum key swapped after the signature, while the proof of the key lands; `ambre_protocol::key_registration::tests::the_transcript_names_the_account_and_the_four_keys` -- the signature covers the domain, the account and the four keys; `ambre_sync::auth::tests::a_key_setup_stores_a_seed_that_a_later_unlock_opens` -- the worker sends the proof of the seed's signing key | none | verified |
| `SRV-410` | `POST` | A first key store MUST carry the X-Wing key and the ML-DSA-65 key of the account, and the relay MUST store both on the account record. | this spec section 3; `ambre-spec-zero-knowledge.md`, `ZK-065`; `audits/security-post-quantum-post-ai-2026-12-10.md` section 4 | `ambre_server::routes::tests::handler_tests::a_key_store_lands_the_post_quantum_keys_on_the_account` -- database tier: a store without either key is refused, and the key read answers the two keys a store wrote | none | verified |
| `SRV-420` | `POST` | The relay MUST serve the X-Wing key and the ML-DSA-65 key an account registered beside its classical pair: on its key read, in a search and on each row of a member list, where the row also names the signing key of whoever wrapped its copy. | this spec section 3; `SRV-410`; `ambre-spec-membership.md`, `SYNC-345` | `ambre_server::routes::tests::handler_tests::the_relay_serves_the_post_quantum_keys_of_an_account` -- database tier: the key read and the member row answer the two keys the store wrote, and the row names the signing key of its wrapper | none | verified |
| `SRV-428` | `FAIL` | Given a post-quantum key store for an account that holds either post-quantum key already, or whose proof the account's registered signing key does not sign over the account and its four keys, the relay MUST refuse it and write nothing. | this spec section 3; `SRV-294`; `SRV-410`; `ambre-spec-sync.md`, `SYNC-370` | `ambre_server::routes::tests::handler_tests::an_account_without_post_quantum_keys_registers_them_once` -- a proof of another key answers `INVALID_SIGNATURE` and writes nothing, the proof of the registered key stores both keys, and a second store answers `CONFLICT` and leaves the first keys, database tier | none | verified |
| `SRV-278` | `FAIL` | Given a re-seal of the master material that the account's signing key does not sign, the relay MUST refuse it and write nothing. | this spec section 3; `SRV-030` | `ambre_server::routes::tests::handler_tests::a_re_seal_the_account_key_does_not_sign_is_refused_and_writes_nothing` -- a proof signed by another key, and one signed over another sealed seed than the body carries, answer `INVALID_SIGNATURE`, a body with no proof is refused, and the stored seal stays each time, while the proof of the account's key lands, database tier; `ambre_protocol::master_rotation::tests::the_transcript_names_the_replaced_salt_and_the_new_sealed_seed` -- the signature covers the domain, the replaced salt and the new sealed seed | none | verified |
| `SRV-279` | `FAIL` | Given a re-seal whose proof names a sealed seed the relay no longer holds, the relay MUST refuse it and write nothing. | this spec section 3; `SRV-278` | `ambre_server::routes::tests::handler_tests::a_re_seal_over_a_replaced_seal_is_refused_and_writes_nothing` -- two re-seals over one seal race and one lands, then the other and a replay of the winner answer `CONFLICT`, and the winner's seal stays, database tier | none | verified |
| `SRV-232` | `FAIL` | Given a development sign-in or a key registration with a public key of another width than its role, the relay MUST refuse it and write no row. | this spec section 3; `SRV-231` | `ambre_server::routes::tests::handler_tests::a_public_key_of_the_wrong_length_is_refused_and_written_nowhere` -- a short signing key and a short exchange key each refuse the sign-in and the registration, as a short post-quantum key refuses the registration, and no account or key material is written, database tier | none | verified |
| `SRV-337` | `FAIL` | Given a development sign-in that names keys other than the ones its account holds, the relay MUST refuse it and write nothing. A sign-in under the same keys, or under none, MUST keep them. | this spec section 3; `SRV-030`; `SRV-023` | `ambre_server::routes::tests::handler_tests::a_dev_sign_in_keeps_the_keys_it_finds_and_refuses_others` -- database tier: another signing key and another exchange key each answer a conflict and leave the stored pair, and the same keys and no key sign in and keep it | none | verified |
| `SRV-421` | `POST` | A development sign-in that names the X-Wing key and the ML-DSA-65 key beside its classical pair MUST register them, and a later sign-in MUST keep them. A body that names a post-quantum key with no classical pair MUST be refused. | this spec section 3; `SRV-337`, `SRV-410` | `ambre_server::routes::tests::handler_tests::a_dev_sign_in_registers_the_post_quantum_keys_it_names` -- database tier: two sign-ins under the same keys leave both stored, and a body with a lone post-quantum key is refused | none | verified |
| `SRV-172` | `POST` | A sign-in with an identity provider MUST be sent to that provider's authorization endpoint, under the configured client. | this spec section 3 | `ambre_server::routes::tests::handler_tests::a_provider_route_reaches_its_provider` -- the shipped router hands the provider in the path to the handler, which names an unconfigured one in its refusal; `ambre_server::oidc::tests::a_sign_in_is_sent_to_the_configured_provider` -- a provider stub is discovered, and the sign-in goes to its authorization endpoint under the configured client | none | verified |
| `SRV-022` | `POST` | A provider's return MUST exchange its code for an identity token the relay verifies, and sign the user in. | this spec section 3 | `ambre_server::oidc::tests::a_provider_code_is_exchanged_for_a_verified_identity` -- a stub provider signs an identity token with a key it publishes, and the code is exchanged under the kept verifier for its claims; `::an_identity_the_relay_cannot_verify_is_refused` -- a foreign key and a wrong one-time value fail the verification, and a wrong verifier fails the exchange; `ambre_server::routes::tests::handler_tests::a_provider_return_signs_the_person_in` -- through the shipped router, the return opens a session that `/auth/me` answers as that person, and it is not taken twice | none | verified |
| `SRV-074` | `FAIL` | A configured provider the relay cannot reach at startup MUST stop the start, never disable sign-in in silence. | audit `M7`; this spec section 3 | `ambre_server::oidc::tests::a_configured_provider_that_does_not_answer_stops_the_start` -- the start decision against an issuer nothing listens on is an error, which `main` returns. With no client id nothing is discovered and sign-in is off | none | verified |
| `SRV-296` | `FRAME` | A request of the relay to the identity provider MUST NOT follow a redirect, and MUST end at its deadline. | this spec section 3; `SRV-022`; `ambre-spec-budgets.md` section 8 | `ambre_server::oidc::tests::the_provider_client_follows_no_redirect_and_keeps_a_deadline` -- a redirect comes back as itself, and a provider that stalls fails the request at the deadline | none | verified |
| `SRV-322` | `PRE` | The relay MUST discover its provider at the issuer the deployment configures, or at the provider's own issuer when none is configured. It MUST refuse to start on a plain `http` issuer, unless a development relay names one on the loopback. | this spec section 3; `SRV-074` | `ambre_server::oidc::tests::the_configured_issuer_is_https_or_a_loopback_provider` -- no issuer names Google's, a provider stub on the loopback is discovered by a development relay and a sign-in goes there, the same stub is refused outside development, and a plain `http` issuer on another host is refused | none | verified |
| `SRV-340` | `POST` | A relay MUST discover the OpenID Connect issuer its configuration names, and sign a person in through it. | this spec section 3; `SRV-322`; `SRV-022` | `ambre_server::oidc::tests::a_relay_signs_in_through_the_issuer_its_configuration_names` -- a stub named as the issuer of the `oidc` provider is discovered, a sign-in goes to its authorization endpoint under the configured client, and its code is exchanged for the identity it signs. A relay that names no issuer does not start; `ambre_server::routes::tests::handler_tests::a_return_from_the_issuer_the_configuration_names_signs_the_person_in` -- database tier: through the `oidc` paths of the shipped router, the return opens a session that `/auth/me` answers as that person | none | verified |
| `SRV-341` | `FAIL` | Given an identity token that names another issuer, another audience or another authorized party, the relay MUST refuse the sign-in. It MUST refuse a token signed under a shared secret, or dated past the clock skew of `ambre-spec-budgets.md` section 8. | this spec section 3; `SRV-022` | `ambre_server::oidc::tests::an_identity_token_that_fails_a_claim_check_is_refused` -- another issuer, another audience, a second audience, another authorized party, a signature under the client secret, an expiry or an issue time past the skew, an issue time older than the sign-in state and a start past the skew are each refused, and a token within the skew signs in | none | verified |
| `SRV-342` | `POST` | Given an identity token under a key id the relay does not hold, the relay MUST fetch the key set of the provider again, at most once per the interval of `ambre-spec-budgets.md` section 8. | this spec section 3; `SRV-022` | `ambre_server::oidc::tests::an_unknown_key_id_fetches_the_key_set_again_at_most_once_per_interval` -- a provider that rotates its key signs the next person in after one fetch, and a second rotation within the interval fetches nothing and is refused | none | verified |
| `SRV-343` | `FRAME` | The relay MUST NOT read more of one answer of the identity provider than the cap of `ambre-spec-budgets.md` section 6. | this spec section 3; `SRV-296` | `ambre_server::oidc::tests::a_provider_answer_past_its_cap_is_refused` -- an answer past the cap is refused, whether it announces its length or streams it, and an answer at the cap is read; `::a_discovery_the_relay_cannot_trust_stops_the_start` -- a discovery document past the cap stops the start | none | verified |
| `SRV-345` | `FAIL` | Given a discovery document that names another issuer than the one configured, or an endpoint or a key set a plain `http` address serves off the loopback, the relay MUST refuse to start. | this spec section 3; `SRV-322`; `SRV-074` | `ambre_server::oidc::tests::a_discovery_the_relay_cannot_trust_stops_the_start` -- another issuer, a key set and a token endpoint on plain `http` off the loopback each stop the start, and the same stub unchanged starts | none | verified |
| `SRV-407` | `FAIL` | Given a callback whose sign-in state another provider opened, or that another callback took first, the relay MUST refuse the sign-in before any exchange. | this spec section 3; `SRV-022` | `ambre_server::redis_ops::redis_integration_tests::a_sign_in_state_holds_one_provider_and_one_take` -- database tier: a state opened with one provider is refused to the other, and of two takes at once one alone passes | none | verified |
| `SRV-408` | `FAIL` | Given a provider that returns no address, a blank one or one it has not verified, the relay MUST refuse the sign-in. | this spec section 3; `SRV-340`; `SRV-029` | `ambre_server::routes::auth::tests::a_sign_in_takes_a_proven_address_alone` -- no address, a blank one, one with no claim of proof and one the provider denies are each refused, and a proven one is kept | none | verified |
| `SRV-295` | `POST` | A reclaim of an address MUST tell each member who invited the account that held it. | this spec section 3; `SRV-029` | `ambre_server::routes::tests::handler_tests::a_reclaim_tells_each_inviter_of_the_account_that_held_the_address` -- database tier: the sign-in that reclaims names the one inviter per document, the inviter's topic hears `AddressReclaimed` for that document and member, and a second sign-in owes no notice | none | verified |
| `SRV-411` | `POST` | A rotation MUST leave the member who invited each row, so a reclaim of an address MUST tell that member. | this spec section 3; `SRV-295`; `audits/security-preaudit-workspace-2026-11-30-relay.md`, finding `W616` | `ambre_server::routes::tests::handler_tests::a_reclaim_after_a_rotation_tells_the_member_who_invited` -- database tier: after the rotator became the wrapper of the row, the reclaim names the owner who invited the account | none | verified |
| `SRV-321` | `POST` | The account answer MUST say whether a provider sign-in reclaimed the address of the account. | this spec section 3; `SRV-029`; `ambre-spec-launcher.md`, `CHROME-146` | `ambre_server::routes::tests::handler_tests::the_account_answer_names_a_reclaim_of_its_address` -- database tier: the account answer reads no reclaim, then a reclaim once a provider sign-in took the address, and the account of the inviter reads none; `ambre_server::db::users::tests::oidc_login_reclaims_email_from_unverified_squatter` -- database tier: the stand-in a reclaim writes reads as a reclaim, and neither live address does | none | verified |

### 1.4 A session ends

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `SRV-009` | `FAIL` | A refresh token MUST be consumable exactly once, including by two callers at the same instant. | this spec section 3; audit `M6` | `ambre_server::sessions::tests::a_replayed_refresh_token_is_refused` -- the second use fails, database tier; `ambre_server::redis_ops::redis_integration_tests::only_one_racing_caller_claims_a_refresh_token` -- exactly one of two concurrent claims wins, database tier | none | verified |
| `SRV-026` | `POST` | A sign-out MUST revoke the caller's own refresh token. | this spec section 3 | `ambre_server::routes::tests::handler_tests::a_session_crosses_instances_and_a_sign_out_ends_it_on_both` -- after a sign-out on one instance, the refresh token is refused on both | none | verified |
| `SRV-092` | `FRAME` | A sign-out MUST NOT revoke a token it did not issue to this caller. | this spec section 3 | `ambre_server::routes::tests::handler_tests::a_sign_out_revokes_no_token_of_another_caller` -- a foreign refresh token survives, and the caller's own is revoked | none | verified |
| `SRV-320` | `POST` | A renewal of a session minted before the keys MUST carry the signing key the account registered since. | this spec section 3; `SRV-027`; `ambre-spec-sync.md`, `SYNC-296` | `ambre_server::routes::tests::handler_tests::a_renewal_after_the_key_store_carries_the_registered_key` -- database tier: of two keyless pairs, one stores the keys, and the refresh of the other mints a token under the stored key | none | verified |
| `SRV-465` | `POST` | The list of sessions MUST name each open session of the caller, the one that asks first, and none of another account. | this spec section 3, a session | `ambre_server::sessions::tests::a_user_lists_their_own_open_sessions` -- database tier: two devices of one account and one of another, where a renewal keeps its session and both times are cut to the hour | none | verified |
| `SRV-466` | `POST` | An ended session MUST be refused at each later renewal, under a code of its own at the first. | this spec section 3, the end of a session; `SRV-009` | `ambre_server::sessions::tests::an_ended_offline_device_is_refused_when_it_returns` -- database tier: a device ended while it was away reads `SESSION_ENDED`, and the device that ended it renews | none | verified |
| `SRV-467` | `POST` | The end of a session MUST close its document sockets and its call seats within seconds. | this spec section 3, the end of a session; `SRV-090` | `ambre_server::sessions::tests::an_end_closes_the_open_socket_of_the_session`; `ambre_server::ws::handler::call::tests::a_call_seat_ends_with_its_session`; `ambre_server::ws::handler::ended::tests::a_sweep_reads_an_end_no_broadcast_told` -- database tier: each closes under a token still valid, the socket of another session stays, and a lost broadcast is read by the next sweep | none | verified |
| `SRV-468` | `POST` | A sign-out MUST end its session, and close its sockets as an end does. | this spec section 3, the end of a session; `SRV-026`; `SRV-467` | `ambre_server::sessions::tests::a_sign_out_closes_the_sockets_of_its_session` -- database tier | none | verified |
| `SRV-469` | `FAIL` | A renewal that races the end of its session MUST NOT leave a session that lives. | this spec section 3, the end of a session; `SRV-466` | `ambre_server::sessions::tests::a_renewal_that_races_the_end_leaves_no_live_session` -- database tier: twenty races, then the one order where the end lands between the read and the mint, whose pair renews nothing | none | verified |
| `SRV-470` | `FAIL` | Two devices that end each other at once MUST leave exactly one of them signed in. | this spec section 3, the end of a session | `ambre_server::sessions::tests::two_devices_that_end_each_other_leave_one` -- database tier: twenty rounds, one by one and all the others | none | verified |
| `SRV-471` | `FAIL` | Given a session older than the table of sessions, its renewal MUST adopt it with no name, unless the user ended every other session since. | this spec section 3, a session | `ambre_server::sessions::tests::a_session_older_than_the_list_is_adopted_or_ended`; `::the_sessions_migration_keeps_the_rows_of_a_running_relay` -- database tier: two renewals adopt one session, a device not seen yet is refused, and the migration keeps the rows it finds | none | verified |
| `SRV-472` | `POST` | A session no refresh token can still renew MUST leave the list, and its row MUST be deleted. | this spec section 3, a session | `ambre_server::sessions::tests::an_expired_session_leaves_the_list_and_the_table` -- database tier | none | verified |
| `SRV-473` | `FAIL` | A socket MUST NOT open under the access token of an ended session. | this spec section 3, the end of a session; `SRV-090`; `SRV-467` | `ambre_server::sessions::tests::a_renewal_that_races_the_end_leaves_no_live_session` -- database tier: the token minted across the end is still valid, and the relay closes its socket at the authentication | none | verified |

### 1.5 A user deletes their account

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `SRV-474` | `POST` | The relay MUST tell a user, for each document and each space they hold, whether it goes with the account, waits for a transfer or a delete, or is left to its other owner. | this spec section 3, the deletion of an account | `ambre_server::account::tests::the_plan_says_what_the_deletion_asks_of_each_document` -- database tier: one document alone, one shared, one with two owners, one of another user, one in the trash and one space with a channel; `::a_delete_settles_a_shared_space_and_a_shared_channel`; `ambre_protocol::account_deletion::tests::a_plan_crosses_the_codec_unchanged` | none | verified |
| `SRV-475` | `FAIL` | Given a document or a space that is not settled, or an organization with no other owner, the relay MUST refuse the deletion of the account and write nothing. | this spec section 3, the deletion of an account; `SRV-474` | `ambre_server::account::tests::a_deletion_waits_until_everything_shared_is_settled`; `::two_owners_who_go_at_once_leave_one_to_settle` -- database tier: a refusal before the transfer, before the departure and before the organization is settled, then the deletion | none | verified |
| `SRV-476` | `FAIL` | The relay MUST refuse a deletion that the signing key of the account did not sign over its current sealed seed. | this spec section 3, the deletion of an account; `SRV-278` | `ambre_protocol::account_deletion::tests::the_transcript_names_the_account_and_the_seal`; `ambre_server::account::tests::a_deletion_without_the_proof_of_the_account_is_refused` -- database tier: the proof of another key, and a proof over another seal | none | verified |
| `SRV-477` | `FRAME` | The deletion of an account MUST NOT change its public keys, which a member who stays reads to check a past edit and to open a copy that account wrapped. | this spec section 3, the deletion of an account; `SRV-030` | `ambre_server::account::tests::a_deleted_account_keeps_its_public_keys_alone` -- database tier: the four keys stay byte for byte, and the member list still names the key that wrapped a copy | none | verified |
| `SRV-478` | `POST` | The deletion of an account MUST mark the delete of each document that goes with it, in its own transaction, and a document in the trash MUST NOT wait for its delay. | this spec section 3, the deletion of an account; `SRV-165`; `SRV-459` | `ambre_server::account::tests::the_documents_of_a_deleted_account_go_without_waiting` -- database tier: one document, one in the trash and a space with its channel are marked, and a pass after a failed one erases each object and row | none | verified |
| `SRV-479` | `POST` | The deletion of an account MUST end each of its sessions, and a later renewal MUST answer that the account is deleted. | this spec section 3, the deletion of an account; `SRV-466`; `SRV-467` | `ambre_server::account::tests::every_device_of_a_deleted_account_learns_it` -- database tier: two devices read `ACCOUNT_DELETED`, and the device of another account renews | none | verified |
| `SRV-480` | `FAIL` | A write that races or follows the deletion of an account MUST NOT give that account a row. | this spec section 3, the deletion of an account; `SRV-090` | `ambre_server::account::tests::an_invitation_that_races_the_deletion_leaves_no_row`; `::a_late_token_gives_a_deleted_account_nothing` -- database tier: twenty races, then a document, a picture and a session under a token still valid | none | verified |
| `SRV-481` | `POST` | The relay MUST erase each picture of a deleted account, one put through a link handed out before the deletion included. | this spec section 3, the deletion of an account; `ambre-spec-profile.md`, `PROFILE-007` | `ambre_server::account::tests::the_pictures_of_a_deleted_account_are_swept_twice` -- database tier: one picture goes at once, and one put later goes at the last sweep | none | verified |
| `SRV-482` | `POST` | A document that a deleted account created and that stays MUST count against the storage cap of an owner of it, or of its space. | this spec section 3, the deletion of an account; `SRV-377`; `SRV-430` | `ambre_server::account::tests::what_a_deleted_account_created_moves_to_an_owner_who_stays` -- database tier: a document, a space and the documents of its channel move, and a direct message does not | none | verified |
| `SRV-483` | `POST` | A member MUST be able to leave a document that waits in the trash. | this spec section 3, the deletion of an account; `SRV-145`; `ambre-spec-server.md`, `SRV-454` | `ambre_server::account::tests::a_member_leaves_a_document_in_the_trash` -- database tier: the member reads the end of the log and leaves, and the trash refuses them any other act | none | verified |
| `SRV-484` | `POST` | A sign-in under the identity and the address of a deleted account MUST open a new account that holds nothing. | this spec section 3, the deletion of an account; `SRV-028`; `SRV-344` | `ambre_server::account::tests::the_same_address_signs_up_again_to_an_empty_account` -- database tier: the second account has another identifier and no sealed seed | none | verified |
| `SRV-485` | `POST` | The operator of an instance MUST be able to delete an account by its address or its identifier, with no passphrase. A first run MUST change nothing, and the second MUST repeat the identifier the first one printed. | this spec section 3, the deletion by the operator; `SRV-475` | `ambre_server::operator::tests::an_operator_deletes_an_account_in_two_runs`; `::a_row_an_operator_left_counts_as_no_owner` -- database tier: a shared document refuses the second run until a word takes it, and an owner who stays removes the row the deletion left | none | verified |
| `SRV-486` | `FAIL` | Given words that name no command of the operator, the relay MUST print the usage and MUST NOT start. | this spec section 3, the deletion by the operator | `ambre_server::operator::tests::a_mistyped_command_prints_the_usage` | none | verified |

### 1.6 A session survives a page reload

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `SRV-323` | `POST` | A page reload of a provider session MUST sign the same person in again with no provider round trip, by one renewal of the refresh token the device kept. | this spec section 3, the kept session; `SRV-009`; `ambre-spec-zero-knowledge.md`, `ZK-051` | `ambre_sync::kept::tests::a_kept_record_opens_as_the_same_person_token_and_seed`; `::a_kept_session_resumes_with_the_renewed_pair` -- the one request is the renewal, with the kept token alone; `::a_session_is_kept_and_a_sign_out_erases_it`; `ambre_belt::provider::tests::a_reload_resumes_the_session_with_no_provider_round_trip` -- browser tier: the reload renews the kept token, asks no provider route, and shows the list of the same person | none | verified |
| `SRV-324` | `POST` | A sign-out MUST erase the kept session from the device, its key with it, so nothing left on the device opens a session. | this spec section 3, the kept session; `SRV-026` | `ambre_sync::kept::tests::a_session_is_kept_and_a_sign_out_erases_it` -- the record is gone, and a late renewal keeps nothing again; `ambre_belt::provider::tests::a_sign_out_leaves_nothing_that_opens` -- browser tier: the record is erased, and a copy taken before the sign-out opens no session after it | none | verified |
| `SRV-409` | `POST` | A sign-out MUST erase the kept session under the lock of the record, after any renewal in flight, and answer `LoggedOut` once the erase landed. | this spec section 3, the kept session; `SRV-324`, `SRV-330`; `ambre-spec-zero-knowledge.md`, `ZK-051` | `ambre_sync::kept::tests::a_sign_out_erases_after_a_renewal_in_flight` -- a renewal holds the lock and reaches the relay while the sign-out starts, the record is gone once both end, and `LoggedOut` answers after the erase | none | verified |
| `SRV-325` | `FRAME` | A sign-in MUST keep its session under a key generated for it, in place of the session of any other account on the device. | this spec section 3, the kept session; `ambre-spec-zero-knowledge.md`, `ZK-051` | `ambre_sync::kept::tests::another_account_keeps_its_session_under_a_fresh_key` -- the second account replaces the record of the first, under a fresh key | none | verified |
| `SRV-326` | `FAIL` | Given a kept refresh token the relay refuses at boot with `401`, the client MUST erase the kept session and stay on the sign-in screen. | this spec section 3, the kept session; `SRV-009` | `ambre_sync::kept::tests::a_refused_or_unreadable_record_is_erased_and_resumes_nothing` -- a `401` and a record that does not open are erased with no retry, and no record sends nothing; `::a_resume_with_no_relay_answers_no_kept_session`; `ambre_belt::provider::tests::a_sign_out_leaves_nothing_that_opens` -- browser tier: the revoked token put back is refused at boot, the record erased, and the sign-in screen stays | none | verified |
| `SRV-327` | `POST` | Each renewal of a kept session MUST keep the refresh token it received, before another renewal reads the record. | this spec section 3, the kept session; `SRV-009`; `SRV-330` | `ambre_sync::kept::tests::a_renewal_keeps_the_next_refresh_token` -- the renewal of a running session writes the next token under the key held, and the renewed event writes nothing after it; `::a_kept_session_resumes_with_the_renewed_pair` -- a resume writes it too | none | verified |
| `SRV-328` | `FRAME` | A development session MUST NOT be kept on the device. | this spec section 3, the kept session; `SRV-023` | `ambre_sync::kept::tests::a_development_session_keeps_nothing` -- neither the session nor a renewal writes a record | none | verified |
| `SRV-329` | `POST` | A resumed session MUST read the account answer under its renewed token. | this spec section 3, the kept session; `SRV-321`; `ambre-spec-launcher.md`, `CHROME-146` | `ambre_sync::kept::tests::a_resumed_session_reads_the_reclaim_of_its_address` -- the resume asks `/auth/me` under the renewed access token, its flag reaches the session event, and the worker tells `AddressReclaimed` after the session for a reclaim alone | none | verified |
| `SRV-332` | `POST` | A resumed session MUST name a reclaim of its address as a sign-in does. | this spec section 3, the kept session; `SRV-321`; `SRV-329`; `ambre-spec-launcher.md`, `CHROME-146` | `ambre_sync::kept::tests::a_resumed_session_reads_the_reclaim_of_its_address` -- the resume asks `/auth/me` under the renewed access token, its flag reaches the session event, and the worker tells `AddressReclaimed` after the session for a reclaim alone | none | verified |
| `SRV-330` | `POST` | Every renewal of a kept session MUST run under one lock that every tab of the origin shares. | this spec section 3, the kept session; `SRV-009`; `SRV-327` | `ambre_sync::kept::tests::two_tabs_renew_one_kept_token_in_turn` -- two tabs renew at once against a relay that honours a token once: the second sends the token the first kept, and neither is refused; `::a_tab_behind_the_record_sends_the_kept_token`; `::a_renewal_writes_no_record_another_tab_erased_or_replaced`; `::a_resumed_session_writes_no_second_record`; `renewal_lock::two_renewals_hold_the_lock_in_turn` -- wasm tier: two sections that ask for the Web Lock of the record at once run one after the other; `ambre_sync::kept::tests::a_session_after_a_teardown_renews_no_kept_record` -- a session after a teardown that keeps nothing reaches no record | none | verified |
| `SRV-338` | `POST` | A renewal of a kept session dropped before its end MUST release the lock of `SRV-330`. | this spec section 3, the kept session; `SRV-330`; `ambre-spec-architecture.md`, `ARCH-015` | `renewal_lock::a_renewal_dropped_mid_way_releases_the_lock` -- wasm tier, in headless Chrome: a section that never ends is dropped once it holds the Web Lock of the record, and a second section is granted the lock within 2 s | none | verified |
| `SRV-333` | `POST` | A renewal of a kept session MUST send the refresh token the device keeps at the instant it takes the lock of `SRV-330`. | this spec section 3, the kept session; `SRV-009`; `SRV-330` | `ambre_sync::kept::tests::two_tabs_renew_one_kept_token_in_turn` -- two tabs renew at once against a relay that honours a token once: the second sends the token the first kept, and neither is refused; `::a_tab_behind_the_record_sends_the_kept_token`; `::a_renewal_writes_no_record_another_tab_erased_or_replaced`; `::a_resumed_session_writes_no_second_record`; `renewal_lock::two_renewals_hold_the_lock_in_turn` -- wasm tier: two sections that ask for the Web Lock of the record at once run one after the other | none | verified |
| `SRV-331` | `FAIL` | Given a renewal at boot that fails with anything but `401`, the client MUST keep the kept session and try again after a delay, within the budget of `ambre-spec-budgets.md` section 8. | this spec section 3, the kept session; `SRV-326` | `ambre_sync::kept::tests::a_transient_failure_keeps_the_record_and_retries` -- a `429`, a `400`, a `403`, a `422`, a `500`, a `503` and a network failure each keep the record and renew the same token again after 1 s; `::a_relay_down_past_the_last_retry_keeps_the_record` -- five delays that double, then the sign-in screen, the record kept; `ambre_sync::kept::tests::the_account_answer_retries_under_the_limit_of_the_renewal` -- the account answer retries under the same limit, and the renewal stops at its own | none | verified |

* **Budget.** the provider callback of `ambre-spec-budgets.md section 3`, under 200 ms, which
  reads **none exists**. The token verification carries no budget: it is a local signature check on
  every request, and no row measures it.
* **Boundary.** the relay stores the sealed master material, the sealed salt and both public keys,
  and sees none of the three secrets behind them (`ZK-003`, `SRV-091`). What it mints is its own
  token, and `SRV-012` refuses it every other cryptographic act. The socket takes its token in its
  first frame, so no address carries one (`SRV-031`).
* **Verification.** 86 `verified`. What holds is what a request test can drive: the token gate, the
  address namespace, the one-shot key write and the refresh race. A provider exchange runs against a
  stub that signs its own identity tokens. A real provider never runs under a test.
---

## 2. WHAT EACH USER SEES

Two people over one address namespace, which is the only state a session shares.

| Alice does | Bob does | The relay holds | Each user sees | Test |
|---|---|---|---|---|
| holds an account under an address she asserted, before the setup was retired | holds another account under the same address | one account, Alice's | the second is refused as a taken address (`SRV-028`) | `db::users::tests::create_user_duplicate_email_is_conflict` |
| holds an account under Bob's address, which she asserted | signs in with his provider, on that address | one account, Bob's | Alice loses the address; Bob signs in. Each member who invited Alice's account is told (`SRV-029`, `SRV-295`) | `db::users::tests::oidc_login_reclaims_email_from_unverified_squatter`; `routes::tests::handler_tests::a_reclaim_tells_each_inviter_of_the_account_that_held_the_address` |
| signs in with her provider | asserts Alice's address on an account | one account, Alice's | Bob is refused (`SRV-029`) | `db::users::tests::verified_email_cannot_be_squatted_by_setup` |
| looks for a way to create an account with no provider | watches | no account | no route creates it (`SRV-319`) | `routes::tests::handler_tests::the_relay_serves_no_anonymous_account_setup` |
| renews her session twice with one refresh token | watches | one live refresh token | the second renewal is refused, and Alice signs in again (`SRV-009`) | `sessions::tests::a_replayed_refresh_token_is_refused` |
| signs out | holds Alice's refresh token | no refresh token for Alice | Bob's renewal is refused too (`SRV-026`) | `routes::tests::handler_tests::logout_clears_session` |
| transfers a shared document to Bob, leaves it, then deletes her account | owns the document | Bob's document, and Alice's public keys | Alice is signed out on each device; Bob keeps the document and its history (`SRV-477`) | `account::tests::a_deleted_account_keeps_its_public_keys_alone` |
| deletes her account while Bob invites her | shares a document | the row or the deletion, never both | Bob's invitation finds no such account, or Alice is asked to leave his document first (`SRV-480`) | `account::tests::an_invitation_that_races_the_deletion_leaves_no_row` |

---

## 3. MODEL

**CRDT containers.** none. A session is relay state, and none of it converges.

**Two ways in, one outcome.** Each produces the same pair of tokens.

| Way in | Establishes the identity by | Available |
|---|---|---|
| an identity provider | the provider's own assertion, over a handshake with a proof of possession and a one-time value | in every deployment that configures one (`SRV-022`) |
| a development sign-in | a name, from which the client derives its keys with no secret at all | only where the deployment enables it (`SRV-023`) |

**No account without a provider.** An account setup once took a self-asserted address and created
an account no provider vouched for. It is retired: no route and no client command creates such an
account (`SRV-319`). Accounts it created remain, so the reclaim rule still holds for them
(`SRV-029`). A development sign-in with no key stands in for a provider account that owes its keys.
The development tiers reach the key setup through it.

**A development sign-in keeps the keys it finds.** It writes its keys once, on an account that
holds none. A later one under other keys is refused and writes nothing. So a caller cannot swap
the signing key of a member (`SRV-337`).

**The kept session.** A page reload starts the three threads again, and the Sync worker holds the
session in memory alone. So the worker keeps one record on the device, in the IndexedDB of the
origin. The record holds the refresh token, the seed and the profile of the person. The worker seals
it under an AES-GCM key of WebCrypto, which it generates as non-extractable
(`ambre-spec-zero-knowledge.md`, `ZK-051`).

| Event | What the device keeps |
|---|---|
| a provider sign-in, a key setup or a recovery opens a session | the record, under a key generated for it, in place of any other (`SRV-325`) |
| a renewal | the record again, with the refresh token it received (`SRV-327`) |
| the page boots with no provider return | the record is opened, and its refresh token renewed once (`SRV-323`) |
| the relay refuses that renewal with `401`, or the record does not open | nothing: the record is erased, and the sign-in screen stays (`SRV-326`) |
| that renewal fails in any other way | the record, unchanged: the worker tries again after a delay, then leaves the sign-in screen for the next boot (`SRV-331`) |
| the renewal succeeded | the record, with the next token, and the account answer read under the new token, so a reclaim reaches the launcher (`SRV-329`) |
| a sign-out | nothing: the record and its key are erased first, under the lock and after any renewal in flight, then the token is revoked (`SRV-324`, `SRV-409`) |
| a development session | nothing: its name derives it again (`SRV-328`) |

The relay sees a renewal like any other, and the token is still honoured once (`SRV-009`). A
sign-out revokes the kept token too, so a copy of the record taken before it opens nothing.

**Two tabs, one record.** Each tab of the origin runs its own Sync worker over the one record. The
relay honours a refresh token once, so two tabs that renew one token at once lose the second
session. Every renewal therefore takes one Web Lock of the origin, exclusive. Under the lock it
reads the record again, sends the token the record holds, and writes the next one before it
releases the lock (`SRV-330`). The lock is one per origin, not one per account: the device keeps
one record, and a sign-in of another account writes that same record.

A renewal dropped before its end releases the lock as well (`SRV-338`). The Sync worker writes no
destructor (`ARCH-015`). So a task of the worker waits until the renewal ends or drops, then
releases the lock. A lock the dropped renewal kept would hold every other tab until its worker
ended. The guard of the lock holds the sender of a one-shot channel of `futures-channel`, which the
worker already builds through `futures-util`.

**What ends a kept session.** The relay answers `401` alone for a refresh token it no longer
honours, and never a `400` with `invalid_grant`. Only a `401` erases the record (`SRV-326`). A rate
limit, any other refusal, a fault of the relay and a network failure say nothing of the token. So
the worker keeps the record and tries again (`SRV-331`).

**Where a provider is discovered.** A relay knows two providers. The `google` provider is
discovered at Google's own issuer, unless the deployment names another (`SRV-322`). The `oidc`
provider is discovered at the OpenID Connect issuer the deployment names: a Keycloak, an Authentik
or the directory of the organization (`SRV-340`). Only the configuration of the relay names an
issuer, never a request.

| Check | When | Row |
|---|---|---|
| the issuer is `https`, or plain `http` on the loopback of a development relay | start | `SRV-322` |
| the discovery document names the configured issuer exactly | start | `SRV-345` |
| the authorization endpoint, the token endpoint and the key set pass the issuer's transport | start | `SRV-345` |
| no answer of the provider passes its cap | each request | `SRV-343` |
| the identity token names the issuer, the client as its one audience and as any authorized party | each sign-in | `SRV-341` |
| the token is signed under an asymmetric algorithm, by a key the issuer publishes | each sign-in | `SRV-341` |
| its expiry, issue time and start stand within the clock skew | each sign-in | `SRV-341` |
| an unknown key id fetches the key set again, once per interval at most | each sign-in | `SRV-342` |

A fetch of the key set at each unknown key id has a cost. A stream of forged tokens would then turn
the relay into a client that floods the provider. The interval bounds that to one fetch a minute.

**An account is keyed by its issuer.** A subject is unique within one issuer alone. So the relay
keys a provider account by the issuer and the subject, never by the address (`SRV-344`). Two
issuers that assert one subject reach two accounts. A second issuer that asserts an address a
first issuer verified is refused, as `SRV-029` refuses any verified collision.

**The client follows the issuer its build names.** The client build names the issuer of the `oidc`
provider, and offers that provider in place of Google. It follows the authorization address only
on the host of that issuer (`ambre-spec-launcher.md`, `CHROME-139`). So a relay still sends no
browser to a host of its choice.

**The handshake with a provider.** The relay mints the state value and the one-time value. It keeps
them in the ephemeral store for ten minutes, and consumes them on the way back. A callback whose
state does not resolve is refused before any exchange.

The state names the provider it was opened
with, and one script reads it and deletes it. The callback of another provider, or a second
callback, is therefore refused (`SRV-407`, audit `W614`). A provider that returns no address, or one it has
not verified, is refused after the exchange (`SRV-408`, audit `W615`).

**The pair.** Two tokens, two lifetimes, and only one of them revocable.

| Token | Form | Lifetime | Revoked by |
|---|---|---|---|
| the access token | signed by the relay, carrying the identity and its signing key, verified locally (`SRV-003`) | fifteen minutes (`SRV-025`) | nothing: it dies at its expiry. No socket opens under the token of an ended session (`SRV-473`) |
| the refresh token | an opaque value, resolved in the ephemeral store | thirty days | a sign-out, the end of its session, or its own single use (`SRV-009`, `SRV-026`, `SRV-466`) |

**A socket lives as long as its token.** A document socket ends when the access token that
opened it expires (`SRV-303`). A call seat would then end within fifteen minutes. So the client
hands its seat each fresh token of a renewal, and the seat ends when the latest one expires
(`SRV-449`). A relay that predates the refresh drops it as a frame that does not decode, and
keeps the seat. So the frame took no wire version.

**A session.** A session is one sign-in of an account on one device. A renewal replaces the token
pair and keeps the session (`SRV-465`). The refresh record and the access token both name it. The
relay holds one row per session:

| Field | Form on the relay |
|---|---|
| the identifier | drawn at random, so it carries no time |
| the name of the device: its browser and its system | sealed by the device, forty-three bytes for every device (`ZK-072`) |
| the sign-in, and the last renewal | cut to the hour |

It holds no network address and no user agent. The list leaves out a session whose last refresh
token expired, and the pass of the flusher deletes its row (`SRV-472`).

A record written before the relay kept sessions names none. Its first renewal opens a session with
no name and no time of sign-in, since the relay never knew either (`SRV-471`).

**The end of a session.** A user ends one session or all the others, from any device. The end
deletes the row, and the push subscription of the device goes with it (`PUSH-029`). A renewal reads
the row before it spends the refresh token, so an ended session is refused (`SRV-466`). The relay
answers `SESSION_ENDED`, a `401` that an older client reads as any other.

The relay then tells each socket of the session on a topic of its own. A document socket closes with
the code of a refused session, and a call seat closes. A socket that missed the broadcast reads the
row at its next sweep, and a call seat at its next heartbeat (`SRV-467`). A sign-out ends its own
session the same way (`SRV-468`).

Two devices may end each other at the same instant. Each request locks the sessions of the account
in one order and reads its own again. So the second finds its session gone and ends nothing
(`SRV-470`).

A session not adopted yet is in no list. The end of all the others marks the account for the
lifetime of a refresh token, and the mark refuses each such record.

**What the end of a session does not do.**

* It does not stop an HTTP request under an access token already minted. The token check reads no
  store (`SRV-090`), so such a request passes until the token expires, fifteen minutes at most.
* It does not reach a device that is offline. That device learns of the end at its next renewal.
* It does not erase what the device holds. The local copies stay on its disk, sealed under a key
  the seed derives (`RESID-025`).
* It does not sign the device out of the provider. A person who holds the device and its provider
  session still needs the passphrase to open anything.

**The lock on a stolen device.** The kept session holds the seed under a WebCrypto key that cannot
be exported. A person who can use the browser profile can still ask the browser to open it. So until
the page learns of the end, the lock is the one of the system: its screen lock and the encryption of
its disk.

**The deletion of an account.** A user settles what they share, leaves the rest, then deletes the
account. The relay answers what each document and each space asks (`SRV-474`):

| The user | The document or the space |
|---|---|
| holds it alone | goes with the account |
| owns it, and put it in the trash | goes with the account, whoever else held it |
| is its one owner, and shares it | waits: the user transfers it or deletes it |
| shares it with another owner, or does not own it | stays, and the user leaves it |

A channel follows its space. A private channel in a space the user does not hold waits like a
document. A direct message has no owner, so the user leaves it.

The client signs each departure first, one document at a time, as any member leaves. So the
membership log names who left, and a stopped client begins again where it was. The relay deletes
nothing until no row is left to settle or to leave (`SRV-475`).

A document in the trash of another owner takes one act of a member, their departure (`SRV-483`).
Without it, that owner could hold the account for the whole delay of the trash.

The proof is the passphrase. It opens the sealed seed, and the signing key signs the account and the
salt of that seal (`SRV-476`). The relay asks for no new sign-in, so an account whose provider is
gone, or whose address changed, is deleted the same way.

One transaction then deletes the account, and nothing undoes it. It marks each document that goes,
ends each session, and empties the row. It moves what stays to another owner (`SRV-482`). The pass
of section 3 of `ambre-spec-server.md` empties each marked document, so a relay that stops halfway
finishes later.

The transaction locks the documents before the account, in the order of an invitation. The register
refuses a new row for a deleted account by a trigger on each table that names one (`SRV-480`). So an
invitation either lands first and stops the deletion, or finds no such account.

**The deletion by the operator.** A user who lost the passphrase, or never set up their keys, cannot
sign the deletion. The operator of the instance runs it instead, by a command in the container of the
relay (`SRV-485`). `deploy/README.md` gives the steps. The same transaction erases the account, with
three differences:

* It checks no proof. The operator already holds the database, so a proof would protect nothing.
* It asks for a word before it deletes what others use. The operator reads no name, so they ask the
  members first.
* It signs no departure, since the relay holds no key of the account. The row of the account stays
  on each document of others, grants nothing and counts as no owner. An owner of the document then
  removes it, which rotates the key.

**What stays of a deleted account.** The row keeps no name, no address, no provider identity, no
picture and no sealed seed. It keeps its identifier, the date and the four public
keys (`ZK-073`). Members check each past edit under those keys, and a copy of a key the account
wrapped opens under them (`SRV-477`). The signed entries of each log stay too. A new sign-in under
the same address opens another account, which holds nothing (`SRV-484`).

**What the deletion of an account does not do.**

* It does not unsay what the user wrote in a document of others. Those edits and messages stay.
* It does not take back a key. A departure owes a rotation, and the next member who writes posts it
  (`SRV-122`). This limit belongs to every departure, not to the deletion.
* It does not send the edits that wait on another tab or another device. They are lost, and the last
  question says so.
* It does not free a direct message at once. Its bytes count against no account. They go when the
  last other member leaves it or deletes their account (`MURMURE-245`).
* It does not reach a device that is offline. That device learns of the deletion at its next
  renewal, which answers `ACCOUNT_DELETED` (`SRV-479`).
* It does not erase the backups of the operator, which keep the row for as long as they last.
* It does not stop a read under an access token already minted, fifteen minutes at most.

**Why the access token carries the signing key.** The live write path verifies a signature per
delta. Reading the key from the token turns that into a local comparison. A lookup per delta would
instead put a query on the hottest path the relay has (`ambre-spec-broadcast.md`).

**A session before the keys.** A provider account exists before its keys, because the client
derives them after the provider answers. Until the one-shot key write lands, the session carries
no signing key. The profile, the master material, the key write and the sign-out accept it. Every
other route and the socket refuse it as a setup still owed. The key write answers with a new pair
under the key it stored (`SRV-027`).

A key write can land while another pair of the account stays keyless: a second tab, or a page
reloaded during the setup. The renewal of a keyless pair reads the register, so the next pair
carries the registered key (`SRV-320`). The read of the key happens only for a keyless pair.

**An account before its keys.** It stores none, rather than a stand-in. The search, the key lookup
and the invite pass over it, so no document key is ever wrapped to it (`SRV-163`).

**A renewal is a rotation.** The claim of a refresh token is atomic, where read-then-delete would
let two callers holding one token both mint a session. A stolen token replayed after its owner used
it is therefore refused rather than honoured (`SRV-009`).

**The store keys hold a hash.** The ephemeral store names a refresh token and a sign-in state by
the SHA-256 of the value. A copy of the store then signs nobody in (`SRV-267`). The relay takes
`sha2` for it: a hash with no key, already in the tree through `ambre-crypto`. It grants none of
the capabilities `ZK-004` bans.

**What the relay stores of an account.**

| Field | Form on the relay |
|---|---|
| the address, and whether a provider verified it | plaintext (`SRV-028`, `SRV-029`) |
| the display name | plaintext, trimmed and bounded in length (`SRV-234`), with no hidden character (`SRV-422`) |
| the master material, and the salt that derives its key | sealed by the client, opaque here (`ZK-003`) |
| the signing key, the exchange key, the X-Wing key and the ML-DSA-65 key | plaintext public halves; an account set up before `SRV-410` holds no post-quantum key |
| the provider, its issuer and the subject, where a provider established the account | plaintext |

The master material is written once and refused afterwards. Overwriting the public keys would
leave every document key already sealed to the previous exchange key unopenable (`SRV-030`).
A passphrase change re-seals the material alone and moves neither public key.

**One signing key, one account.** A member list shows every member's signing key. An outsider who
registered a member's key under an account of their own would, once invited, take that member's
edits from attribution. So the register refuses a second account under a registered key at the
first key store (`SRV-293`).

**The first key store proves the key.** The unique index stops a second registration of a key, not
the first. An outsider could still register a member's key before the member does. So the client
signs the account and the four keys with the signing key it registers. The relay verifies the
signature under that key before it writes, and refuses a proof another key signed
(`SRV-294`).

The account in the proof binds it to one account: a proof read on the wire registers the key
nowhere else. The domain separates this signature from every other signature of the account.

**A reclaim tells the inviters.** A reclaim renames the address of the self-asserted account, and
leaves its member rows and wrapped keys. Each member who invited that account wrapped a document
key for an address no provider proved. The relay reads those inviters in the transaction of the
reclaim. It then sends each one `AddressReclaimed` on its own topic, naming the document and the
member (`SRV-295`).

A notice is best-effort. An inviter that misses it still reads the member list, which shows the
member unproven and without the address.

**A reclaim tells the account that lost the address.** The account answer of the relay carries a
reclaim flag (`SRV-321`). The relay reads it off the stand-in address that the reclaim writes, so
the flag needs no column. The flag reaches the next session of that account, even when the account
was offline at the reclaim. The launcher names the reclaim (`ambre-spec-launcher.md`,
`CHROME-146`).

**A re-seal proves the seal it replaces.** A passphrase change and a recovery each replace the
sealed master material. A session alone does not authorize the write: a stolen session would
replace the seal and lock the owner out of the seed. The client signs a proof with the account's
signing key, which only the seed derives. The proof covers three values after its own domain:

| Part | Why |
|---|---|
| the salt of the seal the client read | each seal draws a fresh salt, so the salt names one seal |
| the new salt | the relay stores the pair, and a swap of either part fails the proof |
| the new sealed seed | last, after two fixed widths, so no two inputs share a transcript |

The relay verifies the proof under the signing key the account registered, and refuses a proof
another key signed (`SRV-278`). It then writes only while it still holds the named seal, in one
statement. A replay, or a second re-seal that read the same seal, names a seal already replaced
and is refused (`SRV-279`). The domain separates this signature from every other signature of the
account. The relay verifies an Ed25519 signature here, the one act `SRV-012` allows it.

**The socket's token.** A browser socket carries no header of ours. The upgrade therefore takes its
token in the address, and the relay verifies it exactly as it verifies a header. A refusal closes
with a
code of its own, so a client renews rather than backs off (`ambre-spec-broadcast.md`, `SRV-046`).

**Code.**

* `crates/ambre-server/src/routes/auth.rs` -- the three ways in, and the renewal;
* `crates/ambre-server/src/oidc.rs` -- the provider handshake and the claim checks;
* `crates/ambre-server/src/auth.rs` -- the extractors, and the one place a pair is minted;
* `crates/ambre-server/src/jwt.rs` -- the signing key, the claims and the verification;
* `crates/ambre-server/src/account.rs` and `db/account.rs` -- the deletion of an account;
* `crates/ambre-server/src/routes/keys.rs` -- the one-shot key write and the re-seal;
* `crates/ambre-server/src/db/users.rs` -- the address namespace and the reclaim rule;
* `crates/ambre-sync/src/kept/session.rs` -- the session the device keeps across a reload.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| the sign-in screen opens | it asks the relay which ways in this deployment offers (`ambre-spec-launcher.md`) |
| a person chooses their provider | the relay answers with an address to visit, and remembers the handshake for ten minutes |
| the provider returns | the relay exchanges the code, upserts the account and answers the pair |
| a person signs up with a passphrase | the client derives the keys, the relay stores the sealed material and answers the pair |
| an access token nears the end of its announced lifetime | the client renews the pair ahead of the expiry, once (`ambre-spec-sync.md`, `SYNC-183`, `SYNC-184`) |
| a request is refused for an expired token | the client renews once, as the fallback, and replays it (`ambre-spec-sync.md`, `SYNC-062`) |
| the socket is refused on authentication | the client renews and reopens, with no action from the person (`SYNC-063`) |
| a person signs out | the device erases the kept session, the refresh token is revoked, and the access token dies at its own expiry (`SRV-324`) |
| the page reloads | the client renews the token the device kept, and the same person is signed in with no provider round trip (`SRV-323`) |

What a person sees of all this is a sign-in screen and a session that survives a page reload. The
third thing is an authentication error asking them to sign in again. `ambre-spec-launcher.md` says
where each of those is drawn.

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| A signed token plus a revocable refresh token | a cookie session, which is what the relay carried until the two-instance split | the client's network belongs to a worker, and the browser attaches a cookie to neither its socket nor its worker requests reliably. A cookie is also an ambient credential, so every mutating route would need protection against a forged cross-site request -- a token the client attaches deliberately needs none |
| Revocation lives on the refresh token, not on the access token | a single stateless token with no refresh | nothing can revoke it before its expiry. A token verified locally is what removes a lookup from the write path, and a token that can be revoked cannot be verified locally: keeping the short one stateless and the long one revocable buys both, and bounds the loss to one lifetime |
| The signing key comes from one seed the deployment shares | a key per process | it works until the second instance: every instance must accept every other instance's token, and a per-process key makes a client's session depend on which instance answers. Absent the seed, the process refuses to start outside development mode rather than minting tokens no sibling can read (`SRV-024`) |
| The token carries the caller's signing key | reading the key from the register on every delta | the write path verifies a signature per delta, so a lookup there is a query per keystroke burst. The claim is minted from the register at sign-in, so it is as fresh as the session (`ambre-spec-broadcast.md`) |
| A provider-verified address wins over a self-asserted one | first claimant wins, which is what the namespace rule alone produced | the address is what a share resolves against, so letting anyone assert any address turns a signup form into a way to squat a person's identity and receive documents meant for them. The verified claimant reclaims it, and the unverified account keeps everything except the address (`SRV-029`) |
| The master material is written once | letting the write repeat | it reads like an idempotent upload and is not: a second write replaces both public keys, and every document key already sealed to the previous exchange key stops opening. The failure is silent and total -- the account loses every shared document it had |
| A re-seal carries a proof signed by the account's key | the session alone, which is what the route took until audit `P3` | a session is a bearer token. Whoever steals one replaces the sealed seed under a passphrase they chose, and the owner's own passphrase no longer opens it. The signing key never leaves the client, so a stolen session cannot sign (`SRV-278`) |
| The proof names the seal it replaces, and the relay writes over that seal alone | the relay builds the proof's transcript from the seal it holds | a proof over a seal already replaced then fails as a bad signature. The client cannot tell a concurrent re-seal from a fault, and retries nothing it understands. A named seal answers `CONFLICT` instead, apart from the `INVALID_SIGNATURE` of a forged proof (`SRV-279`) |
| An account comes from a provider, or from the development sign-in | an account setup that takes a self-asserted address, which the relay served until audit `W67` | the address is what a share resolves against. A setup lets an outsider claim a person's address first and receive the keys of every document shared to it. The reclaim only renames the address later, after the keys are wrapped (`SRV-319`) |
| The first key store carries a proof the registered key signs | the session alone, with the unique index of `SRV-293` | the index refuses a second registration, not the first. An outsider who registers a member's key first takes that member's edits from attribution once invited. The signing key never leaves the client, so only its holder signs (`SRV-294`) |
| The proof signs the account | a challenge the relay mints and keeps | the account already names one registration, and a challenge adds a round trip and a record to expire. A proof over another account fails, so a proof read on the wire registers nothing (`SRV-294`) |
| A renewal of a keyless pair reads the register | a keyless pair stays keyless until a sign-in | a page reloaded during the setup holds a keyless pair while its first store lands. The socket refuses that pair, and its renewal would never carry the key. Only a keyless pair reads the keys of the register (`SRV-320`) |
| A provider account is keyed by the issuer and the subject | the provider word and the subject, which the relay keyed by until the `oidc` provider | a subject is unique within one issuer alone. A relay that changes its issuer, or a `google` provider discovered at another issuer, would sign two people in to one account (`SRV-344`) |
| The client build names the issuer of the `oidc` provider | the relay names it to the client in its configuration answer | the client would then follow any host a relay names, and `CHROME-139` exists to refuse that. The build names the host, so a relay alone cannot move it |
| The key set is fetched again on an unknown key id, once a minute at most | the key set of the discovery, kept until a restart | a provider that rotates its key would refuse every sign-in until the relay restarts (`SRV-342`) |
| The self-hosted stack names the issuer of the organization | an identity provider served by the stack, under the origin of the suite | a page of the provider under the origin of the client reads what the client keeps on the device. A second origin needs a second name and certificate, and an organization that leaves a provider already runs its directory |
| The development sign-in derives its keys from the name | a fixture account with a stored passphrase | it is a secret to store and keep in step for an account whose only requirement is to be the same on every run. Deriving from the name gives that with nothing stored, and the switch that enables it is off by default |
| The kept session is sealed under a WebCrypto key that cannot be exported | the refresh token in `localStorage`, in the clear | any script of the origin reads it whole, and a copy of the profile directory carries it away. A key that cannot be exported keeps the bytes of the seal key out of every script, so a copy of the storage alone opens nothing |
| The device keeps the seed beside the refresh token | a passphrase prompt at every reload, to open the sealed seed the relay stores | the call proofs and every reload would wait on a person. The owner chose a session that survives a reload, sealed on the device (`SRV-323`) |
| The row of a deleted account keeps its public keys | delete the row | each reference to it would go or break. A member could no longer check who signed a past edit, nor open a copy of a key the account wrapped |
| A user settles what they share before the deletion | the relay picks a new owner, or deletes the document for everyone | the relay cannot sign a change of role. A delete would take the work of others, and the owner of the project ruled that the user decides (2026-12-25) |
| A trigger refuses a row for a deleted account | a check in each query that writes one | one query without the check would revive an account in part. The trigger reads one row by its key, on tables a user writes seldom |
| A device names itself, and the relay stores the name sealed | the relay stores the user agent of the sign-in | a user agent names the exact versions of a browser and a system, and a backup would hold one per device of each account. The relay still sees that header on each request, so the seal protects what it stores and not what it is sent (`ZK-072`) |
| A renewal reads the row of its session | a mark in the ephemeral store per ended session | a mark lost with that store signs an ended device in again. The row is the proof that a session lives, so a lost store ends a session and never revives one. The cost is one query per renewal, about four an hour for a device in use |
| The register is read when a socket opens, never when a token is checked | a session read on every request | the check of a token would wait on a store at each request and each delta (`SRV-090`). The requests an ended session can still send are bounded by one token lifetime |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A relay names one OpenID Connect issuer.** The deployment reads the credentials of Google and
  of one issuer, and a client build offers one of the two.
* **The relay never expires an account.** An account goes when its user deletes it, and no delay
  removes one that nobody uses.
* **No client deletes an account yet.** The relay holds its half, and the client signs neither the
  departures nor the deletion.
* **A deletion needs the passphrase.** A user who lost it recovers the account first, and an account
  that never stored a key signs nothing. No route deletes either one.
* **A document says nothing while its page has no session.** Seen on 2026-12-29 with the
  development sign-in: the relay answered `429`, and the page showed "Loading..." for 150 s with no
  word.

---

## 7. WHAT THIS DOCUMENT DOES NOT OWN

| Question | Owner |
|---|---|
| Where the passphrase is turned into a key, and by what | `ambre-spec-zero-knowledge.md`, `ZK-003` |
| Where the client keeps its two tokens, and what wipes them | `ambre-spec-sync.md`, `SYNC-060`, `SYNC-066` |
| What a sign-in screen shows, and what happens after it | `ambre-spec-launcher.md` |
| What a fingerprint of a public key is, and who compares one | `ambre-spec-key-verification.md` |
| Which key opens a document once a caller is known | `ambre-spec-membership.md` |
| The pipeline a verified caller then goes through | `ambre-spec-server.md` |
| The socket the token opens, and its close codes | `ambre-spec-broadcast.md` |
| What is verified where, and by which tier | `ambre-spec-testing.md` |
