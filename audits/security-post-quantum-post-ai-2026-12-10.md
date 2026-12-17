# AMBRE -- SECURITY ANALYSIS: POST-QUANTUM AND POST-AI

> What Ambre must change so that its guarantees hold against a quantum computer and against an
> attacker who uses AI at scale. One analysis, one target design, one ordered plan.
> **Date:** 2026-12-10. **Requested by:** the owner. **Status:** analysis, not normative. No contract
> row cites it yet; section 9 lists the rows it proposes.
>
> **Review, 2026-12-10.** An independent review found three flaws in the target design and several
> errors. Section 10 corrects them, and it wins over sections 0 to 9 where they differ. Sections 0
> to 9 stay as written.

---

## 0. VERDICT

* Ambre seals content with 256-bit symmetric primitives. A quantum computer does not break them.
* Ambre distributes every key through X25519 and authenticates every act through Ed25519. A
  cryptographically relevant quantum computer (CRQC) breaks both.
* The X25519 wraps are the urgent part. The relay stores them by design, so any copy of its database
  is a corpus that a future CRQC opens. This threat is "harvest now, decrypt later" (HNDL).
* One broken wrap opens the whole history of a document. The key chain seals each older key under
  the newer one (`ambre-spec-key-rotation.md`, the key chain).
* The MVP has not shipped (`ambre-spec-zero-knowledge.md`, the sealed seed). No production corpus
  exists, so no corpus can have been harvested. Every format can still change without a migration.
* **Recommendation:** make the key distribution hybrid post-quantum before the MVP ships. Use X-Wing
  (X25519 plus ML-KEM-768) for every wrap, and a hybrid Ed25519 plus ML-DSA-65 signature for every
  trust anchor. Keep Ed25519 alone on each delta and each presence sample, under a hybrid checkpoint.
* The post-AI threats do not change the primitives. They raise the priority of four existing items:
  the served code (`ZK-040`), the hostile parsers, the out-of-band key check and the accepted
  metadata.

---

## 1. TRIGGER AND SCOPE

On 2026-12-03, Amazon, Anthropic, Apple, Cloudflare, Google, Microsoft, OpenAI, Oracle and SpaceX
published a joint statement on the transition to post-quantum cryptography. The CEO of Cloudflare
wrote that the signers "were briefed on something", and called the target standards "post-AI".

This analysis does not depend on the content of that briefing, which is not public. It reads the
statement as a signal that the date of a CRQC is less certain, and probably earlier, than the
plans of 2024 assumed. The recommendations hold under each reading.

**Scope.** Every public-key primitive of the workspace, and every format that carries a key, a wrap
or a signature. The transport, and the parts of the threat model that AI changes. The specs of
`specs/1-Foundations/` and the code of `crates/` were read on 2026-12-10.

**Out of scope.** The identity provider of a sign-in. Its tokens are signed under the keys of the
provider, which Ambre does not choose.

---

## 2. THREAT MODEL

| ID | Threat | Retroactive | What it breaks in Ambre |
| :--- | :--- | :--- | :--- |
| `T1` | HNDL: an attacker stores ciphertext and public keys today, and runs a CRQC later | yes | every X25519 exchange: the document key wraps, the call sender key wraps, the escrow as designed, the key exchange of TLS and DTLS |
| `T2` | Forgery: an attacker with a CRQC derives a private key from its public key | no | every Ed25519 signature made after that date: deltas, log entries, key links, confirmations, re-seal proofs, access tokens, link receipts, call admissions |
| `T3` | Transition forgery: an identity moves to a new key after a CRQC exists | -- | a binding of a new key signed by the old Ed25519 key proves nothing once `T2` holds. A binding must be signed **before** |
| `A1` | Uncertain dates: AI speeds up the research on quantum algorithms and on error correction | -- | the margin of every plan. A plan that waits for a known date is the wrong plan |
| `A2` | AI-assisted cryptanalysis of the young schemes | -- | a scheme used alone. ML-KEM and ML-DSA date from 2024. A hybrid holds while one of its two halves holds |
| `A3` | AI finds implementation bugs at scale | -- | the parsers of hostile input, the access control of the relay, the dependencies |
| `A4` | AI correlates metadata at scale | -- | the accepted leaks of `ambre-spec-zero-knowledge.md section 2`: the membership graph, the timing and the size of each delta |
| `A5` | AI generates passphrase guesses in the order a person chooses them | -- | the estimate of the strength floor (`ZK-035`) for a passphrase a person chose |
| `A6` | AI synthesizes a voice or a face in real time | -- | the out-of-band check of a fingerprint read aloud (`CHROME-072`) |
| `A7` | AI makes a targeted attack cheap | -- | the page served to one chosen user (`ZK-040`) |

The relay is hostile (`ambre-spec-zero-knowledge.md section 2`). The attacker of `T1` is therefore
the relay itself, a thief of its database or of a backup, or a recorder of its traffic.

---

## 3. INVENTORY OF THE PUBLIC-KEY LAYER

Read on 2026-12-10 from the specs named in each row and from `crates/`.

| Use | Primitive | Key lifetime | Stored or seen by the relay | Threat | Source |
| :--- | :--- | :--- | :--- | :--- | :--- |
| Wrap of a document key for a member | X25519 static-static, HKDF pair key, XChaCha20-Poly1305 | static, derived from the Master Seed | `doc_key_enc`, `exchange_pubkey`, the wrapper of record | `T1` | `ambre-spec-membership.md section 3`; `SYNC-073`, `SYNC-289` |
| Key chain of a document | XChaCha20-Poly1305: the older key sealed under the newer | -- | every link | none alone; amplifies `T1` | `ambre-spec-key-rotation.md`, the key chain |
| Wrap of a call sender key | X25519 between two join keys, HKDF, AEAD | ephemeral, one per join | the signed join and each wrap it forwards | `T1`, if the relay records | `ambre-spec-call-media.md section 3`; `ZK-022` |
| Escrow of a member seed (not built) | sealed to the public key of the organization | static | the escrow column | `T1`, on the Master Seed itself | `ambre-spec-organizations.md section 3` |
| Identity of an account | Ed25519 signing key | static, derived from the Master Seed | `signing_pubkey` | `T2`, `T3` | `ZK-009` |
| Signature of each update and each presence sample | Ed25519 | static | each frame | `T2` | `SYNC-018`; `ambre-spec-sealed-envelope.md section 3` |
| Membership log entry, key link, snapshot confirmation, registry entry | Ed25519 | static | stored | `T2`, `T3` | `SYNC-132`, `SYNC-116`, `AUTHOR-019`, `AUTHOR-038` |
| Re-seal proof of a recovery or a passphrase change | Ed25519 | static | verified by the relay | `T2`: a forger replaces the sealed seed and locks the account out | `SYNC-254`; `SRV-278` |
| Access token, call admission | Ed25519, relay seed | 15 minutes | minted by the relay | `T2`, low | `SRV-025`; `ambre-spec-call-media.md` |
| Link receipt of a thread | Ed25519, relay seed | per install | minted by the relay | `T2`, low | `ZK-057`, `ZK-058` |
| Fingerprint of a contact | hash over the signing key and the exchange key, 160 bits | -- | public | `T3`: it pins the classical keys alone | `CHROME-048`, `CHROME-140` |
| Sealed Master Seed | Argon2id, XChaCha20-Poly1305 | -- | `master_key_enc`, `master_key_salt` | none from a CRQC | `ZK-047` |
| Recovery words | the 256 bits of the Master Seed | -- | never | none | `ZK-043` |
| Sealed `.ambre` file | Argon2id, XChaCha20-Poly1305 | -- | never | none from a CRQC | `DOCFILE-010` |
| Kept session | AES-GCM, WebCrypto key that cannot be exported | -- | never | none | `ZK-051` |
| Transport to the relay | TLS, terminated by Caddy | ephemeral | -- | `T1` on metadata and access tokens | `deploy/compose/Caddyfile` |
| Transport to the SFU | DTLS of `dimpl`, with SRTP | ephemeral | -- | `T1` on the headers alone: each chunk is sealed inside | `ZK-004` |

**The root of trust is already post-quantum.** The Master Seed is 256 random bits. The passphrase
seal, the recovery words and every derivation from the seed are symmetric. A CRQC that breaks an
X25519 exchange key recovers that scalar, and never the seed: BLAKE2b is one-way. So new
post-quantum keys can derive from the seed of each account, under new frozen domains. No recovery
phrase changes.

---

## 4. FINDINGS

Severity reads the impact on the guarantees of `README.md`, and the window before the MVP.

### PQ-01 -- Critical -- The document key wraps are open to harvest now, decrypt later

**Evidence.** A wrap seals the document key under a pair key that HKDF derives from an X25519
exchange between two static keys (`ambre-spec-membership.md section 3`, the wrap). The relay stores
the wrap, the public key of the recipient and the public key of the wrapper of record. That set is
exactly what an X25519 break needs.

**Amplification.** The key chain seals each older key under the newer key. So the current wrap of
**one** member opens every key the document ever had, and every delta the relay stores. A document
is as strong as the weakest exchange key among its members, not as its own wrap.

**Why now.** No production corpus exists before the MVP ships. After the release, each day adds
wraps that no later migration can protect. A copy of the database taken before the migration keeps
its old wraps for ever.

**Recommendation.** Wrap version 2: an X-Wing encapsulation to the recipient, then the AEAD of the
key (section 6.3). Refuse version 1 at release, as `ZK-047` refuses a seed sealed without its
version.

### PQ-02 -- Critical, design -- The escrow as designed seals a Master Seed to a classical key

**Evidence.** "A member seals their own seed to the organization's public key"
(`ambre-spec-organizations.md section 3`, the escrow as designed). The relay keeps the deposit. A
CRQC that breaks that key recovers the seed, and every key the seed derives. The post-quantum keys
of section 6 derive from the same seed, so they fall too.

The register already fixes the classical key: `organizations.org_pubkey` is typed
`FixedBytes<ExchangePublicKey>`, 32 bytes (`crates/ambre-server/src/db/orgs.rs:147`). No client
code seals a deposit yet, so no layout exists to migrate.

**Recommendation.** The `Split-secret organization recovery` Story (`ambre-roadmap.md`) seals each
deposit with X-Wing, and splits the decapsulation seed of the organization by Shamir secret sharing. Secret sharing is
information-theoretic, so a CRQC gains nothing from a share. Write that rule into
`ambre-spec-organizations.md` before the story starts.

### PQ-03 -- High -- The sender key wraps of a call are open to a recording relay

**Evidence.** Each joiner draws an X25519 key for the call and signs it. Each pair of participants
derives a wrapping key from the exchange of their two join keys, and the relay forwards each wrap
(`ambre-spec-call-media.md section 3`). `ZK-022` forbids the relay to keep any of it after the call.
A hostile relay keeps it anyway, and the SFU forwards every sealed chunk. Together, the two recordings
open the call once a CRQC exists.

**Recommendation.** The join key becomes an X-Wing key, and each wrap becomes an encapsulation to
the join key of the recipient. Section 7 gives the cost.

### PQ-04 -- High, time-critical -- The identity of an account pins classical keys only

**Evidence.** A fingerprint covers the signing key and the exchange key (`CHROME-140`). A log entry
names both (`SYNC-197`). A PeerID derives from the signing key (`AUTHOR-001`). Every pin, every walk
and every authorship check thus trusts Ed25519 and X25519 alone.

**Why time-critical.** After a CRQC exists, a statement "my new key is K", signed by the old Ed25519
key, proves nothing (`T3`). An identity must therefore hold its post-quantum keys before that date.
Before the MVP, the cost is a format change. After it, the cost is a re-verification of every pin by
every user, out of band.

**Recommendation.** An account holds four public keys from its setup on: Ed25519, ML-DSA-65, and the
X-Wing key, whose classical half is X25519. The fingerprint version 2 covers all of them
(section 6.4).

### PQ-05 -- Medium -- Ed25519 signs every act, with no path to a stronger signature

**Evidence.** See the inventory. A forgery is not retroactive (`T2`). But after a CRQC, a forger
writes a log entry, a key link, a snapshot confirmation or a re-seal proof under any member's key.
The re-seal proof is the worst case. The relay accepts it (`SRV-278`), so a forger replaces the
sealed seed of an account and locks its owner out.

**Recommendation.** Sign each trust anchor with a hybrid signature: the log entries, the key links,
the snapshot confirmations, the registry entries and the re-seal proofs. Keep Ed25519 alone on each
update and each presence sample, under a hybrid checkpoint (section 6.5). A hybrid signature on
each delta costs 3 373 bytes, which section 7 refuses.

### PQ-06 -- Medium -- A log entry rides in every update and every presence sample

**Evidence.** Each update and each presence sample carries the last entry of the log its author
read, under its signature (`SYNC-218`, `SYNC-262`). The budget is 232 bytes for an entry, 250 at its
ceiling (`ambre-spec-budgets.md section 1`). An entry that names two post-quantum public keys and
carries a hybrid signature weighs about 6.8 KB.

**Recommendation.** An entry names each post-quantum public key by a 32-byte digest. The account
record holds the keys, served once. The entry carries both halves of its signature in the log.

A frame carries the entry with its Ed25519 half alone. The walk of the log checks both halves. The
frame only serves to detect a withholding relay, so its classical signature is enough.

### PQ-07 -- Medium -- The transport has no stated key exchange

**Evidence.** Caddy terminates TLS behind the SNI router of `deploy/compose/nginx.conf`. The image
is `caddy:2.10.2-alpine` (`deploy/Dockerfile:149`). Caddy 2.10 offers `X25519MLKEM768` by default,
and current Chrome and Firefox offer it too. No `curves` directive exists in `deploy/`, so the
default applies. No rule of the corpus states it, and no check holds it.

TLS carries the access tokens and every metadata field of `ZK-007`. The SFU runs DTLS 1.2 through
`dimpl`, which offers no hybrid group. That DTLS carries the packet headers only.

**Recommendation.** State the hybrid key exchange of the front as a rule, and hold it with a check
that reads the negotiated group. The DTLS of the SFU can wait: each chunk is sealed inside it.

### PQ-08 -- Medium -- Four formats carry no version byte

**Evidence.** Read on 2026-12-10 from `crates/`:

| Format | Layout | Version |
| :--- | :--- | :--- |
| Wrapped document key | `version, nonce, ct`; only 73 B or 105 B accepted (`ambre-core` `WRAPPED_DOC_KEY_LENGTHS`) | `WrapVersion::V1`, bound in the additional data |
| Sealed Master Seed | `version, nonce, ct`, 73 B | `SeedVersion::V1` |
| Standalone object: a name, a media blob, a key link | `layout, key_id, author_pk, sig, tag, nonce, ct` | `ObjectLayout::V1` |
| Signed join of a call | exactly 192 B (`SIGNED_JOIN_LEN`, `ambre-crypto/src/call/chunk.rs:102`) | **none**: a domain string in the transcript alone |
| Wrapped sender key of a call | exactly 217 B (`WRAP_LEN`, `call.rs:108`) | **none** |
| Membership log entry | fixed keys of 32 B, a signature of 64 B with no length prefix | **none**: the domain `ambre-membership-entry-v3` alone |
| Stored delta, snapshot blob | bare postcard | **none**: only the frame byte `Version::V5`, which needs an exact match |

`PublicKey` and `ExchangePublicKey` are `[u8; 32]`, and `Signature` is `[u8; 64]`, in `ambre-core`.
Every format above inherits those widths.

**Recommendation.** Give each format of the table a version byte, or an algorithm byte, in the same
change that adds the hybrid. A domain string inside a transcript tells the verifier nothing before
it parses the fixed widths.

### PQ-09 -- Low -- The symmetric layer needs no change

XChaCha20-Poly1305 with 256-bit keys, BLAKE2b, HMAC-SHA256, HKDF-SHA256, Argon2id and AES-256-GCM
keep a quantum margin of at least 128 bits. The algorithm of Grover gives a square-root speed-up at
best, and it does not run in parallel well. No change is recommended.

### AI-01 -- High -- The served code is the cheapest attack, and AI makes it cheaper

**Evidence.** `ZK-040` is the one `human-review` row of the boundary. A relay can serve a changed
page to one chosen user. No audit of the page the others receive finds it
(`ambre-spec-zero-knowledge.md section 2`, the code the relay serves). Every primitive of this
analysis is irrelevant against that page: it reads the keys after the unwrap.

**Recommendation.** Make an out-of-origin check of the client digest a security story of V1. A
browser extension compares each served file with the release manifest. A post-quantum
migration without it protects the harvest, and leaves the live session open.

### AI-02 -- Medium -- Hostile parsers are where an AI looks first

**Evidence.** Ambre parses hostile input in many places: the office codecs, the `.ambre` file, the
wire, the formula language, Markdown. `fuzz/fuzz_targets` holds eight targets on 2026-12-10:
`docfile`, `formula`, `markdown`, `prose_import`, `sealed`, `toile_file`, `trame_file` and
`wire_decode`. The `fuzz` job of `.github/workflows/ci.yml` runs each for 60 s in the full lane.

* No target reaches the Word, Excel or OpenDocument readers. `toile_file` alone reaches the
  PowerPoint reader.
* That target feeds raw bytes to a zip reader. Random bytes rarely form a valid archive, so the
  XML readers behind the archive see few inputs.
* No `unsafe` code limits memory corruption. A logic bug, a panic or an unbounded allocation is
  still a denial of service for every peer of a document.

**Recommendation.** One structure-aware fuzz target per office codec: a valid archive around fuzzed
XML parts. One target per decoder of the relay. One known-answer test per new primitive, from the
vectors of its standard.

### AI-03 -- Medium -- A voice read aloud is no longer an out-of-band channel

**Evidence.** A fingerprint is "readable aloud" (`CHROME-072`), so two people compare it over a call
or a voice message. A real-time voice clone defeats that comparison on a channel that the attacker
controls. The key transparency log is planned for V2 (`README.md`, the pillar "Security").

**Recommendation.** The verification dialog names the channels that hold: in person, or inside an
Ambre call whose keys were verified before. Add a scan of a QR code in person. Move the key
transparency log to V1. A transparency log also carries the post-quantum binding of each identity,
which `T3` makes urgent.

### AI-04 -- Medium -- The accepted metadata becomes a signal

**Evidence.** The relay learns the membership graph, the timing of each delta and its size
(`ambre-spec-zero-knowledge.md section 2`, accepted leak). A model trained on that pattern infers
who works with whom, when and on what kind of content. The length of a Murmure message reveals much:
a short reply, a long paragraph, a pasted link. The media address is a hash of the plaintext, a
defect that the spec already names.

**Recommendation.** Pad each sealed Murmure segment delta to a bucket size, for example powers of
two from 256 bytes. Fix the media address, which the spec already states as a defect, before the
MVP ships. Keep the membership graph as an accepted leak: section 4 of the zero-knowledge spec already
argues it.

### AI-05 -- Low -- A model guesses chosen passphrases in a better order

**Evidence.** The floor of 48 bits rests on a compact estimator (`ZK-035`, the estimator). A
generative guesser tries human choices in a better order than the estimator assumes. The cost of
each guess does not change: one Argon2id derivation of 64 MiB.

**Recommendation.** Keep the floor and the cost. Offer a generated passphrase of five EFF words
(64.6 bits) as the default of the setup form. A generated passphrase owes nothing to the order of
human choices.

---

## 5. WHAT A HYBRID MEANS, AND WHY HYBRID

A hybrid KEM combines X25519 and ML-KEM-768, so that the shared secret holds while one of the two
holds. A hybrid signature is two signatures over one transcript, and a verifier requires both.

* ML-KEM and ML-DSA were standardized in August 2024 (FIPS 203, FIPS 204). The lattice problems
  under them are older, but the schemes are young. `A2` makes a scheme used alone a bet.
* X25519 and Ed25519 hold against every classical attacker today. They cost 32 bytes of key and 64
  bytes of signature.
* A hybrid costs the sum of the two. It loses nothing of the classical security that Ambre has now.

---

## 6. TARGET DESIGN

### 6.1 Primitives

| Role | Primitive | Public key | Ciphertext or signature | Standard |
| :--- | :--- | :--- | :--- | :--- |
| KEM | X-Wing: X25519 plus ML-KEM-768, combined by SHA3-256 | 1 216 B | 1 120 B | IETF CFRG draft `draft-connolly-cfrg-xwing-kem` |
| Signature of a trust anchor | Ed25519 plus ML-DSA-65 | 32 B plus 1 952 B | 64 B plus 3 309 B | RFC 8032, FIPS 204 |
| Signature of a delta, a presence sample | Ed25519, unchanged | 32 B | 64 B | RFC 8032 |
| Symmetric layer | unchanged | -- | -- | -- |

**X-Wing over a combiner of our own.** X-Wing fixes the combiner, the order of the inputs and the
test vectors. A combiner of our own is a protocol of our own, which a reviewer must prove. Its
private key is one 32-byte seed, which suits a derivation from the Master Seed.

**The implementation.** A pure Rust crate, as the pillar "Rust-first" requires. Two candidates on
2026-12-10, each to check at adoption for its audit, its `wasm32` build and its size:

* `libcrux-ml-kem` and `libcrux-ml-dsa` of Cryspen: code extracted from a formally verified model,
  with a portable backend;
* `ml-kem` and `ml-dsa` of RustCrypto: the family of the AEAD and the hashes Ambre already uses.

**Recommendation:** libcrux for ML-KEM, whose proof covers correctness and secret-independent
timing. Pick ML-DSA by the same audit, after a size measure. `deny.toml` admits each new crate in
`ambre-crypto` alone, as it does for `x25519-dalek` (`ZK-004`). The relay links ML-DSA verification
alone, as it links `ed25519-dalek` for verification (`SRV-012`).

### 6.2 Keys from the Master Seed

Two new frozen domains join the two of `ZK-009`:

| Domain | Output | Key |
| :--- | :--- | :--- |
| `ambre-sign-v1` | 32 B | Ed25519, unchanged |
| `ambre-exch-v1` | 32 B | X25519, retired with wrap version 1 |
| `ambre-xwing-v1` | 32 B | the X-Wing decapsulation seed |
| `ambre-mldsa-v1` | 32 B | the ML-DSA-65 key generation seed `xi` |

The recovery words, the sealed seed and the strength floor do not change. An account derives its
four keys at each unlock, as it derives two today.

### 6.3 The wrap, version 2

1. The wrapper encapsulates to the X-Wing public key of the recipient, and gets a ciphertext `ct`
   and a shared secret `ss`.
2. HKDF-SHA256 derives a wrapping key from `ss`, under a new domain, the document, the two signing
   keys and `ct`.
3. XChaCha20-Poly1305 seals the document key under that wrapping key. The additional data keeps the
   binding of `SYNC-289`: the wrap domain, the version byte and the document.
4. The wrapper signs nothing new. The log entry of the invite already names the key identifier
   (`SYNC-123`). A client refuses a key that no writer the log verifies named (`SYNC-200`).

A KEM authenticates no sender, unlike the static exchange of version 1. Step 4 shows that the
membership log already gives that authentication. The checks of an open stay as they are.

**One encapsulation per recipient and per batch.** A Murmure space leave re-keys 50 channels for
200 members (`ambre-spec-budgets.md section 1`). One encapsulation per channel and per member is
10 000 encapsulations and 11.2 MB of ciphertext. The wrapper encapsulates once per member
for the whole batch, and derives each wrapping key from that one secret with the document as HKDF
input. That is 200 encapsulations and 224 KB. The pair key of `SYNC-264` keeps its role with a new
derivation.

**The wrapper of record retires.** Version 2 opens against the private key of the recipient alone.
The column that names the wrapper serves the audit trail only, and `SYNC-034` changes meaning.

### 6.4 The identity and its fingerprint

* The account record holds four public keys: Ed25519, ML-DSA-65, X-Wing. The relay stores 3 200 B
  per account in place of 64 B.
* A log entry names the Ed25519 key in full and each post-quantum key by its digest (PQ-06).
* The fingerprint version 2 hashes the three public keys, under a new tag. It keeps 160 bits and the
  grouping of `CHROME-072`.
* A PeerID keeps its derivation from the Ed25519 key (`AUTHOR-001`). A delta stays Ed25519-signed,
  so the PeerID needs no change.

### 6.5 Signatures

| Object | Signature | Why |
| :--- | :--- | :--- |
| Membership log entry | hybrid; Ed25519 half alone in a frame (PQ-06) | it grants a role and names a key |
| Key link | hybrid | it carries the history of the keys |
| Snapshot confirmation | hybrid | a cold open trusts a snapshot whole on it (`AUTHOR-038`) |
| Registry entry | hybrid | it binds a PeerID to a user (`AUTHOR-019`) |
| Re-seal proof | hybrid | it replaces the sealed seed of an account (`SRV-278`) |
| Signed join of a call | hybrid | it carries the X-Wing join key |
| Update, presence sample | Ed25519 | one per keystroke; a forgery is not retroactive |
| Access token, call admission, link receipt | Ed25519 | lifetime of minutes, or one install; the relay rotates its seed |

**The checkpoint.** A snapshot confirmation already signs the document, the snapshot, the horizon
and the author. Under a hybrid signature, it vouches for every delta the snapshot folds. So a
forger of an Ed25519 signature after a CRQC cannot rewrite the history under a confirmed snapshot.
It can still forge a new delta, which the next confirmation of another member checks.

### 6.6 Calls

The join key becomes an X-Wing key, and the signed join carries it under a hybrid signature. A
sender wraps its key for each other participant by one encapsulation. The ratchet of a sender key
(`ambre-spec-call-media.md section 3`, the key schedule) stays symmetric and unchanged.

### 6.7 Escrow

See PQ-02. A deposit is an X-Wing encapsulation to the key of the organization. The decapsulation
seed of the organization is split by Shamir, and no share leaves the device of its holder in the
clear.

### 6.8 Transport

The front negotiates `X25519MLKEM768` first. A check in the chart test reads the group of one TLS
handshake. The SFU keeps its DTLS until `dimpl` offers a hybrid group.

---

## 7. COSTS

Sizes are those of the standards. Times are orders of magnitude from published native figures, with
a factor of two to four for `wasm32`. **None is measured on Ambre**: the `crypto` page of
`phone_bench` must measure each before a budget row takes it.

| Item | Today | Target | Delta |
| :--- | :--- | :--- | :--- |
| One wrap of a document key | 73 B, or 105 B with its anchor | 1 120 B of `ct`, about 1 195 B in all | +1.1 KB per member and per document |
| One account record, public keys | 64 B | 3 200 B | +3.1 KB per account |
| One log entry, stored | 232 B | about 3 650 B | +3.4 KB per membership act |
| One log entry, in a frame | 232 B | 232 B | none (PQ-06) |
| One update, one presence sample | Ed25519 | Ed25519 | none |
| Space leave, 50 channels and 200 members | 200 X25519 exchanges | 200 encapsulations | estimate +40 ms; 224 KB on the wire |
| Space leave, naive design | -- | 10 000 encapsulations | refused: estimate +1 s to +2 s and 11.2 MB |
| One call join of 16 participants | 15 X25519 exchanges per joiner | 15 encapsulations per joiner | +17 KB per joiner |
| ML-DSA-65 signature | -- | estimate 0.5 ms to 3 ms on a phone, variable | at each membership act, never per keystroke |
| Sync worker, raw wasm | 1 350 244 B on 2026-12-03, under a ceiling of 1 400 000 (`scripts/wasm_size.py`) | + one KEM, + one signature scheme | estimate +80 KB to +200 KB: **the ceiling must move** |

The size of the Sync worker is the binding constraint. The ceiling leaves about 50 KB, which two
post-quantum schemes exceed. A ceiling rises only through a story row that names the new figure and
the cut tried first (`ARCH-095`). The other path loads the post-quantum code as a module on first
use, as a converter is loaded.

**Recommendation:** raise the ceiling, in story 1 of section 9. A membership act happens at the first open of a shared document. A module fetched on first use would
sit on the critical path of that open.

---

## 8. REJECTED ALTERNATIVES

| Alternative | Rejected because |
| :--- | :--- |
| Wait for the MVP, then migrate | each wrap written after the release stays open in every copy of the database taken before the migration. The window closes at the release |
| ML-KEM alone, with no X25519 | a young scheme alone is a bet (`A2`). X-Wing costs 32 bytes more than ML-KEM-768 alone |
| A combiner of our own | a protocol of our own, which a reviewer must prove. X-Wing fixes it and ships vectors |
| A hybrid signature on each delta and each presence sample | 3 373 B per keystroke and per presence sample, against a delta of about 100 B. A forgery is not retroactive, and the checkpoint covers the history |
| FN-DSA (Falcon) in place of ML-DSA | its signature uses floating point, which is hard to keep constant-time on `wasm32`, and FIPS 206 is not final |
| SLH-DSA for the trust anchors | a signature of 7 856 B at its smallest secure size, and a slow signer on a phone. It suits a release manifest, not a membership act |
| `rustls-post-quantum` over `aws-lc-rs` for the relay | C code, against the pillar "Rust-first". The front already terminates TLS |
| Post-quantum wraps for new documents alone | the key chain makes the weakest wrap the strength of the whole history (PQ-01) |
| MLS for Murmure and calls | `README.md` rejects a second protocol stack for Murmure. One relay and one key hierarchy serve the suite |
| A new Master Seed for the post-quantum keys | the seed is already a symmetric root of 256 bits. A new seed means new recovery words for every account |

---

## 9. PLAN

### 9.1 Proposed stories

Each story would be one row of `specs/ambre-roadmap.md`. This analysis edits no row.

| Order | Story | Milestone | Done when |
| :--- | :--- | :--- | :--- |
| 1 | An account derives and publishes its post-quantum keys | MVP | the four domains of section 6.2 are pinned by a vector test, and the account record holds the three public keys |
| 2 | A document key travels in an X-Wing wrap | MVP | a wrap version 2 opens, a wrap version 1 is refused, and the space leave reads under its budget on the `crypto` page |
| 3 | A trust anchor carries a hybrid signature | MVP | each object of section 6.5 marked hybrid is refused when either half fails |
| 4 | A fingerprint covers the post-quantum keys | MVP | the fingerprint version 2 changes when any of the three keys changes |
| 5 | A call joins and wraps under X-Wing | MVP | a join with a classical key alone is refused, and a call of 16 holds the join budget |
| 6 | The front negotiates a hybrid key exchange | MVP | the chart test reads `X25519MLKEM768` on one handshake |
| 7 | Each office codec has a structure-aware fuzz target | MVP | one target per codec feeds fuzzed XML inside a valid archive, and the `fuzz` job runs it |
| 8 | A Murmure delta hides its length | MVP | each sealed segment delta has a size from the bucket list |
| 9 | A browser extension checks the served client against the release manifest | V1 | the extension refuses a file whose digest the manifest does not name |
| 10 | The key transparency log | V1 | moved from V2; each identity, its post-quantum keys included, is in the log |
| 11 | The escrow seals under X-Wing and splits the organization key | post-V1 | the rule is written in `ambre-spec-organizations.md` now; the story stays where it is |

Stories 1 to 4 share the format changes. They land together, or story 2 lands on story 1 alone.

The open MVP story `One curve25519-dalek, on its fixed line` moves the workspace to `ed25519-dalek` 3
and `x25519-dalek` 3 before 2027-01-31. It touches every call site of section 3. Stories 1 to 5 should
land on that move, not beside it.

### 9.2 Proposed contract rows

| Spec | Row, in substance |
| :--- | :--- |
| `ambre-spec-zero-knowledge.md` | the four derivation domains stay frozen (extends `ZK-009`) |
| `ambre-spec-zero-knowledge.md` | no key that wraps a key, a seed or a sender key MUST derive from a classical exchange alone |
| `ambre-spec-membership.md` | a wrap version 2 MUST bind the document, the two signing keys and the KEM ciphertext |
| `ambre-spec-membership.md` | a log entry MUST verify under both halves of its signature at the walk |
| `ambre-spec-key-verification.md` | a fingerprint MUST cover the three public keys of an account |
| `ambre-spec-organizations.md` | a deposit MUST be sealed under a hybrid KEM |
| `ambre-spec-server.md` | the front MUST offer a hybrid key exchange first |

### 9.3 Decisions for the owner

1. Raise the ceiling of the Sync worker for the two post-quantum schemes, or fetch them as a
   module (section 7). The analysis recommends the raise.
2. Make the post-quantum work a condition of the MVP. The analysis recommends it: section 0 and
   PQ-01 give the reason.
3. Move the key transparency log from V2 to V1 (AI-03).
4. Pad the Murmure deltas, at a cost in bytes that a measure must state first (AI-04).

---

## 10. ADDENDUM: REVIEW OF 2026-12-10

A reviewer with no context of the analysis read sections 0 to 9 against the specs and the code.
Each correction below names the section it replaces. `R-01` and `R-02` were checked again in the
code by the author of the analysis. The others rest on the reference the review gives.

### R-01 -- Critical -- A call wrap by encapsulation alone lets the relay pose as a participant

**Replaces** section 6.6 and the recommendation of `PQ-03`.

**Evidence.** A sender key wrap carries no signature. Its only authentication is the X25519 exchange
between two join keys, each signed by an identity (`crates/ambre-crypto/src/call/chunk.rs:1203`). The relay
forwards every wrap.

With a KEM, the relay encapsulates a sender key of its own to the join key of
B, under the sender index of A. B then opens chunks of the relay as chunks of A. The membership log
names no sender key, so it gives no authentication here. The wrap also carries the generation, the
departures and the heeded removal (`CALL-157`, `CALL-159`), which the relay could then set.

**Correction.** Each pair key derives from two encapsulations, one each way between the two signed
joins. A join is interactive, so each side sends one ciphertext. Only the holders of both join keys
derive the pair key, as with the exchange of today.

### R-02 -- Critical -- A KEM removes the root that an open trusts on its own wrap

**Replaces** step 4 of section 6.3, and the paragraph on the wrapper of record. It also replaces the
claim that "the checks of an open stay as they are".

**Evidence.** An open accepts a copy that this client wrapped itself with no pin
(`crates/ambre-sync/src/key_vouch.rs:370`). The code states why: the relay cannot build such a copy,
because the exchange needs the secret half of the key on both sides (`key_vouch.rs:131`).

Under a KEM, anyone encapsulates to a public key. The relay then serves a copy
"from this client", with an anchor and a log of its own making (`SYNC-104`). Four rules rest on the
authentication of the wrapper: `SYNC-073`, `SYNC-201`, `SYNC-210` and `SYNC-283`. The signing keys in
the HKDF input authenticate nobody: any wrapper writes any key there.

**Correction.**

* No open trusts a copy on its wrapper alone. The holder root goes.
* A hybrid-signed object commits to each wrap: the invite entry, or the key link of a rotation. It
  carries the digest of each wrap of its batch, or one Merkle root for a space leave.
* `SYNC-201` and `SYNC-283` are stated again on the signer of that object.
* The ProVerif model of the wrap story proves this design, not the design of section 6.3.

### R-03 -- High -- A hybrid confirmation launders a forged delta

**Replaces** the checkpoint paragraph of section 6.5.

**Evidence.** A confirmer compares a snapshot with the deltas it replayed (`AUTHOR-016`). It tests a
delta by its Ed25519 signature alone, so a forgery by a quantum computer passes and gets confirmed
under ML-DSA. The author signature of a snapshot (`SYNC-018`) is missing from the table of section 6.5.
A member with a quantum computer forges a snapshot in the name of another writer, then confirms it.
After a quantum computer exists, any holder of the document key writes as any writer, a reader
included (`SYNC-211` rests on the delta signature).

**Correction.**

* The author signature of a snapshot is a trust anchor, and takes the hybrid signature.
* Each author chains the hashes of its deltas. The head of that chain takes a hybrid signature at
  each flush and at each idle.
* The gap from a reader to a writer is stated as an accepted residual, or closed by a key that only
  the writers hold.

### R-04 -- High -- Two signatures over one transcript are a combiner of our own

**Replaces** the hybrid signature of sections 5 and 6.1, and the frame rule of `PQ-06`.

**Evidence.** Section 8 refuses a combiner of our own for the KEM, then defines the hybrid signature
as two signatures over one transcript. The same Ed25519 key signs deltas, frames and hybrid halves.
No byte of the transcript says that a half belongs to a hybrid, so a stripped half is a valid
classical object. A frame entry signed by a member starts a read of the log, a warning and a hold
of every edit (`SYNC-219`, `SYNC-220`). After a quantum computer exists, a member forges the
Ed25519 entry of an owner and freezes its peers.

**Correction.**

* Use the composite signature of ML-DSA-65 and Ed25519 that `draft-ietf-lamps-pq-composite-sigs`
  defines. Pin its revision.
* A frame names its log entry by digest and never carries a half signature. A digest that does not
  resolve against the walked log starts the read of the log.
* The entry stays inside its frame budget only with one digest over both post-quantum keys. Two
  digests and a version byte take 265 B, over the ceiling of 250 B.

### R-05 -- High -- The pin of an invite link pins the classical key alone

**Adds to** `PQ-04`.

**Evidence.** The root of an open by link is the inviter pin, a hash of the Ed25519 key alone
(`crates/ambre-crypto/src/hash.rs:135`; `SYNC-205`, `SYNC-235`, `SYNC-238`). A fingerprint over three
keys fixes nothing for that open.

**Correction.** An inviter pin of version 2 covers the same keys as the fingerprint. The fingerprint
of version 2 exists already (`ambre-fingerprint-v2`), so the new fingerprint is version 3. Section
6.4 is wrong on that number.

### R-06 -- High -- The inventory misses machine access

**Adds to** section 3.

**Evidence.** The machine inbox seals each post to a static X25519 key, and the relay stores the posts
(`MACH-017`). The machine identities sign under Ed25519 (`MACH-018`). The feature is designed and not
built, like the escrow of `PQ-02`. The relay also opens rustls connections to Postgres, to the object
store and to the identity provider, which section 3 omits.

**Correction.** An inbox post seals under X-Wing, and a machine identity takes the composite
signature.

### R-07 -- Medium -- The sealed Master Seed is as strong as its passphrase

**Replaces** the inventory row of the sealed Master Seed, the claim of `PQ-09` for a passphrase seal,
and the severity of `AI-05`.

**Evidence.** The relay stores `master_key_enc`. Its strength is the passphrase, with a floor of 48
estimated bits (`ZK-035`), not the 128 bits of the symmetric layer. A thief guesses offline at any
later date, and the seed derives every post-quantum key of section 6.2. `PQ-02` makes the same
argument for the escrow.

**Correction.** Rate `AI-05` Medium. The generated passphrase becomes a default of the MVP. No
account has forward secrecy for its keys, and no path rotates them; the analysis states both as
open.

### R-08 -- Medium -- The key identifier is the one link from a wrap to the log

**Adds to** section 6.3.

**Evidence.** A key identifier is 16 bytes (`crates/ambre-core/src/key_id.rs:10`). Under step 4 of
section 6.3, that truncated hash alone tied a wrap to the log. A second preimage costs about 2^64
Grover iterations, under a KEM of category 3.

**Correction.** The wrap digest of `R-02` replaces the identifier as the link.

### R-09 -- Medium -- The costs of section 7 are low

**Replaces** the rows of section 7 named below.

* A space leave writes 10 149 wraps for 51 keys, and each member costs two exchanges today
  (`ambre-spec-budgets.md section 1`; `MURMURE-671`). That is about 400 exchanges, not 200. The
  target needs one encapsulation per member and per key batch: 400, about 446 KB. One batch over
  the space key and the channel keys halves that.
* Section 7 omits four costs of a leave:
  * 51 hybrid key links, about 170 KB;
  * the fetch of 200 X-Wing keys, 243 KB;
  * the ML-DSA check of each entry at each walk;
  * a log of 200 entries at 3.65 KB each.
* A ciphertext shared by a batch needs a new relay schema. `WRAPPED_DOC_KEY_LENGTHS` admits 73 B and
  105 B alone (`crates/ambre-core/src/encoded.rs:56`). A wrap of version 2 weighs 1 193 B, or
  1 225 B with its anchor.
* A call of 16: under `R-01`, each joiner sends 15 ciphertexts and receives 15. The join grows from
  192 B to about 4.7 KB for each seat of the roster.
* X-Wing and both lattice schemes need Keccak. No `sha3` crate is in `Cargo.lock`, so the size of
  the Sync worker counts it too.

### R-10 -- Low -- Other corrections

* Section 6.3: the key derivation of a wrap is HKDF over BLAKE2b (`ecdh.rs` of `ambre-crypto`, since removed),
  not HKDF-SHA256. Version 2 names its hash, and its HKDF input names the X-Wing key of the recipient.
* Section 6.5: no rule rotates `JWT_SIGNING_SEED`, `CALL_ADMISSION_SEED` or `THREAD_LINK_SEED`. A
  token is safe because the relay publishes no token key. The link key is public (`ZK-058`), so a
  link receipt is forgeable after a quantum computer exists.
* `PQ-05`: the re-seal route also needs a session, and a hostile relay needs no forgery to refuse a
  re-seal. It is not the worst case.
* `PQ-07`: offering a hybrid group first protects only a client that offers it too. The rule refuses
  the classical groups, or states itself as best effort. The DTLS version of `dimpl` 0.9 is unknown.
* Section 8: `aws-lc-rs` and `ring` already sit in `Cargo.lock` under `rustls`. The argument against
  `rustls-post-quantum` is the pillar, not an absence of C code in the tree.
* Section 6.1: weigh the RustCrypto `x-wing` crate, which ships the combiner. libcrux is Rust verified
  through hax and F*, and its proofs do not cover every backend.
* `AI-04`: the media address is keyed by the document key and binds its document (`SYNC-050`,
  `SYNC-288`). The finding on it is void, and the zero-knowledge spec now says so.
* `PQ-04`, sections 6.2 and 6.4: an account holds three public keys, not four.

### 10.1 Effect on the plan

The rows of `specs/ambre-roadmap.md` named by section 9.1 carry these corrections on 2026-12-10:

| Story | Correction |
| :--- | :--- |
| A document key travels in a post-quantum wrap | `R-02`, `R-08`, `R-09` |
| A trust anchor carries a hybrid signature | `R-03`, `R-04` |
| A fingerprint covers the post-quantum keys | `R-05` |
| A call joins and wraps under X-Wing | `R-01` |
| The setup form offers a generated passphrase | `R-07`: moved to the MVP |
| A machine inbox seals under X-Wing | `R-06`: a new post-V1 row |
| Each author chains its deltas under a hybrid signature | `R-03`: a new MVP row |
| An account rotates its keys | `R-07`: a new V1 row |
