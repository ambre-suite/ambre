# AMBRE -- FEATURE: THE USER PROFILE
**Type:** Horizontal (framework)

> The avatar that stands for a user in every application: a picture the user chooses, or their
> initials on their identity colour. The relay holds the picture in the clear, and serves it only
> to the users who share a document with its owner.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`. The prefix is `PROFILE`, and it belongs
to this document alone.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROFILE-001` | `INV` | A user MUST have one avatar, the same in every application and every space. | this spec section 3 | `ambre_app::avatars::tests::a_user_listed_twice_is_fetched_once_and_held_once` -- one ledger serves the page, and a user listed by a document and by a channel holds one picture; `ambre_app::avatars::tests::a_space_member_is_fetched_once_and_a_sign_out_drops_every_picture` -- a space member is fetched once, under the id of the user alone; `ambre_murmure::ui::faces::tests::a_face_lands_for_its_user_and_leaves_for_none` -- the canvas keys each face by its user, never by a space or a channel | none | verified |
| `PROFILE-002` | `OBS` | A user with no picture MUST show as their initials on their identity colour, which the hash of their identity picks among the nine avatar colours of the chrome mockups. | this spec section 3; `PRESENCE-006` | `ambre_draw::peer::tests::a_user_takes_one_of_the_mockup_avatar_colours` -- each colour is one of the nine, and the hash reaches each; `ambre_chrome::avatar::tests::initials_come_from_the_first_two_words_or_letters` -- two words, one word and a blank name; `ambre_draw::peer::tests::the_dom_colour_is_the_canvas_colour` -- the avatar takes the cursor colour; `ambre_app::shell::murmure_regions::the_member_list_shows_each_member_by_name_initials_and_presence` -- browser tier, the computed background of a member's avatar is their identity colour | none | verified |
| `PROFILE-010` | `OBS` | The initials of an avatar MUST read at a contrast of 4.5 to 1 or more on its colour: white on a dark colour, black on a light one. | this spec section 3; `PROFILE-002` | `ambre_draw::peer::tests::the_initials_of_each_avatar_colour_read_at_four_and_a_half_to_one` -- the WCAG ratio of each of the nine colours with its ink; `ambre_murmure::ui::call_videos::layout::tests::a_tile_without_video_shows_its_initials_on_a_round_face` -- a call face writes in its ink; `ambre_murmure::ui::paint::painter::look_tests::a_header_draws_the_initials_of_its_author_on_the_peer_colour` -- the face of a message header; `ambre_app::shell::app_root::root::tests::the_desktop_header_takes_the_measures_of_the_mockup` -- wasm tier, the avatar of the header | none | verified |

### 1.2 Set a picture

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROFILE-003` | `POST` | Setting a picture MUST make it the avatar of the user wherever an avatar is drawn. | this spec section 3 | `ambre_app::avatars::tests::a_new_picture_is_fetched_for_the_user_and_for_a_peer` -- a new id is fetched for the user and for each peer that lists it; `ambre_chrome::avatar_ui::a_face_shows_the_held_picture_and_the_initials_once_dropped` -- wasm tier: an avatar of the chrome shows the held picture; `ambre_logic::dispatch::tests::an_avatar_picture_answers_the_view_with_its_face` -- the picture decodes on the converter thread, and the view gets its face; `ambre_logic::faces::tests::an_avatar_decodes_into_a_face_masked_to_a_circle` -- the face is a square, clear outside its circle; `ambre_murmure::ui::paint::painter::tests::a_member_with_a_picture_shows_it_in_place_of_the_initials` -- a row draws the picture of its author, and the cards and the thread summaries draw their faces through the same paint; `ambre_murmure::ui::call_videos::layout::tests::a_tile_without_video_shows_the_picture_of_its_member` -- a call tile without video draws the picture of its member | none | verified |
| `PROFILE-004` | `FRAME` | Setting a picture MUST NOT change the display name or any document. | this spec section 3 | `ambre_server::routes::tests::handler_tests::a_peer_reads_the_one_picture_the_owner_set` -- database tier: the display name and the document rows of the owner read the same before and after two pictures | none | verified |
| `PROFILE-005` | `FAIL` | Given a picture past the bound of `ambre-spec-budgets.md section 6`, the relay MUST refuse it and keep the previous avatar. | this spec section 3 | `ambre_server::routes::tests::handler_tests::a_picture_past_the_cap_is_refused_and_the_previous_stays` -- database tier: an empty size, the cap and one byte past it draw no link, and an object past the cap that the store took is deleted on its confirmation while the account keeps its picture | none | verified |
| `PROFILE-011` | `POST` | Setting a picture MUST remove the previous picture from object storage. | this spec section 3; `PROFILE-001` | `ambre_server::routes::tests::handler_tests::a_peer_reads_the_one_picture_the_owner_set` -- database tier: after a second picture, the branch of the account holds one object, named by the second id | none | verified |
| `PROFILE-012` | `POST` | The client MUST upload a chosen picture cropped to a square and scaled within the bound of `ambre-spec-budgets.md section 6`. | this spec section 3; `PROFILE-005` | `ambre_sync::avatar_picture::tests::a_picture_is_cropped_to_its_centred_square` -- the crop keeps the centred square of a wide, a tall and a square picture; `ambre_sync::avatar_encoding::a_wide_picture_leaves_as_a_jpeg_square_under_the_cap` -- wasm tier: a wide PNG leaves as a JPEG the browser decodes at 256 by 256, under the cap; `ambre_sync::avatar_encoding::a_file_that_is_no_picture_is_refused` -- wasm tier: bytes that are no picture send nothing; `ambre_sync::avatar::tests::setting_a_picture_asks_a_link_puts_the_bytes_and_confirms_its_id` -- the bytes go through the link as they are, unsealed | none | verified |

### 1.3 Remove the picture

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROFILE-006` | `POST` | Removing the picture MUST show the initials again. | this spec section 3 | `ambre_app::avatars::tests::a_removed_picture_shows_the_initials_again` -- the removal drops the picture of the user at once, and a list naming a peer with no picture drops theirs; `ambre_chrome::avatar_ui::a_face_shows_the_held_picture_and_the_initials_once_dropped` -- wasm tier: a face shows the initials again once the book drops its picture; `ambre_sync::avatar::tests::a_removal_deletes_the_picture_of_the_caller` -- the removal is one delete of the caller's picture; `ambre_murmure::ui::faces::tests::a_face_lands_for_its_user_and_leaves_for_none` -- a canvas drops the face the page drops; `ambre_app::avatars::tests::a_face_of_a_picture_no_longer_held_stops_at_the_page` -- a face decoded for a picture since dropped never reaches the canvas | none | verified |
| `PROFILE-007` | `POST` | Removing the picture MUST delete it from object storage. | this spec section 3; `ambre-spec-object-store.md` | `ambre_server::routes::tests::handler_tests::removing_the_picture_deletes_its_object_and_keeps_the_name` -- database tier: the branch of the account in a real object store is empty after the removal | none | verified |
| `PROFILE-008` | `FRAME` | Removing the picture MUST NOT change the display name. | this spec section 3 | `ambre_server::routes::tests::handler_tests::removing_the_picture_deletes_its_object_and_keeps_the_name` -- database tier: the display name and the document rows read the same before and after | none | verified |

### 1.4 Read an avatar

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROFILE-009` | `FAIL` | Given a caller who shares no document with the owner, the relay MUST refuse the picture with the answer it gives for an unknown user. | this spec section 3; `SRV-005` | `ambre_server::routes::tests::handler_tests::a_stranger_reads_no_picture_as_if_the_user_did_not_exist` -- database tier: a stranger's answer equals, status and body, the answer for an invented user, while the owner reads their own and the stranger reads it once a document is shared | none | verified |

* **Budget.** the avatar row of `ambre-spec-budgets.md section 6`, for each picture a view draws.
* **Boundary.** the relay holds the picture in the clear, an accepted leak `ZK-018` names. Only the
  users who share a document with the owner read it (`PROFILE-009`).
* **Verification.** 12 `verified`. The initials are built, the picture is not.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The relay holds | Each user sees | Test |
|---|---|---|---|---|
| sets no picture | shares a space with her | no picture | "AL" on Alice's identity colour (`PROFILE-002`) | none |
| sets a picture | shares a document with her | the picture | her picture in Murmure, Prose, Trame and Toile (`PROFILE-001`) | none |
| sets a picture | shares nothing with her | the picture | nothing: the relay refuses it (`PROFILE-009`) | none |

---

## 3. MODEL

**CRDT containers.** none. The avatar is a relay record of the account, beside the display name
(`ambre-spec-session.md section 3`).

**The two forms of an avatar.**

| Form | When | Drawn as |
|---|---|---|
| initials | the user set no picture | the first letter of the first two words of the display name, or the first two letters of a single word, on the colour of `PRESENCE-006` |
| picture | the user set one | the picture, cropped to a square and masked to a circle |

**The picture.** The Sync worker crops the chosen file to its centred square and scales it to the
square of `ambre-spec-budgets.md section 6`, off the UI thread. It encodes a JPEG, lowering the
quality until the bytes fit the bound (`PROFILE-012`). The picture is no CRDT payload and is never
sealed (`ZK-018`).

**The relay record.** The account row holds the id of its current picture, or nothing. Each link
mints a fresh id, which names the object under the branch of the account. A client caches each
picture by that id. The member list of a document and the account of the caller carry each id.

| Step | Route | The relay |
|---|---|---|
| ask a link | `POST /api/profile/avatar/upload-url` | refuses an empty size or one past the bound (`PROFILE-005`), mints the id, signs the link |
| confirm | `POST /api/profile/avatar` | reads the size the store holds. Past the bound, it deletes the object and keeps the previous picture (`PROFILE-005`). Otherwise it points the account at the id and deletes every other object of the branch (`PROFILE-011`) |
| remove | `DELETE /api/profile/avatar` | clears the pointer, then deletes the branch (`PROFILE-007`) |
| read | `GET /api/users/{id}/avatar` | answers the id and a download link, or the not-found of an unknown user (`PROFILE-009`) |

**Who reads it.**

| Caller | Reads the picture |
|---|---|
| its owner | yes |
| a member of a document where the owner holds an accepted membership | yes; a space is a document (`MURMURE-031`) |
| the sender of a direct message the owner has not accepted | no: a pending membership shows nothing |
| anyone else, or anyone when the owner set no picture | the not-found of an unknown user |

**Code.** The relay holds the record and the four routes in `ambre-server`. The client picks
and draws the picture in `ambre-app`, where one book of pictures serves the whole page. The Sync
worker crops and encodes it in `ambre-sync` with the browser's own codecs, so no image codec
ships. The chrome draws an avatar through one component of `ambre-chrome`, the one each
application shares.

**The face on a canvas.** Murmure draws avatars on its canvas too: beside a header, on a call card
and in a call tile. On a Murmure page, `ambre-app` hands each picture it holds to the Logic
thread. The converter thread decodes it at 128 samples a side (`ambre-logic`). The Logic thread masks
it to the circle, and the view of `ambre-murmure` draws it in place of the initials. A picture
the page drops goes back to the initials there as well (`PROFILE-006`).

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| the account menu, "Set a picture" | a file picker, then a square crop |
| the account menu, "Remove the picture" | the initials come back |
| any view that draws a user | the avatar, at the size of the view |

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The picture sits in the clear on the relay | a picture sealed under a profile key wrapped for each contact | each new contact and each removal needs a wrap or a rotation, a key flow as wide as the membership graph, for a picture the user chose to show |
| The picture sits in the clear on the relay | the picture of the identity provider, by its address | each view would tell the provider who looks at whom |
| One avatar for the whole product | one avatar per application or per space | a user would set the same picture four times, and a collaborator would not recognize them from one application to the next |
| Initials by default | a generic silhouette | a silhouette tells two users apart only by name, where initials on a colour do it at a glance |

---

## 6. NOT BUILT, AND NOT YET RULED

* **A sealed profile is not ruled.** The display name and the picture in the clear are the accepted
  leak of `ZK-018`. Sealing both is the `Sealed profiles` Story (`ambre-roadmap.md` post-V1).

---

## 7. WHAT THIS DOCUMENT DOES NOT OWN

| Question | Owner |
|---|---|
| the display name and the address of an account | `ambre-spec-session.md` |
| the identity colour of a user | `ambre-spec-presence.md` |
| the presigned links and the object store | `ambre-spec-object-store.md` |
| what the relay may learn of a user | `ambre-spec-zero-knowledge.md` |
