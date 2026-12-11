# AMBRE -- THE LAUNCHER: WHAT THE HOME ANSWERS, AND HOW IT SHOWS

**Type:** Working note (UX study of the home screen of Ambre)
**Date:** 2026-12-08. **Code read:** the branch `ccr-41109845-w9-launcher` on that day, not run.
**Sources read:** the products of section 3, from the knowledge of the author on that day. No page
was fetched. A claim of section 3 is to check before a decision rests on it alone.
**Mockup:** `research/mockups/launcher.html`, which draws each decision of section 8.

> A working note, and not a specification. The rows follow in
> `specs/1-Foundations/ambre-spec-launcher.md`, as `unimplemented` rows bound to the
> `The launcher follows its mockup` Story (`ambre-roadmap.md` MVP). Where this note and the spec
> disagree, the spec wins.

## 1. WHAT THE HOME SHOWS TODAY

The code of `crates/ambre-app/src/landing.rs` and `doc_list.rs`, read on 2026-12-08:

| Part | Today | What it costs the user |
|---|---|---|
| layout | one column of 760 px, centred, over the frozen content surface | a wide screen shows two empty margins and a short list |
| header | the word Ambre, the user name as text, then four labelled buttons: Change passphrase, Sign out, New, Open a file | five controls of equal weight; the primary action reads as one more button |
| coherence | none of the header of an application: no Ambre menu, no search in the header, no avatar menu | a user learns two shells; Sign out sits in two places across the suite |
| creation | a New button that opens a menu of the kinds | two clicks for the second task of the page |
| list | one flat list, a band heading on the first row of its band, a card per row | sound: the order and the bands are verified (`CHROME-118` to `CHROME-126`) |
| card | a monogram tile, the name, a relative time, a Shared badge; Rename and Delete as text on hover | the actions hide from a touch screen and crowd a row on hover |
| shared with me | absent | a team finds an invitation only by scrolling |
| Murmure | absent | a user reaches a channel only by its address |
| limits | absent | `CHROME-488` waits for a place on the card |
| offline, loading | not drawn | the list either jumps in or stays blank |

The order, the bands, the search and the zero-knowledge rules hold, and this study keeps them. What
fails is the hierarchy: nothing on the page says what matters first.

## 2. WHAT THE HOME MUST ANSWER, BY FREQUENCY

Ambre has no usage data. The ranks below are an estimate for a team that works in Ambre all day.

| Rank | Question | Answer on the page |
|---|---|---|
| 1 | Where is the document I worked on? | the list, most recent first, with the name, the kind and the last write |
| 2 | How do I start a new one? | one button per kind above the list, one click each |
| 3 | What did someone share with me? | a view of the documents another member owns, with my role |
| 4 | Where is the document whose name I half remember? | the search field of the header, which filters the list in place |
| 5 | How do I reach my team's channels? | the spaces of Murmure in the navigation, one press each |
| 6 | What are the limits of this instance? | the expiry on each row, the space used and the retention at the foot of the navigation |

Ranks 1 and 2 take the top of the main column. Ranks 3 and 5 take the navigation, which costs no
height in the list. Rank 6 shows only on an instance that sets a limit (`CHROME-485`).

The limit rows already exist: `CHROME-479` to `CHROME-488` on the client and `SRV-377` to `SRV-382`
on the relay. `research/mockups/shared-chrome.html` words them: *Kept until 8 Jan* and *Deleted in
3 days*. The home takes the same words, so a user reads one vocabulary in the header of a document
and in its row.

## 3. HOW COMPARABLE PRODUCTS DO IT

| Product | What its home does | Keep | Reject, and why |
|---|---|---|---|
| Google Docs home | a row of templates to start a document, then the recent documents in a grid of thumbnails or a list, a filter by owner | the creation row on top; the filter by owner, as Shared with me | the thumbnails: a preview of an encrypted document is content, rendered and sealed per save (section 4 of the spec). The template gallery: no template exists |
| Google Drive | a left navigation with New, Home, My Drive, Shared with me, Recent; a storage meter at its foot; a list with name, owner and date | the navigation; Shared with me; the meter at the foot | the suggestions of the home: they rest on an activity analysis on the server, which a blind relay cannot run |
| Notion | a sidebar with the workspace, then a tree of pages; a home of recent pages as cards | the workspace in the sidebar, which becomes the spaces of Murmure | the tree: a folder name is content (`ambre-spec-launcher.md` section 4). The cards: a list reads faster at the size of a team |
| Proton Drive and Proton Docs | an encrypted drive: names decrypted on the device, a storage meter in the sidebar, Shared with me; the search builds a local index on the device | the decryption on the device, the meter, Shared with me | the drive as a second application: Ambre opens a document from its home, with no file manager between |
| Craft | a home of recent documents as large cards with previews; spaces in the sidebar | the spaces | the previews and the large cards: few documents per screen, and a preview is content |
| Figma, file browser | a sidebar of recents, drafts and teams; one creation entry per product; a grid of thumbnails or a list | one creation entry per kind; the list option | the thumbnails; the projects and teams as folders |
| Apple Pages, document browser | a grid of thumbnails; on a phone, tabs at the bottom and a + button that opens a template chooser | the tabs at the bottom and the + button on a phone | the chooser on every creation: the spec rejects a prompt on creation (`CHROME-037`) |

Four agreements stand out. Every product puts the creation at the top or in the navigation. Every
product separates what I own from what others share. Every drive puts the storage at the foot of
the navigation. Every phone application puts its places at the bottom edge.

The disagreement is the grid. A grid of thumbnails needs a preview, and a preview of an encrypted
document is the one thing Ambre cannot show for free. A list with a kind tile carries the same
facts in a third of the height.

## 4. THE ZERO-KNOWLEDGE CONSTRAINT

The relay stores every document and reads none of it (`ZK-001`). The home lives on that line.

| Fact on the page | Who knows it | Where it comes from |
|---|---|---|
| the identifier, the kind, the owner, the role, the member count | the relay, in the clear | the listing, routing metadata (`SRV-243`) |
| the time of the last write, the expiry time | the relay, in the clear | the listing (`SRV-243`, `SRV-379`) |
| the space used and the cap | the relay, in the clear | the answer of the limits (`SRV-377`) |
| whether a channel holds something past the read cursor | the relay, in the clear | the activity answer, a yes or no per document with no count (`SRV-109`, `SRV-110`, `ZK-015`) |
| the name of a document | the members alone | sealed under the document key; the Sync worker decrypts it, and the page gets it in the clear (`CHROME-044`) |
| the name of a space | the members alone | sealed the same way, decrypted on the device |
| a query | the device alone | the search filters the names the page holds (`CHROME-122`) |
| a preview, a word count | nobody | the home shows none: each is content, so each would be a second sealed object per document |

Two consequences shape the design. The search reads names, never contents, and the page says so
when a query finds nothing. A row shows only routing metadata beside the name, so it costs no
request and no decryption beyond the name.

The owner of a shared document has a display name, which the relay holds in the clear. The listing
carries only the owner's identifier, so a row that names the owner needs one answer per distinct
owner. The page keeps each answer for the session (section 9, R2).

## 5. THE PHONE

A phone of 390 px has no room for a navigation column, and its thumb reaches the bottom edge first.

* **Places at the bottom.** A tab bar of three tabs: Documents, Shared, Murmure. Apple Pages, Google
  Drive and Proton Drive all put their places there.
* **Creation over the tab bar.** A + button on the accent, as in `shared-chrome.html`. It opens a
  sheet of the three kinds and Open a file. A sheet, not a menu: `CHROME-032` turns a floating menu
  into a sheet on a phone.
* **A row of two lines.** The name, then the kind label, the last write, the members and the expiry.
  Each row is 60 px tall, over the 44 px of a touch target.
* **The row menu as a sheet**, from the More button or a long press.
* **The search** replaces the header while it is open, with a back arrow.
* **The limits.** The expiry rides the second line of a row. The space used sits in the avatar menu,
  as `CHROME-484` places it, and at the end of the list.

## 6. A LONG LIST

A team member may hold 2 000 documents after a year. The list must stay fast at that size.

| Cost | Size | Answer |
|---|---|---|
| arrange the rows: order, bands, query | 2 000 rows, one sort and one pass | a pure function (`CHROME-122`), far under a frame in native code; to measure on a phone |
| DOM of the list | about 10 nodes per row, 20 000 nodes | the browser lays out only what shows when each band carries `content-visibility: auto` |
| a keystroke in the search | one arrangement and one update of the list | a keyed list updates the rows that change; the target is one frame |
| binary size | the new view code in Main | `ambre-spec-budgets.md` section 5 holds the ceiling; the `The Main ceiling has room after the panel states` Story (`ambre-roadmap.md` MVP) owns the room |

No virtual scroll. A virtual list removes the rows off screen from the page. The find of the browser
then misses them, and a screen reader announces a wrong count. `content-visibility` gives most of the
gain and keeps every row in the page. The spec adds one budget row, for the keystroke.

## 7. ACCESSIBILITY

| Point | Decision |
|---|---|
| landmarks | the header is a banner, the search field a search landmark, the navigation a navigation, the list the main region |
| headings | the view title is the first heading; each band heading is a second-level heading, so a screen reader jumps band to band |
| a row | its name is a link to the document, with an accessible name that reads the name, the kind, the last write, the members or the role, and the expiry |
| Tab stops | one per row; the More button takes none. Shift+F10 on the row opens its menu, as on the content (`ambre-spec-shell.md`) |
| no hover | the More button always shows, at a low contrast, so a touch screen and a keyboard reach it (`CHROME-183`) |
| colour | the kind reads from its monogram and its label, never from its hue alone; the expiry warning reads from its words, the dot only repeats them |
| contrast | the faint ink of the tokens gives about 3:1 on the surface, under the 4.5:1 of small text. A row and a band heading use the muted ink |
| live region | one status line gives the count of a query and the loading state (`CHROME-123`) |
| motion | the placeholder rows stop pulsing under reduced motion |

## 8. DECISIONS

| # | Decision | Reason |
|---|---|---|
| D1 | The home takes the header of an application: the Ambre menu, the search field, the avatar menu, in that order | one shell for the suite. The home was the one page with a header of its own |
| D2 | Change passphrase and Sign out move to the avatar menu | the avatar menu answers "who I am" (`ambre-spec-shell.md` section 2). Four labelled buttons gave the header no hierarchy |
| D3 | The Ambre menu of the home lists Ambre home, New document, Open a file..., Keyboard shortcuts and Help | the file menu, without the entries that need an open document |
| D4 | One creation button per kind above the list, then Open a file... | creating is the second task; one click, as Figma and Google Docs do. No name prompt, as before (`CHROME-037`) |
| D5 | A left navigation: Documents, Shared with me, then the spaces of Murmure | the places a user goes, ranked; the navigation costs no height in the list |
| D6 | Shared with me lists the documents whose role is not owner, and shows the role | the listing already carries the role, so the view costs no request; the role says what the user may do |
| D20 | A row of a document the user does not own names its owner: Shared by, then the name | a team asks who shared a document; one request per owner, kept for the session (section 9, R2) |
| D21 | A space of Murmure shows one dot while something past the read cursor waits in it, with no count | a team sees where to go; the home reads the activity answer once, and opens no document (section 9, R4) |
| D7 | A row, not a card: 44 px, the kind tile, the name, the members, the last write, the expiry | dense enough for a team and readable at a glance. A grid needs previews, which are content |
| D8 | The name of a row is a link to the document | Ctrl+click, a middle click and a copied address work as the browser makes them work |
| D9 | A rename and a delete sit in a row menu, from a More button that always shows, a right click, a long press or Shift+F10 | the hover hid them from a touch screen; Delete shows to the owner alone, Rename to the owner and an editor |
| D10 | The search field of the header filters the list in place, over every document, and marks the match | the list is on screen, so a popup would hide the result. One field, one chord: Ctrl+K, as in an application |
| D11 | A query that finds nothing says that the search reads the names alone | a user who typed a word of the content learns why, and learns the guarantee |
| D12 | The first launch shows the three kinds with one line each, the two other ways in, and one line on encryption | the page teaches by its actions; no illustration and no tour |
| D13 | Loading shows placeholder rows, and the creation buttons work at once | the layout does not jump, and a user who came to create waits for nothing |
| D14 | Offline, the list stays; a row this device holds no copy of says it needs the network; a rename and a delete wait | the honest state of each row. A new document still opens, because the Logic thread mints it |
| D15 | On a retention, each row shows Kept until or Deleted in N days, in the words of the header; one line above the list names the documents of the warning window | `CHROME-488` placed; the line catches a document below the fold |
| D16 | On a cap, the foot of the navigation shows the space used, the meter and the way out | the home is where a user frees space; the avatar menu keeps the same line (`CHROME-484`) |
| D17 | On a phone: a tab bar, a + button and a sheet, rows of two lines | the thumb reaches the bottom edge; `CHROME-032` makes a menu a sheet |
| D18 | No kind takes the accent colour | the accent marks the primary action and the warnings; a kind on the accent would read as one |
| D19 | No virtual scroll; `content-visibility` per band; one budget row for a keystroke | the find of the browser and a screen reader read the whole list |

## 9. RULINGS OF THE OWNER, 2026-12-09

The owner reviewed the mockup on 2026-12-09 and ruled on four points. A second review the same day
answered the open questions, and replaced the first ruling on the unread marker (R4).

| # | Question | Ruling |
|---|---|---|
| R1 | Where do the limits rows of the home land? | with the `A client shows the limits of its instance` (`ambre-roadmap-journal.md`, shipped under MVP), which carries the answer of the relay they read |
| R2 | Does a shared row name its owner? | yes: Shared by, then the owner's display name. The page asks once per distinct owner and keeps the answer for the session. The relay learns nothing new, since the member already shares the document with that owner |
| R3 | Does a member who does not own a document get Leave? | yes, under a story of its own, the `A member leaves a shared document from its row` Story (`ambre-roadmap.md` MVP). The mockup does not draw it |
| R4 | Does a space of Murmure show an unread marker? | yes, with the launcher story: one dot per space, no count (`MURMURE-495`, `SRV-110`). The home reads the activity answer of the relay once it loads. A thread lights the dot only when the user follows it. The relay learns nothing new (`ZK-015`) |
| R5 | Does Open a file... on the home import a `.docx`, an `.xlsx` and a `.pptx`? | yes, in V1, under the `The home opens an office file as a new document` Story (`ambre-roadmap.md` V1). No spec row yet |
| R6 | Do the sign-in and the keys gate follow the visual language of the home? | yes; another session draws their mockup. No row is bound here |
| R7 | A view of starred documents? | no, not for now |

No question of this study is open.
