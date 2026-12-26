# AMBRE -- FEATURE: MURMURE ATTACHMENTS AND ANIMATED IMAGES
**Type:** Vertical (feature)

> A member drops a file or an image into a message. The file travels sealed, the message holds a
> reference, and an animated GIF plays in place.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`. The prefix is `MURMURE`, shared with
`ambre-spec-murmure-schema.md` and every feature of this application.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-128` | `INV` | An attachment MUST be sealed under the key of its channel. | this spec section 3; `ambre-spec-media.md` | `ambre_logic::channels::tests::a_file_uploads_and_downloads_under_the_channels_meta` -- the upload goes under the channel's meta document; `ambre_sync::media::tests::a_blob_opens_under_its_own_document_only` -- a blob sealed under one document key opens under no other | none | verified |
| `MURMURE-880` | `INV` | A message MUST be read with at most the attachment bound of attachments, the first ones written. | this spec section 3; `ambre-spec-budgets.md section 6` | `ambre_murmure::logic::attachment::tests::a_message_is_read_with_its_first_attachments_up_to_the_bound` -- a message eight past the bound, and one of three | none | verified |
| `MURMURE-129` | `INV` | An attachment MUST NOT be addressed by a hash of its plaintext. | this spec section 3; `SYNC-050` | `ambre_sync::media::tests::an_upload_is_addressed_under_the_document_key` -- the same bytes in two documents get two addresses; `ambre_crypto::tests::a_media_address_needs_the_document_key` -- the address is never the bare hash of the bytes | none | verified |
| `MURMURE-130` | `OBS` | An animated GIF MUST stay still when the user asks for reduced motion. | this spec section 3 | `ambre_murmure::ui::view::state::tests::under_reduced_motion_a_picture_never_asks_a_frame` -- no frame is due, and the frame loop never repaints for it; `ambre_murmure::ui::pictures::tests::reduced_motion_holds_the_first_frame` -- the first frame shows | none | verified |
| `MURMURE-131` | `OBS` | An animated GIF off screen MUST NOT animate. | this spec section 3 | `ambre_murmure::ui::view::state::tests::a_picture_off_screen_is_not_asked` -- a picture scrolled off is neither painted nor fetched; `ambre_murmure::ui::paint::painter::tests::an_image_previews_in_a_box_that_keeps_its_height_and_plays` -- only a preview painted names a next frame | none | verified |
| `MURMURE-931` | `INV` | The uploaded files of a draft MUST survive a reload of the page with the draft. | this spec section 3, a pasted file; `MURMURE-210`; `MURMURE-216` | `ambre_murmure::ui::view::state::tests::the_files_of_a_draft_come_back_after_a_reload` -- a draft of files alone comes back and is sent, a file taken off stays off, and a sign-out shows none; `ambre_murmure::ui::drafts::tests::a_row_keeps_the_draft_whole` -- the row reads back with its files | none | verified |

### 1.2 Attach a file

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-132` | `POST` | An attachment MUST be uploaded through the shared media flow before its message is sent. | this spec section 3; `ambre-spec-media.md` | `ambre_murmure::ui::view::state::tests::a_dropped_file_uploads_and_its_message_carries_it` -- a dropped file is uploaded, and the send carries it once the relay answered; `ambre_murmure::ui::uploads::tests::a_file_joins_its_draft_once_its_upload_is_answered` -- no answer, no file in the draft; `ambre_logic::channels::tests::a_file_uploads_and_downloads_under_the_channels_meta` -- the upload is the shared media request, `ambre_murmure::tests::chrome_relay::dropped_files_wait_for_the_region_and_are_taken_once` -- browser tier, the files dropped wait in order until the region takes them once | none | verified |
| `MURMURE-133` | `FAIL` | Given an upload that fails, the message MUST NOT be sent with a reference to it. | this spec section 3 | `ambre_murmure::ui::view::state::tests::a_failed_upload_adds_nothing_to_the_message` -- the send after a refused upload carries no file; `ambre_murmure::ui::uploads::tests::a_failed_upload_adds_nothing_and_names_its_file` -- the draft gains nothing | none | verified |
| `MURMURE-578` | `FAIL` | Given an upload that fails, the user MUST be told once, with the name of the file and the cause. | this spec section 3 | `ambre_murmure::ui::view::state::tests::a_failed_upload_adds_nothing_to_the_message` -- the page is warned with the file's name and the cause; `ambre_app::switchboard::tests::a_failed_upload_of_a_message_file_raises_no_second_notice` -- the shell adds no notice of its own; `ambre_murmure::ui::view::state::tests::a_file_no_draft_takes_is_named_with_its_cause` -- a file the page could not read | none | verified |
| `MURMURE-134` | `FRAME` | Attaching a file MUST NOT put a byte of it into a document. | this spec section 3; `MURMURE-017` | `ambre_murmure::logic::attachment_tests::a_file_travels_by_its_address_and_reads_back_whole` -- the message holds the reference, the name, the type and the size, and reads back whole | none | verified |

### 1.3 Show an animated image

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-135` | `POST` | An animated GIF MUST be decoded off the render thread. | this spec section 3; `ambre-spec-architecture.md` | `ambre_logic::channels::tests::a_preview_is_fetched_once_and_reaches_the_view_decoded` -- the Logic thread fetches the file and hands the view its frames; `ambre_logic::pictures::tests::an_animated_gif_decodes_into_its_frames_at_the_preview_size` -- each frame, at the preview size | none | verified |
| `MURMURE-136` | `FRAME` | Animating a GIF MUST NOT stall the frame. | this spec section 3; `ambre-spec-budgets.md section 2` | `ambre_murmure::ui::pictures::tests::the_clock_picks_the_frame_and_names_the_next` -- a paint picks a frame it holds, and decodes nothing; `ambre_murmure::ui::view::state::tests::a_picture_on_screen_is_asked_once_and_plays_its_frames` -- the loop repaints when a frame is due, not before | none | verified |

### 1.4 Show a JPEG, PNG or GIF preview

The images module decodes every preview on the converter thread, so the Logic thread decodes none.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-626` | `POST` | A JPEG preview MUST be decoded on the converter thread, at the preview size, and reach the view once it answers. | this spec section 3; `ambre-spec-architecture.md section 2`, the converter thread | `ambre_logic::channels::tests::a_jpeg_preview_decodes_on_the_converter_thread_or_shows_none` -- nothing reaches the view before the thread answers, then one frame at the preview size | none | verified |
| `MURMURE-627` | `FAIL` | A JPEG preview whose images module did not load, offline on a first use included, MUST show no preview. The file MUST stay downloadable, and the next paint MUST ask again. | this spec section 3; `ARCH-081` | `ambre_logic::channels::tests::a_jpeg_preview_decodes_on_the_converter_thread_or_shows_none` -- the refused module answers no preview, and the next paint fetches and decodes it | none | verified |
| `MURMURE-628` | `FRAME` | Showing a JPEG preview MUST NOT write to a document of the channel. | this spec section 3; `MURMURE-134` | `ambre_logic::channels::tests::a_jpeg_preview_decodes_on_the_converter_thread_or_shows_none` -- no update leaves for the relay along the whole flow | none | verified |
| `MURMURE-636` | `POST` | A PNG or a GIF preview MUST be decoded on the converter thread, at the preview size, and reach the view once it answers. | this spec section 3; `ambre-spec-architecture.md section 2`, the converter thread | `ambre_logic::channels::tests::a_preview_is_fetched_once_and_reaches_the_view_decoded` -- nothing reaches the view before the thread answers a PNG, then one frame; `ambre_logic::pictures::tests::an_animated_gif_decodes_into_its_frames_at_the_preview_size` -- each frame of a GIF, through the images engine | none | verified |
| `MURMURE-637` | `POST` | The Logic thread MUST hand the bytes of a preview to its decode job with no copy. | this spec section 3; `ambre-spec-architecture.md section 2`, the converter thread | `ambre_logic::pictures::tests::the_bytes_of_a_preview_move_into_its_job_uncopied` -- the job of a JPEG, a PNG and a GIF holds the buffer that arrived | none | verified |

### 1.5 Delete a message with attachments

A deleted message takes its files with it, so the erasure a delete promises covers them too.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-240` | `POST` | Deleting a message MUST ask the relay to erase every attachment no other live message of its author carries. | this spec section 3; `SRV-139` | `ambre_murmure::logic::attachment_tests::a_delete_names_the_files_no_other_own_message_carries` -- each file once, none another own message keeps; `ambre_logic::channels::tests::a_delete_erases_its_file_and_retries_on_the_next_connection` -- the delete sends the erase; `ambre_murmure::logic::attachment_tests::a_message_of_another_author_names_no_file_to_erase` -- another author's message names no file | none | verified |
| `MURMURE-859` | `POST` | Deleting a reply MUST ask the relay to erase every attachment no other live message or reply of its author carries. | this spec section 3, a file on a reply; `MURMURE-240`; `MURMURE-539` | `ambre_murmure::logic::attachment_tests::a_delete_of_a_reply_names_the_files_no_other_own_message_carries` -- a reply and its copy keep a file until the last of the two goes, a reply keeps the file of a message, and another author's ask names nothing; `ambre_logic::channels::tests::a_reply_carries_its_file_and_its_delete_erases_it` -- the delete of a reply sent to the channel too asks one erase, under the channel's meta | none | verified |
| `MURMURE-577` | `POST` | Deleting a message MUST ask the relay to erase the image of its preview. | this spec section 3; `SRV-139` | not built | unbuilt -- lands with the `Link previews` Story (`ambre-roadmap.md` V1) | unimplemented |
| `MURMURE-241` | `FAIL` | Given an erase the relay did not complete, the client MUST keep it queued and retry until it completes or the user logs out. | this spec section 3; `MURMURE-638` | `ambre_logic::channels::tests::a_delete_erases_its_file_and_retries_on_the_next_connection` -- a failed erase is asked again on the next connection | none | verified |
| `MURMURE-242` | `FRAME` | Deleting a message MUST NOT erase a file another member uploaded. | this spec section 3; `SRV-140` | `ambre_server::routes::tests::handler_tests::an_erase_removes_a_blob_once_its_last_uploader_asks` -- the relay drops only the asker's claim, database tier; `ambre_murmure::logic::attachment_tests::a_delete_names_the_files_no_other_own_message_carries` -- another author's message names nothing | none | verified |

### 1.6 Attach a file to a reply

A reply takes the files of its draft through the path of a message: the same upload and the same
key.

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-857` | `POST` | A reply MUST carry the files of its draft, each uploaded through the shared media flow under the channel's key before the reply is sent. | this spec section 3, a file on a reply; `MURMURE-128`, `MURMURE-132`, `MURMURE-134` | `ambre_murmure::ui::view::state::tests::a_file_handed_to_the_thread_uploads_and_its_reply_carries_it` -- the thread's region asks the upload in its channel, the reply waits for it, then carries the file; `ambre_murmure::logic::attachment_tests::a_reply_and_its_copy_carry_their_files_by_their_address` -- the reply holds each address, the delta no byte of a file, and a file with no name writes nothing; `ambre_logic::channels::tests::a_reply_carries_its_file_and_its_delete_erases_it` -- the reply the Logic thread writes in its thread carries the file | none | verified |
| `MURMURE-861` | `FRAME` | Attaching a file to a reply MUST NOT put a byte of it into the thread or into the copy. | this spec section 3, a file on a reply; `MURMURE-134` | `ambre_murmure::logic::attachment_tests::a_reply_and_its_copy_carry_their_files_by_their_address` -- the reply and its copy hold the address, the name, the type and the size alone, and the delta names the address | none | verified |

### 1.7 Show the files of a reply

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-860` | `OBS` | A reply MUST show its files in its thread as a message shows them: each image previewed, each file as a chip. | this spec section 3, a file on a reply; `MURMURE-806` | `ambre_murmure::ui::view::state::tests::a_reply_shows_its_files_as_a_message_does` -- the thread's region asks the preview of a reply's image once, and paints it; `ambre_murmure::ui::paint::painter::tests::the_files_paint_as_chips_a_click_names` -- a reply and a message paint through one row, which draws a chip per file | none | verified |

### 1.8 Paste a file, or drop it on a thread

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `MURMURE-926` | `POST` | A picture or a file pasted in the composer of a channel, a direct message or a thread MUST join its draft as a dropped file does. | this spec section 3, a pasted file; `UI-THREAD-092`; `MURMURE-132` | `ambre_belt::murmure::tests::pasted_files::a_pasted_picture_and_a_dropped_one_reach_their_messages` -- browser tier: a screenshot pasted in a channel shows in its message; `ambre_app::host::pipe::tests::the_files_of_a_paste_reach_a_composer_that_attaches_them` -- wasm tier: one file or several reach the host in order | none | verified |
| `MURMURE-927` | `POST` | A file dropped on the panel of a thread MUST join the draft of the thread, and one dropped on the content region the draft of the channel. | this spec section 3, a pasted file; `MURMURE-857` | `ambre_app::platform::message_files::tests::a_dropped_file_joins_the_draft_of_the_region_under_it` -- wasm tier: each region takes its own, and a drop beside both uploads nothing; `ambre_belt::murmure::tests::pasted_files::a_pasted_picture_and_a_dropped_one_reach_their_messages` -- browser tier: a reply carries the picture dropped on its thread | none | verified |
| `MURMURE-928` | `POST` | A file MUST join the draft its composer showed when the user gave the file, even when another channel shows once the file is read or uploaded. | this spec section 3, a pasted file | `ambre_app::platform::message_files::tests::a_dropped_file_joins_the_draft_of_the_region_under_it` -- wasm tier: the pane changes while the page reads; `ambre_murmure::ui::view::state::tests::a_file_joins_the_draft_it_was_given_to_after_a_change_of_channel` -- the file lands in the first channel, and the second holds none | none | verified |
| `MURMURE-929` | `FRAME` | A file given while a sent message is edited MUST NOT be uploaded, and the user MUST read its name and the cause. | this spec section 3, a pasted file; `MURMURE-203` | `ambre_murmure::ui::view::state::tests::a_file_no_draft_takes_is_named_with_its_cause` -- one warning per file, and no upload leaves | none | verified |
| `MURMURE-930` | `POST` | A send asked while a file of the draft uploads MUST leave once the last file landed, with every file. It MUST NOT leave when the draft changed since, or when an upload failed. | this spec section 3, a send during an upload; `MURMURE-132`; `MURMURE-133` | `ambre_murmure::ui::view::state::tests::a_send_during_an_upload_leaves_once_its_files_landed` -- one message with both files, said when asked, and none after a change or a failure | none | verified |
| `MURMURE-944` | `POST` | A click on a file of a message MUST fetch it. A picture the browser shows MUST open in a new tab, and any other file MUST be saved. | this spec section 4; `MURMURE-128` | `ambre_murmure::ui::view::state::tests::a_file_clicked_is_fetched_and_handed_to_the_page` -- a click on the chip asks the relay, and the answer reaches the page; `ambre_murmure::ui::uploads::tests::only_a_raster_image_opens_in_a_tab` -- the types that open, and those that save | none | verified |
| `MURMURE-945` | `POST` | A press on a file of the draft MUST take it off, and the message sent MUST NOT carry it. | this spec section 4; `MURMURE-132` | `ambre_murmure::ui::view::state::tests::a_press_on_a_file_of_the_draft_takes_it_off` -- the message leaves with its text alone | none | verified |
| `MURMURE-932` | `POST` | A JPEG, a PNG or a WebP MUST be uploaded without the place, the device and the dates its file holds. | this spec section 3, a pasted file; `PROSE-FEAT-326` | `ambre_logic::channels::tests::a_picture_uploads_without_its_metadata` -- the text of a PNG is gone and its pixels stay, and a file of another kind uploads whole; `ambre_prose::logic::document::webp::tests::a_webp_leaves_without_its_place`; `ambre_prose::logic::document::webp::tests::a_turned_webp_keeps_its_turn_alone` | none | verified |
| `MURMURE-933` | `FAIL` | Given a file past the attached file bound, the client MUST refuse it before it reads a byte, and MUST name the file and the cause. | this spec section 3, a pasted file; `ambre-spec-budgets.md section 6` | `ambre_app::platform::message_files::tests::a_file_over_the_bound_is_not_read` -- wasm tier: a file one byte past is handed over unread; `ambre_murmure::ui::view::state::tests::a_file_no_draft_takes_is_named_with_its_cause` -- the user reads the name and the bound | none | verified |

* **Budget.** the frame budget of `ambre-spec-budgets.md section 2` bounds the animation, and the
  memory rows of `ambre-spec-budgets.md section 6` bound the decoded frames.
* **Boundary.** every attachment is sealed (`ZK-001`), a reply's under the key of its channel as
  a message's is. Its address is keyed by the document key, as every media address is
  (`SYNC-050`).
* **Verification.** 33 `verified`, 1 `unimplemented`: the image of a link preview.

---

## 2. WHAT EACH USER SEES

| Alice does | Bob does | The channel holds | Each user sees | Test |
|---|---|---|---|---|
| drops a photo into the composer, and sends | watches | a message holding one reference | a chip naming the photo, on both screens | `ambre_murmure::ui::view::state::tests::a_dropped_file_uploads_and_its_message_carries_it` |
| pastes a screenshot, presses Enter at once, and keeps her hands off | watches | one message holding the picture | the picture, on both screens (`MURMURE-926`, `MURMURE-930`) | `ambre_belt::murmure::tests::pasted_files::a_pasted_picture_and_a_dropped_one_reach_their_messages` |
| sends a message while the upload fails | -- | nothing of the file | Alice is told the file's name, and nothing half-sent (`MURMURE-133`) | `ambre_murmure::ui::view::state::tests::a_failed_upload_adds_nothing_to_the_message` |
| -- | clicks the chip of a photo | one reference | the photo opens in a tab for Bob | `ambre_murmure::ui::view::state::tests::a_file_clicked_is_fetched_and_handed_to_the_page` |
| sends an animated GIF | asks for reduced motion | one reference | the GIF plays for Alice and stays still for Bob (`MURMURE-130`) | `ambre_murmure::ui::view::state::tests::under_reduced_motion_a_picture_never_asks_a_frame` |

---

## 3. MODEL

**CRDT containers.** the `attachments` list of a message, in `ambre-spec-murmure-schema.md
section 3`: a media reference, a name, a media type and a size.

**The media flow** is `ambre-spec-media.md`, the one every application uses. Murmure adds no path.
A file is stored under the channel's meta document, so it is sealed under the channel's key.

**A file joins the draft once its upload is answered.** A failed upload adds nothing.

**A pasted file** takes the path of a dropped one, so there is one path (`MURMURE-926`). The host
hands the files of a paste to the region that holds the keyboard. A text beside the picture wins,
as in Prose (`UI-THREAD-092`). The attach, the drop and the paste fix the draft at the gesture. A
channel opened while the page reads the file takes nothing (`MURMURE-928`). A drop beside both
regions uploads nothing, and does not leave the page (`MURMURE-927`).

A file past the bound is refused by its size, with no byte read (`MURMURE-933`). The bound is the
default of the relay, so a relay set lower still refuses the upload. Offline, and for a viewer,
the upload fails and the user reads the cause once (`MURMURE-578`). An edit of a sent message
changes its text alone, so it takes no file (`MURMURE-929`).

The Logic thread strips a JPEG and a PNG through the function of Prose, before the bytes leave for
the Sync worker (`MURMURE-932`). A WebP loses its EXIF and XMP chunks, save the turn of the
picture. The size of the reference stays that of the file given.

**A send during an upload** waits (`MURMURE-930`). The composer keeps the text as it stood at
Enter. When the last file lands, the send leaves if the text is the same. A change of the text, an
edit or a failed upload drops the wait, and the draft stays. A wait whose channel is off screen
leaves when the channel shows again. A reload drops it, and the draft comes back.

**The files of a draft** sit in its row of the local store, by their addresses (`MURMURE-931`). An
upload cut by a reload is lost.

**A file on a reply.** The composer of a thread takes files for its own draft (`MURMURE-856`,
`MURMURE-927`). Each file uploads under the channel's meta document, as a message's does, so the
relay learns no more than it learns of a message (`MURMURE-857`). The reply holds the files by
their addresses, and a copy to the channel holds the same ones (`MURMURE-858`, `MURMURE-861`).

A reply draws its files through the row of a message (`MURMURE-860`). Its delete erases each file
that no other live message or reply of its author carries (`MURMURE-859`). So a reply and its copy
keep a file until both go.

```rust
pub enum MurmureCommand {
    Reply {
        root: Id<Message>,
        draft: MessageDraft,
        attachments: Vec<Attachment>, // uploaded under the channel's `meta` (`MURMURE-857`)
        also_in_channel: ReplyEcho,
        now: Instant<Authored>,
        confirmed: Confirmation,
    },
    /* the other variants */
}
```

The command crosses from the view to the Logic thread by move, so no encoding changes (`BUS-001`).

**A click on a file** saves it. Only a raster image opens in a tab, since a tab runs in the
client's origin (section 5).

**An image previews** above the chips: a PNG, a JPEG or a GIF. The view asks the Logic thread
for each preview it paints. The Logic thread fetches the file, reads its header and moves the bytes
into a job of the converter thread, with no copy. The images module decodes it there, at the
preview size (`MURMURE-626`, `MURMURE-636`, `MURMURE-637`).
Its box holds its height before the picture lands, so the list does not jump.

**An animated GIF** plays from the frames the view holds. A paint picks the frame its clock
reaches, and names when the next is due. The frame loop repaints then, and only for a preview on
screen. Under reduced motion the first frame stays.

**The decoded pictures** sit on one shelf both regions share, bounded by `ambre-spec-budgets.md
section 6`.

**A delete takes the files with it** (`MURMURE-240`). The text leaves the ciphertext at the next
re-finalization; the files leave object storage at once. An erase that fails, offline for
instance, stays queued until it completes (`MURMURE-241`). A logout drops the queue: the next
session erases nothing of the previous user (`MURMURE-638`). A file the author's other copy still
carries stays until that copy goes too.

**Code.** `ambre-murmure/src/logic/attachment.rs`, `ambre-murmure/src/ui/uploads.rs`,
`ambre-murmure/src/ui/pictures.rs`, `ambre-murmure/src/logic/runtime/erasing.rs`,
`ambre-logic/src/pictures.rs`, and the page in `ambre-app/src/host/murmure.rs`.

---

## 4. SURFACE

| Trigger | Behaviour |
|---|---|
| drop a file on a channel or on a thread | an attachment of its draft, uploaded before the message leaves (`MURMURE-927`) |
| paste a picture or files, with no text beside them | the same, for the composer that holds the keyboard (`MURMURE-926`) |
| Enter during an upload | the message, sent once its files landed (`MURMURE-930`) |
| a click on a file chip of the composer | the file, taken off the draft (`MURMURE-945`) |
| a click on an image, its chip or its preview | the image, full size, in a new tab (`MURMURE-944`) |
| a click on a file | the file, saved (`MURMURE-944`) |

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| One media flow for every application | a Murmure upload path | a second path to seal, to address and to review |
| A send waits for its uploads | Enter does nothing during an upload | the user must watch the upload, then press again |
| A change of the draft drops the wait | the message leaves with the text of that moment | the author still writes, so half a sentence would leave |
| No GIF search | a search through a third-party service | each search would send what the user types to that service |
| A delete erases the files at once | keeping them until the re-finalization | nothing refers to a file once its message is empty, so waiting only delays the erasure the delete promised |
| Only a raster image opens in a tab | open every file the browser can show | a blob page runs in the client's origin, so an SVG or an HTML file would reach the session |
| The converter thread decodes a preview | decode it in the view, or on the Logic thread | a large GIF takes several frames' worth of time to decode. The render thread would drop them, and a key typed in another document would wait behind it on the Logic thread |
| Each frame held decoded | decode the next frame when it is due | each step of the animation would decode on the render thread, the stall `MURMURE-136` bans |
| One shelf for both regions | a shelf per region | a picture on both would be decoded and held twice |

---

## 6. NOT BUILT, AND NOT YET RULED

* **The erase queue lives in memory.** A reload before the retry leaves the blob.
* **A message copies as text alone.** Its picture does not follow a paste into another channel.
* **A HEIC, a GIF and a video keep their metadata.** They upload whole. A HEIC of a phone can hold
  the place it was taken, and the page does not say so.
* **An address no message holds stays on the relay.** A file taken off a draft, or a draft deleted
  with its channel, erases no blob.
* **Only PNG, JPEG and GIF preview.** Any other image shows as its chip alone.
* **The shelf is Murmure's own**, apart from the one cache `CANVAS-007` asks for. The `One media
  cache` Story (`ambre-roadmap.md` E8) merges it.
* **A dropped picture is fetched and decoded again** when it comes back on screen. No decoded frame
  is kept on the device.
* **An animation keeps the frames that fit** in its byte bound. A long GIF loops over its start.
* **Each frame is its own texture.** An animation past the texture budget uploads its frames again
  on each loop.
