# AMBRE -- FEATURE: THE BLOB STORE, AND THE PRESIGNED LINK

**Type:** Horizontal (framework)

> Everything too large for a wire message lives in object storage, sealed. The relay never carries those
> bytes: it checks who is asking and hands out a link that works once, for a quarter of an hour.

This document owns the object layout, the two links that reach it, and the caps a blob is held to.
What is inside a blob belongs to the document that sealed it.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`. The prefix is `SRV`, shared with
`ambre-spec-server.md` and the four other documents of this layer.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `SRV-004` | `INV` | A snapshot MUST be reachable only through the document it belongs to. | audit `C4`; this spec section 3 | `ambre_server::s3::tests::snapshot_key_validation_scopes_to_document` -- the lookup filters on the document and the snapshot together, so a member of one document cannot name another's | none | verified |
| `SRV-052` | `INV` | A presigned link MUST expire within fifteen minutes. | `ambre-spec-zero-knowledge.md`, `ZK-014` | `ambre_server::s3::tests::a_presigned_url_never_outlives_fifteen_minutes` -- the signer caps any configured lifetime at 900 s, and the test reads the expiry back out of both links | none | verified |
| `SRV-059` | `INV` | The relay MUST NOT hold an address it could compute from a blob's plaintext. | `ZK-007`; `ambre-spec-media.md`, `SYNC-050` | `ambre_sync::media::tests::an_upload_is_addressed_under_the_document_key` -- the relay stores the address the Sync worker names, and the worker names one keyed by the document key, which the relay never holds; `ambre_crypto::tests::a_media_address_needs_the_document_key` -- without that key, the bytes alone do not give it | none | verified |
| `SRV-121` | `INV` | A Murmure channel MUST add no branch to the layout: each of its documents MUST take the layout of a document. | this spec section 3; `5-Murmure/ambre-spec-murmure-schema.md` | structural -- a channel document is a row of `documents`, so the store keys it as any document | none | verified |
| `SRV-138` | `INV` | A media row MUST record the member who uploaded its blob. | this spec section 3 | `ambre_server::routes::tests::handler_tests::an_erase_removes_a_blob_once_its_last_uploader_asks` -- each confirmation records a claim, so two members who upload one address each hold one, and the erase of either reads it, database tier | none | verified |

### 1.2 Issue a presigned link

One gesture in two directions: the relay checks who is asking and what they named, then signs. The
refusals are the same set whichever way the bytes will travel, so the two share a table.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `SRV-053` | `POST` | A presigned upload link MUST bind the size the caller declared. | this spec section 3 | `ambre_server::s3::tests::presigned_upload_url_signs_content_length` -- the length is among the signed headers, which is what makes object storage refuse a body of any other size | none | verified |
| `SRV-313` | `POST` | A presigned upload link of a snapshot MUST sign the SHA-256 digest of the blob the client sealed. | audit `N44`; this spec section 3; `SRV-053`; `SRV-247` | `ambre_server::routes::tests::handler_tests::a_snapshot_link_refuses_other_bytes_than_its_digest` -- database tier: the store takes the blob through its link, refuses other bytes of the same size, and serves the blob it took; `ambre_server::s3::tests::an_upload_link_signs_the_checksum_of_its_bytes` -- the link lists `x-amz-checksum-sha256` among its signed headers; `ambre_sync::updates::tests::an_uploaded_snapshot_is_confirmed_by_its_author_once_stored` -- the client asks the link for the digest of the object it puts, and the put carries it | none | verified |
| `SRV-414` | `FAIL` | Given an upload link asked for a snapshot identifier under a digest other than the one its first link was signed for, the relay MUST refuse it. | this spec section 3; `SRV-313`; `audits/security-preaudit-workspace-2026-11-30-relay.md`, finding `W608` | `ambre_server::routes::tests::handler_tests::a_snapshot_id_is_signed_for_one_digest` -- database tier: a second link under other bytes answers a conflict, and a link under the same bytes is signed again | none | verified |
| `SRV-314` | `FAIL` | A snapshot id the document already records MUST NOT obtain an upload link. | `SRV-313`; `SRV-247` | `ambre_server::routes::tests::handler_tests::a_snapshot_link_refuses_other_bytes_than_its_digest` -- database tier: a link asked for the id of a recorded snapshot answers `409` | none | verified |
| `SRV-315` | `POST` | Given an object store that does not verify `x-amz-checksum-sha256`, the record of a snapshot MUST copy the object out of the reach of its upload link. | audit `N44`; `SRV-313` | `ambre_server::routes::tests::handler_tests::a_snapshot_record_keeps_its_object_out_of_the_reach_of_its_link` -- database tier, on a store that takes any body: the record copies the object, other bytes put through the link after it leave the snapshot whole, and a second record of the id copies nothing over it | none | verified |
| `SRV-334` | `POST` | The record of a snapshot MUST copy its object unless the store refused, at start, a body under the digest of other bytes. | this spec section 3; `SRV-315` | `ambre_server::routes::tests::handler_tests::the_pinned_store_reads_as_one_that_verifies_a_signed_digest` -- database tier: the pinned Garage reads as a store that verifies; `::a_snapshot_record_keeps_its_object_out_of_the_reach_of_its_link` -- a store that takes any body reads as one that does not. Both probes leave no object | none | verified |
| `SRV-265` | `POST` | When the deployment names a public endpoint of object storage, each presigned link MUST lead through it, with the path, the query and the signature it was signed with. | this spec section 3; `ARCH-114` | `ambre_server::s3::tests::a_public_endpoint_moves_a_link_and_keeps_its_signature` -- a link signed for `garage:3900` moves under three bases, with and without a path prefix, and keeps its path and its query; `::both_links_lead_through_the_public_endpoint` -- the upload and the download link, with an endpoint and without one; `::a_public_endpoint_names_an_http_scheme_a_host_and_no_query` -- a base the relay refuses at start. That the store then accepts the link is `ARCH-114` | none | verified |
| `SRV-394` | `POST` | Each upload link the relay presigns MUST sign the content type `application/octet-stream`. | this spec section 3; `ambre-spec-server.md`, `SRV-392` | `ambre_server::s3::tests::an_upload_link_signs_the_content_type_of_sealed_bytes` -- the signed headers of the link name `content-type`; `ambre_server::routes::tests::handler_tests::an_upload_link_refuses_a_put_under_another_content_type` -- database tier: a real store refuses a page through the link, and takes the same bytes as sealed bytes | none | verified |
| `SRV-078` | `FRAME` | Issuing a link MUST NOT read or write the object it names. | this spec section 3; `ZK-001` | `ambre_server::routes::tests::handler_tests::issuing_a_link_never_touches_the_object` -- storage refuses every connection, and all four links are still issued | none | verified |
| `SRV-002` | `FAIL` | A caller who is not a member MUST be refused a link. | `ZK-008`; this spec section 3 | `ambre_server::routes::tests::handler_tests::a_presigned_url_is_signed_only_after_the_access_check` -- an outsider is refused all four links, upload and download, media and snapshot | none | verified |
| `SRV-056` | `FAIL` | A read-only member MUST NOT obtain an upload link. | `SRV-008`; this spec section 3 | `ambre_server::routes::tests::handler_tests::media_confirm_upload_denied_to_viewer` -- the confirmation, which is the write the link leads to; `::a_presigned_url_is_signed_only_after_the_access_check` -- a viewer is refused both upload links, which an owner obtains | none | verified |
| `SRV-054` | `FAIL` | An object name a caller supplies MUST resolve inside the document the caller named. | audit `C4`, `C5`; this spec section 3 | `ambre_server::s3::tests::snapshot_key_validation_scopes_to_document` -- a foreign prefix, a traversal, an empty name and a nested one; `::content_hash_validation` -- everything that is not sixty-four lowercase hexadecimal characters | none | verified |
| `SRV-055` | `FAIL` | A blob MUST NOT exceed the cap its kind declares. | this spec section 3 | `ambre_server::routes::tests::handler_tests::a_blob_above_its_kind_cap_is_refused` -- media is refused above its cap on the link and on the confirmation, a snapshot on the link. Each upload link signs the declared length, so storage refuses a longer body. The inline delta half is `SRV-010` | none | verified |
| `SRV-271` | `FAIL` | An upload link MUST be refused for an address the document already holds. | audit `N26`; this spec section 3; `SRV-138` | `ambre_server::routes::tests::handler_tests::an_upload_link_is_refused_for_an_address_the_document_holds` -- once an address is confirmed, an editor and the uploader are each refused a link to it, database tier. A fresh address and the same address in another document still get one, and a second claim still confirms | none | verified |
| `SRV-292` | `FAIL` | A media confirmation MUST be refused for an address the document does not hold and no object fills. | this spec section 3; `SRV-271` | `ambre_server::routes::tests::handler_tests::a_confirmation_names_only_an_address_an_upload_filled` -- database tier: a confirmation with no object is refused and leaves the address open for an upload link, and the same confirmation lands once the object is there | none | verified |
| `SRV-058` | `FAIL` | A download link MUST be refused for an object the document does not hold. | this spec section 3 | `ambre_server::routes::tests::handler_tests::a_download_link_names_an_object_the_document_holds` -- the link is signed only after the media index shows the document holds that address | none | verified |
| `SRV-451` | `FAIL` | An avatar link, and the confirmation of an avatar, MUST name an object inside the branch of the caller's own account. | this spec section 3; `ambre-spec-profile.md section 3` | `ambre_server::s3::tests::an_avatar_key_lies_under_the_branch_of_its_owner` -- a key lies under the prefix of its owner and of no other account or document; `ambre_server::routes::tests::handler_tests::a_confirmation_reaches_only_the_branch_of_its_caller` -- database tier: a peer who confirms the owner's id draws a not-found, and neither account changes | none | verified |

### 1.3 Delete a document

The relay drops the document's rows. What it named in storage is a second act, and it does not
happen.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `SRV-057` | `POST` | An object MUST NOT outlive the document it belongs to by more than the late-write window, the lifetime of an upload link plus that of a flush. | this spec section 3 | `ambre_server::routes::tests::handler_tests::a_deleted_document_leaves_nothing` -- a delete removes every object under the document prefix before the rows go, and the second sweep removes one put after | none | verified |
| `SRV-079` | `FRAME` | Deleting a document MUST NOT remove an object another document names. | this spec section 3; derived | `ambre_server::routes::tests::handler_tests::a_deleted_document_leaves_nothing` -- the sweep walks the deleted document's own prefix, and an object of a second document survives it. A picture two documents share is stored once under each | none | verified |

### 1.4 Erase one blob

A member takes back a file they uploaded, such as the attachment of a message they deleted.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `SRV-139` | `POST` | An erase request MUST remove the blob from object storage, with its media row, once no other uploader still holds it. | this spec section 3; `SRV-057` | `ambre_server::routes::tests::handler_tests::an_erase_removes_a_blob_once_its_last_uploader_asks` -- the first uploader's erase leaves the row and the object to the second, whose erase removes both, database tier against a fake store | none | verified |
| `SRV-140` | `FAIL` | Given an erase request from a member who did not upload the blob, the relay MUST refuse it. | this spec section 3; `SRV-138` | `ambre_server::routes::tests::handler_tests::an_erase_removes_a_blob_once_its_last_uploader_asks` -- a member who uploaded nothing is refused, and so is an uploader whose claim is already erased | none | verified |
| `SRV-158` | `POST` | The owner of a channel, or an admin of its space, MUST be able to erase a file of that channel. | this spec section 3; `SRV-140` | not built | unbuilt -- lands with the `Moderation` Story (`ambre-roadmap.md` E5) | unimplemented |
| `SRV-141` | `FRAME` | Erasing a blob MUST NOT remove another object of the document. | this spec section 3; `SRV-079` | `ambre_server::routes::tests::handler_tests::an_erase_removes_a_blob_once_its_last_uploader_asks` -- the snapshot object of the same document is all the fake store holds after the last erase | none | verified |

* **Budget.** the presigned link of `ambre-spec-budgets.md section 3`, under 50 ms, and the
  document cold start of the same table, under 500 ms. The cold start's download half is here and
  its replay half is `ambre-spec-sequencer.md`; both read **none exists**.
* **Boundary.** every object here is sealed by the client and opaque to the relay (`ZK-001`), which
  reads only a name and a size. An avatar picture is the one object in the clear (`ZK-018`). A
  picture's name is keyed by the document key (`SRV-059`); the
  bytes never enter this process.
* **Verification.** 27 `verified`, 1 `unimplemented`. What holds is the name: the scoping, the
  shapes refused, the size bound into an upload link, and who may hold a link. What is loose is a
  link that touches no object, and the cap per blob kind.
---

## 2. WHAT EACH USER SEES

Two peers over one document, sharing the address of a blob and never the bytes.

| Alice does | Bob does | The relay holds | Each user sees | Test |
|---|---|---|---|---|
| adds a picture | opens the document | one media row: an address, a type, a size | Alice's picture, then Bob's once his own download lands | none -- section 6 |
| adds the same picture twice | watches | one media row | two pictures, one object | `ambre_toile::logic::state::import::tests::seed_media_dedups_repeated_hashes` |
| is a reader and tries to add a picture | watches | nothing | Alice is refused before any link is signed (`SRV-056`) | `routes::tests::handler_tests::media_confirm_upload_denied_to_viewer` |
| records a snapshot naming another document's object | opens the document | nothing | Alice's record is refused (`SRV-004`, `SRV-054`) | `s3::tests::snapshot_key_validation_scopes_to_document` |
| asks for a link to an address her document never held | watches | nothing | Alice is refused, and no link is signed (`SRV-058`) | `handler_tests::a_download_link_names_an_object_the_document_holds` |
| deletes the document | had a picture in it | no row, and no object (`SRV-057`) | both lists lose it, and the bytes go with it | `handler_tests::a_deleted_document_leaves_nothing` |

---

## 3. MODEL

**CRDT containers.** none. An object is bytes under a name, and a document holds the name.

**The layout.** One prefix per deployment, then one branch per document.

* the deployment prefix
  * `documents`
    * one directory per document
      * `snapshots`, then one object per snapshot identifier
      * `deltas`, then one object per oversized delta, named by its sequence number, zero-padded to
        ten digits so the names sort
      * `batches`, then one object per batch of deltas, named by its first and last numbers
      * `media`, then one object per address
      * `index`, one object, for a final Murmure segment only
  * `avatars`
    * one directory per account
      * one object per picture, named by the id the relay minted with its link

The padding is what makes a listing of a document's deltas come back in order. A small delta has
no object: it lives in its index row (`ambre-spec-sequencer.md`, `SRV-148`). A Murmure channel
adds no branch: each of its documents takes this layout under its own identifier (`SRV-121`). A
final segment adds one object, its sealed search index.

**Three kinds of blob**, and the caps and the paths differ for each.

| Kind | Reaches storage by | Cap | Named by |
|---|---|---|---|
| a delta | the relay's own flush (`ambre-spec-sequencer.md`) | 4 MiB, on the wire message (`SRV-010`) | its sequence number |
| a snapshot | the client, on a presigned link | 50 MiB | an identifier the relay mints with the link, which the blob seals (`SRV-247`) |
| a picture or a file | the client, on a presigned link | 100 MiB | a hash of its plaintext, keyed by the document key (`SRV-059`) |
| an avatar picture | the client, on a presigned link | the avatar row of `ambre-spec-budgets.md section 6` | an id the relay mints with the link (`ambre-spec-profile.md section 3`) |

**A link, in steps.** The same four for an upload and a download, and the check is always first.

1. read the caller's membership, and the role where the link leads to a write (`SRV-002`,
   `SRV-056`);
2. refuse a name that is not the shape its kind declares (`SRV-054`);
3. refuse a declared size outside the cap of its kind (`SRV-055`), and an upload of an address the
   document already holds (`SRV-271`);
4. sign a link that names one object, expires, and for an upload binds the declared size
   (`SRV-052`, `SRV-053`);
5. move the link under the public endpoint, when the deployment names one (`SRV-265`).

**The public endpoint.** A client may reach object storage at another address than the relay
does. In the dev container stack, the relay reaches Garage at a name of the stack network. That
name is plain HTTP, and a phone reaches neither. `S3_PUBLIC_ENDPOINT` names the base a client
reaches: a scheme, a host and an optional path prefix. With no public endpoint, a link leads to
`S3_ENDPOINT` itself.

The relay signs for the address of `S3_ENDPOINT`. It then gives the link the scheme and the host of
the base, and puts the prefix before the path. The query, and the signature in it, stay as signed.
A signature covers the host header and the path, never the scheme. So the proxy at the base forwards
each request with the path after the prefix and the host of `S3_ENDPOINT`. Trunk does so under
`/s3/` of the stack origin (`ARCH-114`).

**Why each upload link signs its content type.** Sealed bytes carry `application/octet-stream`
alone, so a page put through a link breaks its signature (`SRV-394`, audit `W601`).

**Why the digest of a snapshot is signed into its link.** A link that binds only the size lets
its holder put other bytes of that size until it expires (audit `P40`). The link of a snapshot
also signs `x-amz-checksum-sha256`, the SHA-256 digest of the sealed blob. A store that verifies
it refuses any other body (`SRV-313`).

The blob seals its id before the digest exists, so the client asks for the id first. Garage 2.3
verifies the header. On a store that does not, the record copies the object under `kept/`, a
branch of the document prefix that no link names (`SRV-315`). The row lands before the copy, so a
second record of the id fails before it writes. The copy runs inside the store, and the relay reads
no byte of it. The copy names its source in a header, percent-encoded through `percent-encoding`,
which `url` already brings into the tree.

**Why the relay asks the store, not a setting.** At start, the relay puts one small object under
the digest of other bytes, then under its own. A store that refuses the first and takes the second
verifies the digest. Any other answer means a copy on each record (`SRV-334`). A setting that names
the store wrongly would reopen audit `P40` with no sign of it.

**Why the size is signed into the link.** A link that names an object and nothing else is a licence
to write any number of bytes under that name. Binding the declared length makes object storage
itself refuse a body of any other size, so the cap holds without the relay seeing the bytes.

**Why a name is validated rather than trusted.** Two names reach the relay from a client: the
snapshot object a record names, and the address of a picture. Both are interpolated into an object
name. A name carrying a traversal or another document's prefix would let a member of one document
obtain a link into another. A snapshot name must match this document's own prefix and end in one
element with no separator. An address must be sixty-four lowercase hexadecimal characters
(`SRV-054`).

An avatar takes no name from a client but its id. The relay puts that id under the branch of the
caller's own account, so a confirmation reaches no other account (`SRV-451`).

**Two ways an object dies, and the gap between them.**

| Removal | What happens |
|---|---|
| a snapshot beyond the two most recent (`ambre-spec-sequencer.md`, `SRV-264`) | the compaction pass removes the object, then the row; a failure on the object still removes the row |
| a delta the trim covers | the row goes (`ambre-spec-sequencer.md`, `SRV-039`); a batch object goes once no row names it (`SRV-154`); an oversized delta's own object stays (`SRV-149`) |
| a document deleted | a mark in the register comes first, so a pass finishes a delete a failure stopped (`ambre-spec-server.md`, `SRV-165`); a tombstone fences its keys, every object under its prefix goes, then the relay state, then the rows; once the late-write window has passed, a second sweep removes what a late writer put (`SRV-057`) |
| a file its uploaders erase | each erase drops one claim under a lock on the row; the last one removes the object, then the row, and a failure on the object keeps both (`SRV-139`) |
| a picture removed from a document | nothing: no rule says who collects it (`ambre-spec-media.md`), which the `A removed picture's blob is collected, to design` Story (`ambre-roadmap.md` E6) rules |

**What the relay knows about a picture.** Its address and its size, against the document. The
address is keyed by the document key. The relay cannot hash a file it already holds and ask whether
this document contains it (`SRV-059`). It still sees that two uploads of one document share
an address. The media type never reaches it.

**Who holds a blob.** One address is one object, so two members who upload the same file in one
document share it. Each confirmation records a claim for its member (`SRV-138`). An erase drops the
caller's claim alone, and refuses a caller who holds none (`SRV-140`). The object goes with the
last claim, so one member taking back a file never breaks the copy another member attached.

**Code.**

* `crates/ambre-server/src/s3/store.rs` -- the three names, the two validators, the signing and the public
  endpoint;
* `crates/ambre-server/src/routes/media.rs` -- the two media links, the confirmation and the erase;
* `crates/ambre-server/src/routes/sync.rs` -- the two snapshot links and the record;
* `crates/ambre-server/src/db/content.rs` -- the media index, its claims, and the snapshot removal.

---

## 4. SURFACE

The store has no surface of its own: every trigger belongs to the document that holds the blob.

| Trigger | Behaviour |
|---|---|
| a client seals a snapshot | it asks for an id, seals the blob under it, asks for an upload link that signs the digest of the blob, puts the bytes, then records the snapshot (`SRV-313`) |
| a client opens a document | it asks for a download link for the current snapshot, then gets the bytes |
| a client adds a picture | it asks for an upload link, puts the bytes, then confirms the address |
| a client meets an address it does not hold | it asks for a download link, once per address |
| a member takes back a file they uploaded | the relay drops their claim, and the object with the last one |
| a link expires before the transfer completes | the client asks for another: a link names one object and nothing else |

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The bytes never pass through the relay | uploading and downloading through the relay | it pays for every object twice, makes the relay a bandwidth bottleneck for content it cannot read, and lets it size every blob against every request. A signed link is one request and then no relay involvement at all |
| A link is signed after the membership is read, never before | checking the membership on the transfer | the relay never sees the transfer. The link is the capability, so signing first and checking after is the same as not checking -- the caller keeps the link. The order is the rule, and it is `ZK-008` on the boundary side (`SRV-002`) |
| A link under the public endpoint keeps the signature made for `S3_ENDPOINT` | signing for the host of the public endpoint | the proxy in front of the store would then have to forward the host header unchanged, and the store would have to ignore a path prefix it never sees. Trunk replaces the host with that of its backend, as nginx does by default, and the store takes the whole path as the bucket and the key. Signing for the address the proxy forwards to needs neither |
| The declared size is bound into an upload link | checking the size on the confirmation alone, after the bytes are already stored | the cap is then a promise the client keeps. Binding it makes storage enforce it, which is the only enforcement that survives a client that lies |
| A client-supplied name is validated against the document's own prefix | trusting the name a record carries | it is where audit `C4` came from: one interpolation into an object name is all a traversal needs, and the blast radius is another document's sealed content, reachable through a link this document's members legitimately receive (`SRV-054`) |
| A delta's name is its sequence number, zero-padded | a minted identifier per delta | it needs the index to be readable, where padded numbers sort in the order the deltas were accepted and a listing is a replay order with no index at all |
| An upload is confirmed in a second request | recording the blob when the link is issued | it indexes every abandoned upload, leaving rows that point at nothing. The relay never sees the transfer, so the only moment it can record a blob is when the client says it landed |
| Storage lifetimes are a bucket policy, not relay code | a collector inside the relay | it would put a retention policy in a binary, for an operational decision that differs per deployment -- and it would still not close `SRV-057`, the object of a deleted document, which is a defect rather than a policy |
| The relay reads at start whether the store verifies the digest | a setting the operator writes | a wrong value reopens audit `P40` silently, and no request shows it. The probe costs two puts at start, and a store it cannot read costs one copy per record (`SRV-334`) |
| Only the uploader erases a blob | any member of the document | a member could erase the files of everyone else, and the relay cannot read which message a blob belongs to |
| One claim per uploader, the object going with the last | one uploader per row, the first | two members who attach the same file share one address, so the first uploader's erase would break the other's attachment, and the second could never erase it |

---

## 6. NOT BUILT, AND NOT YET RULED

* **An oversized delta's object outlives its index row.** The trim removes the row, and drops a
  batch object once no row names it (`SRV-154`). No pass removes the object an oversized delta keeps
  of its own (`ambre-spec-sequencer.md`, `SRV-149`), so a compacted document keeps every one of them.
* **No test performs a round trip against object storage.** The suite signs links offline, and runs
  the delete against an in-process stub of the listing and the removal. The continuous integration
  has no storage service, which
  `ambre-spec-testing.md section 9` records as deliberate debt.
* **Nothing measures a link or a transfer.** Both rows of `ambre-spec-budgets.md section 3`
  that name this path read "none exists".

---

## 7. WHAT THIS DOCUMENT DOES NOT OWN

| Question | Owner |
|---|---|
| What a client puts in a picture's object, and how it seals it | `ambre-spec-media.md` |
| What a snapshot contains, and when a client makes one | `ambre-spec-delta-order.md`, `ambre-spec-sequencer.md` |
| Which sequence number an object's name carries | `ambre-spec-sequencer.md` |
| Who may reach a document at all, and with which role | `ambre-spec-server.md` |
| How a payload is sealed and opened | `ambre-spec-sealed-envelope.md` |
| What a rotation does to an object already sealed | `ambre-spec-key-rotation.md` |
| What the relay may learn from a blob | `ambre-spec-zero-knowledge.md`, `ZK-007`, `ZK-008` |
| What is verified where, and by which tier | `ambre-spec-testing.md` |
