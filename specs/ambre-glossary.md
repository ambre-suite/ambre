# AMBRE -- THE GLOSSARY

**Type:** Register (every term of art, its gloss, and the synonyms it forbids)

> One row per term. The gloss names the idea; the reference holds the definition. `Forbidden` lists
> the words that mean the same thing and must not be written.

* **The gloss is not the definition.** It names an idea in a few words so a reader knows which term
  to reach for. The document in `Reference` defines it, and a reader who needs the rule goes there.
  A gloss that grows a condition, a figure or an RFC 2119 keyword
  has become a second specification, free to drift from the first. `scripts/prose.py` refuses one.
* **`Forbidden` is what a script holds.** `prose.py` reads this column and fails on any word it
  names. A frozen compound is written in parentheses and stays legal: `deny (not default-deny)`
  refuses the verb and allows the CORS policy.
* **A term earns a row by crossing documents.** A word used only in the document that defines it
  needs no row: the reader is already there.
* **The list grows by drift.** A synonym found in review becomes a `Forbidden` word here, and the
  gate holds it from that commit on. Nothing is listed ahead of a measurement.
* **This file is a register, not a specification.** It states no rule of its own, so it declares no
  contract table: `ambre-spec-template.md section 4` holds what a file of this class owes.

---

## 1. THE THREE THREADS, AND WHAT CROSSES THEM

| Term | Definition | Forbidden | Reference |
| :--- | :--- | :--- | :--- |
| thread | one of the three execution contexts of a client | | `1-Foundations/ambre-spec-architecture.md` |
| instance | one running copy of the application | | `1-Foundations/ambre-spec-architecture.md` |
| worker | a browser worker hosting a thread | | `1-Foundations/ambre-spec-architecture.md` |
| queue | a bounded, typed link between two threads | | `1-Foundations/ambre-spec-architecture.md` |
| conduit | the lock-free queue of the Main instance | | `1-Foundations/ambre-spec-architecture.md` |
| converter module | the wasm instance of one format family, fetched on its first conversion | | `1-Foundations/ambre-spec-architecture.md` |
| converter thread | the Main instance thread that runs conversions off the Logic thread | decode thread, picture thread | `1-Foundations/ambre-spec-architecture.md` |
| format family | the formats one converter module reads and writes | | `1-Foundations/ambre-spec-architecture.md` |
| package layer | the zip archive and its bounds, which every office codec shares | | `4-Prose/features/ambre-spec-prose-import-export.md` |
| feed | the receiving end of a view on the Logic to UI queue | | `1-Foundations/ambre-spec-message-bus.md` |
| doorbell | the wake-up signal of a parked thread | | `1-Foundations/ambre-spec-architecture.md` |
| call worker | the instance that seals the audio and video of one call | media worker | `1-Foundations/ambre-spec-call-media.md` |
| switchboard | the Main module routing each Logic event to a view or effect | frame relay, per-frame relay | `1-Foundations/ambre-spec-architecture.md` |
| plane | a class of traffic on the bus | | `1-Foundations/ambre-spec-message-bus.md` |
| content plane | the plane carrying document edits | | `1-Foundations/ambre-spec-message-bus.md` |
| service plane | the plane carrying correlated requests and responses | | `1-Foundations/ambre-spec-message-bus.md` |
| envelope | the typed wrapper of one hop | | `1-Foundations/ambre-spec-message-bus.md` |
| role gate | the check of this client's role on a document | | `1-Foundations/ambre-spec-message-bus.md` |
| full queue | a queue with no room left | | `1-Foundations/ambre-spec-message-bus.md` |
| drop | throw a message or a command away | discard | `1-Foundations/ambre-spec-message-bus.md` |
| command | a user intent travelling to the Logic thread | | `1-Foundations/ambre-spec-commands.md` |
| chord | a key combination bound to a command | | `1-Foundations/ambre-spec-commands.md` |
| two-step chord | a chord, then a second chord, which together run one command | chord sequence | `1-Foundations/ambre-spec-commands.md` |
| slash word | the label of a Prose slash menu item, after a slash | | `1-Foundations/ambre-spec-commands.md` |
| chip | the key cap a surface shows where a chord sits | | `1-Foundations/ambre-spec-commands.md` |
| chrome | the interface around a document | | `1-Foundations/ambre-spec-chrome.md` |
| form | a chrome screen that decides what the input of the user becomes | | `1-Foundations/ambre-spec-chrome.md` |
| form state | the plain value one form decides from, in its `State` | | `1-Foundations/ambre-spec-chrome.md` |
| form message | what happened to a form, a variant of its `Msg` | | `1-Foundations/ambre-spec-chrome.md` |
| ask | what a form wants done outside, which its view carries out (`Ask`) | | `1-Foundations/ambre-spec-chrome.md` |
| home region | the one region of the shell where a command lives | | `1-Foundations/ambre-spec-shell.md` |
| context panel | the region showing the document, or what applies to the selection | | `1-Foundations/ambre-spec-shell.md` |
| context bar | the floating bar of frequent panel actions over a selection | mini-bar, near-selection bar | `1-Foundations/ambre-spec-shell.md` |
| context menu | the menu a right click opens: the clipboard, then panel actions | | `1-Foundations/ambre-spec-shell.md` |
| creation bar | the region holding the modes that insert a new object | | `1-Foundations/ambre-spec-shell.md` |
| Ambre menu | the menu of file actions behind the logo | | `1-Foundations/ambre-spec-shell.md` |
| cover | the part of the canvas a floating surface hides | | `1-Foundations/ambre-spec-shell.md` |
| control primitive | one shared control of the chrome toolkit, drawn on the token scales | | `1-Foundations/ambre-spec-shell.md` |
| label column | the first column of a panel section, which holds every label | | `1-Foundations/ambre-spec-shell.md` |
| launcher | the surface that opens and lists documents | | `1-Foundations/ambre-spec-launcher.md` |
| view | the UI-thread object painting one document | | `1-Foundations/ambre-spec-ui.md` |

## 2. SYNC, AND THE DOCUMENT THAT CONVERGES

| Term | Definition | Forbidden | Reference |
| :--- | :--- | :--- | :--- |
| delta | one encrypted change to a document | | `1-Foundations/ambre-spec-delta-order.md` |
| delta order | the rule placing a delta against its peers | | `1-Foundations/ambre-spec-delta-order.md` |
| clock | the per-author counter carried by a delta, a `Seq<DeltaAuthor>` | | `1-Foundations/ambre-spec-delta-order.md` |
| quarantine | the hold for a delta that cannot apply yet | | `1-Foundations/ambre-spec-delta-order.md` |
| snapshot | a full document state, encrypted and signed | | `1-Foundations/ambre-spec-delta-order.md` |
| reference snapshot | the latest snapshot a member other than its author confirmed | | `1-Foundations/ambre-spec-sequencer.md` |
| sync | the thread owning the network and the crypto | | `1-Foundations/ambre-spec-sync.md` |
| relay | the server, which carries traffic it cannot read | | `1-Foundations/ambre-spec-zero-knowledge.md` |
| boundary | the line between what the relay learns and what it never learns | | `1-Foundations/ambre-spec-zero-knowledge.md` |
| channel | a Murmure conversation: public, private or direct | | `5-Murmure/features/ambre-spec-murmure-channels.md` |
| topic | a publish-subscribe address of the relay fan-out | | `1-Foundations/ambre-spec-broadcast.md` |
| channel topic | the text a member types under a Murmure channel name | | `5-Murmure/features/ambre-spec-murmure-channels.md` |
| forum | a Murmure channel of titled, tagged posts, each with its thread | | `5-Murmure/features/ambre-spec-murmure-forums.md` |
| space | a group of Murmure channels, itself a document | | `5-Murmure/ambre-spec-murmure-schema.md` |
| catalogue | the sealed list of the public channels of a space | | `5-Murmure/ambre-spec-murmure-schema.md` |
| category | a named group of the public channels of a space | sidebar section, channel section, channel folder, sidebar folder | `5-Murmure/features/ambre-spec-murmure-sidebar.md` |
| segment | one time slice of a Murmure channel, held as one document | | `5-Murmure/ambre-spec-murmure-schema.md` |
| finalize | close a segment for good, as one immutable snapshot | | `5-Murmure/features/ambre-spec-murmure-segments.md` |
| amendment | a late edit or delete of a final segment | | `5-Murmure/ambre-spec-murmure-schema.md` |
| history boundary | a key rotation with no link, which later members cannot read past | | `5-Murmure/features/ambre-spec-murmure-channels.md` |
| membership log | the signed record of every invite, revoke and role change | | `1-Foundations/ambre-spec-membership.md` |
| census | the opens a removal runs to read the clocks it caps | probe open | `1-Foundations/ambre-spec-membership.md` |
| residency | where a document lives: in memory, on disk, or neither | | `1-Foundations/ambre-spec-residency.md` |
| user settings | one user's own choices, kept in one sealed document that follows them | | `1-Foundations/ambre-spec-user-settings.md` |
| boot hint | two settings a device keeps in the clear, read before the unlock | | `1-Foundations/ambre-spec-user-settings.md` |
| activity summary | the sealed header that tells what an update holds | | `1-Foundations/ambre-spec-residency.md` |
| light subscription | what a document not held in memory still costs | | `1-Foundations/ambre-spec-residency.md` |
| peer | one participant of a document | | `1-Foundations/ambre-spec-presence.md` |
| PeerID | the Loro identifier of one writing session | | `1-Foundations/ambre-spec-op-authorship.md` |
| session nonce | the random value a PeerID derives from | | `1-Foundations/ambre-spec-op-authorship.md` |
| peer registry | the map from a PeerID to its user, inside a document | | `1-Foundations/ambre-spec-op-authorship.md` |
| IdCounter | the per-session counter an id is minted from, beside a PeerID | | `3-Toile/ambre-spec-toile-schema.md` |
| `TimeSpan<U>` | a span of time, counted in one unit | pagemillis | `1-Foundations/ambre-spec-architecture.md` |
| `Instant<C>` | a point in time on one time base, never `std::time::Instant` | pagetime, unixmillis, unixseconds | `1-Foundations/ambre-spec-architecture.md` |
| `TimeUnit` | the marker of a unit: `Ms`, `Sec`, `Ns`, `FracMs`, `Day` or `FracDay` | | `1-Foundations/ambre-spec-architecture.md` |
| `ClockUnit` | a unit a clock reads, which converts to a `Duration` | | `1-Foundations/ambre-spec-architecture.md` |
| `TimeBase` | the marker of the clock and epoch an instant counts from | | `1-Foundations/ambre-spec-architecture.md` |
| `StoredAsI64` | a whole count that a store keeps as a signed integer | | `1-Foundations/ambre-spec-architecture.md` |
| count | how many things of one kind, addressing nothing, as `Count<K>` | tally | `1-Foundations/ambre-spec-architecture.md` |
| len | an extent in the index space of one axis, as `Len<A>` | | `1-Foundations/ambre-spec-architecture.md` |
| `Instant<Authored>` | the author's wall clock in Unix milliseconds, shown and never trusted | | `5-Murmure/ambre-spec-murmure-schema.md` |
| `Instant<Relayed>` | the relay's wall clock in Unix milliseconds, as it stamps a row | | `1-Foundations/ambre-spec-architecture.md` |
| page clock | the page's monotonic milliseconds, restarted on every load | | `1-Foundations/ambre-spec-frame.md` |
| presence | who is on a document, and where | | `1-Foundations/ambre-spec-presence.md` |
| presence sample | one peer's presence, as last sent | presence frame | `1-Foundations/ambre-spec-presence.md` |
| avatar | the picture or the initials that stand for a user | profile picture | `1-Foundations/ambre-spec-profile.md` |
| ephemeral | a message kept by nothing after delivery | ephemeral frame | `1-Foundations/ambre-spec-broadcast.md` |
| broadcast | one message sent to every subscriber | | `1-Foundations/ambre-spec-broadcast.md` |
| wire message | one message on the socket between a client and the relay | inbound frame | `1-Foundations/ambre-spec-broadcast.md` |
| sequencer | the relay half that numbers deltas | | `1-Foundations/ambre-spec-sequencer.md` |
| seq | a number one issuer hands out going up, each once | | `1-Foundations/ambre-spec-architecture.md` |
| membership | who may open a document, and as what | | `1-Foundations/ambre-spec-membership.md` |
| invite | the two-phase gesture adding a member | | `1-Foundations/ambre-spec-membership.md` |
| trash | where a deleted document waits, whole, for a restore or its erasure | recycle bin | `1-Foundations/ambre-spec-server.md` |
| copy | a new document that holds what another one showed | | `1-Foundations/ambre-spec-duplicate.md` |
| version of a document | a mark over its history, which a member opens or restores | | `1-Foundations/ambre-spec-versions.md` |
| restore | the edit that makes a document show a version again | | `1-Foundations/ambre-spec-versions.md` |
| draft | a document in no list, until it has its name | | `1-Foundations/ambre-spec-server.md` |
| session | one sign-in of an account on one device, until it ends | | `1-Foundations/ambre-spec-session.md` |
| organization | the account a document and its members belong to | | `1-Foundations/ambre-spec-organizations.md` |
| blob | an opaque encrypted payload held outside a document | | `1-Foundations/ambre-spec-object-store.md` |
| media | a picture or a file placed in a document | | `1-Foundations/ambre-spec-media.md` |
| evict | choose a cache victim and remove it | | `1-Foundations/ambre-spec-drawing-surface.md` |
| refuse | turn an input away | deny (not default-deny) | `1-Foundations/ambre-spec-schema-version.md` |

## 3. THE CRYPTOGRAPHY, AND THE FILE

| Term | Definition | Forbidden | Reference |
| :--- | :--- | :--- | :--- |
| seal | encrypt, and bind the ciphertext to its context | | `1-Foundations/ambre-spec-sealed-envelope.md` |
| sealed envelope | the shape every encrypted message takes | sealed frame | `1-Foundations/ambre-spec-sealed-envelope.md` |
| call | live audio and video between members of one channel | huddle | `1-Foundations/ambre-spec-call-media.md` |
| chunk | one encoded picture or audio packet of a call | media frame, video frame, audio frame | `1-Foundations/ambre-spec-call-media.md` |
| ring | the alert and the tone of an incoming call | incoming call screen | `5-Murmure/features/ambre-spec-murmure-calls.md` |
| sender key | the key one participant seals its chunks with during a call | meeting key | `1-Foundations/ambre-spec-call-media.md` |
| SFU | the server that forwards the sealed chunks of a call | media server | `1-Foundations/ambre-spec-call-media.md` |
| commitment tag | the tag binding a ciphertext to one key | | `1-Foundations/ambre-spec-sealed-envelope.md` |
| Alice | an honest member in a scenario, like Bob and Carol | | `1-Foundations/ambre-spec-zero-knowledge.md` |
| Mallory | a malicious member in a scenario, holding a legitimate key | | `1-Foundations/ambre-spec-zero-knowledge.md` |
| Eve | a passive network attacker in a scenario | | `1-Foundations/ambre-spec-zero-knowledge.md` |
| key hierarchy | the derivation tree of every key a client holds | | `1-Foundations/ambre-spec-zero-knowledge.md` |
| document key | the key that seals one document | | `1-Foundations/ambre-spec-zero-knowledge.md` |
| user key | the key derived from the account passphrase | | `1-Foundations/ambre-spec-zero-knowledge.md` |
| X-Wing key | the post-quantum key of an account that a key is wrapped to | | `1-Foundations/ambre-spec-zero-knowledge.md` |
| ML-DSA key | the post-quantum key of an account that signs a trust anchor | | `1-Foundations/ambre-spec-zero-knowledge.md` |
| Secret | the one wrapper that holds and wipes a typed secret value | | `1-Foundations/ambre-spec-zero-knowledge.md` |
| sink | a function that lends secret text to one foreign call | | `1-Foundations/ambre-spec-architecture.md` |
| bearer credential | a token or an address that grants access to whoever holds it | | `1-Foundations/ambre-spec-zero-knowledge.md` |
| fixed-width value | bytes whose role fixes their count, such as a key | | `1-Foundations/ambre-spec-message-bus.md` |
| key rotation | replacing a document key, and what follows | | `1-Foundations/ambre-spec-key-rotation.md` |
| key chain | the links that seal each older document key under the next one | | `1-Foundations/ambre-spec-key-rotation.md` |
| key identifier | the hash that names a document key without revealing it | | `1-Foundations/ambre-spec-key-rotation.md` |
| pair key | the key two exchange keys derive to seal each wrap between them | | `1-Foundations/ambre-spec-key-rotation.md` |
| fingerprint | the readable digest of a public key | | `1-Foundations/ambre-spec-key-verification.md` |
| link key slot | the client bytes an install fills with its link key | | `1-Foundations/ambre-spec-zero-knowledge.md` |
| machine member | a program holding the document key, bound by its role | | `1-Foundations/ambre-spec-machine-access.md` |
| inbox | the write-only drop box of one document | | `1-Foundations/ambre-spec-machine-access.md` |
| inbox writer | a program that posts to an inbox and reads nothing | | `1-Foundations/ambre-spec-machine-access.md` |
| addressed key | the key that opens only the envelopes sent to one machine | | `1-Foundations/ambre-spec-machine-access.md` |
| macro | code stored in a document, run by a member client after approval | | `1-Foundations/ambre-spec-macros.md` |
| integrator | the member who put one version of a macro in one document | | `1-Foundations/ambre-spec-macros.md` |
| publisher | whoever wrote a macro; a third party signs the package it publishes | | `1-Foundations/ambre-spec-macros.md` |
| container | the file wrapping a document on disk | | `1-Foundations/ambre-spec-docfile.md` |
| doc_type | the header byte naming the owning application | | `1-Foundations/ambre-spec-docfile.md` |
| magic | the four bytes opening every container | | `1-Foundations/ambre-spec-docfile.md` |
| sealed container | a container a passphrase opens | | `1-Foundations/ambre-spec-docfile.md` |
| showcase bundle | a board exported as one plaintext page that needs no relay | | `3-Toile/features/ambre-spec-toile-import-export.md` |
| conversion report | what a finished import or export carried and lost, construct by construct | | `1-Foundations/ambre-spec-interop.md` |
| construct | a thing a document holds that a conversion carries or loses | | `1-Foundations/ambre-spec-interop.md` |
| commit | land a transaction | | `1-Foundations/ambre-spec-docfile.md` |
| schema version | the version of the CRDT shape inside a payload | | `1-Foundations/ambre-spec-schema-version.md` |
| CRDT container | a map, list, text or counter inside a document's CRDT | | `1-Foundations/ambre-spec-schema-version.md` |
| migration | one forward step between two versions | | `1-Foundations/ambre-spec-schema-version.md` |

## 4. THE SCREEN

| Term | Definition | Forbidden | Reference |
| :--- | :--- | :--- | :--- |
| frame | one pass of the paint loop | | `1-Foundations/ambre-spec-frame.md` |
| repaint | painting a frame again | | `1-Foundations/ambre-spec-frame.md` |
| dirty flag | the mark saying a repaint is owed | | `1-Foundations/ambre-spec-frame.md` |
| drawing surface | the trait every painting target implements | | `1-Foundations/ambre-spec-drawing-surface.md` |
| back end | one implementation of the drawing surface | | `1-Foundations/ambre-spec-drawing-surface.md` |
| render asset | a font or a picture the painter needs | | `1-Foundations/ambre-spec-render-assets.md` |
| design token | a named value of the visual system | | `1-Foundations/ambre-spec-design-tokens.md` |
| control scale | the heights a control of the chrome takes | | `1-Foundations/ambre-spec-design-tokens.md` |
| palette | the set of colours one theme resolves to | | `1-Foundations/ambre-spec-design-tokens.md` |
| theme | the light or dark choice a palette answers | | `1-Foundations/ambre-spec-design-tokens.md` |
| kinetic scroll | the shared pan, flick and edge scroll of every app | | `1-Foundations/ambre-spec-kinetic-scroll.md` |
| consumed | an input event a handler took, which stops there (`Consumed`) | | `1-Foundations/ambre-spec-text-input.md` |
| zoom | the scale between a document or a board and the screen | | `1-Foundations/ambre-spec-zoom.md` |
| pixel space | the marker type a length is measured in, as `Px<View>` | | `1-Foundations/ambre-spec-high-density.md` |
| preset ladder | the ordered zoom stops a gesture steps through | | `1-Foundations/ambre-spec-zoom.md` |
| undo | taking back the last change of this client | | `1-Foundations/ambre-spec-undo.md` |
| document locale | the language tag the content is formatted in | | `1-Foundations/ambre-spec-locale.md` |
| interface language | the language the reader's own menus are in | | `1-Foundations/ambre-spec-locale.md` |
| reader convention | which locale a reader sees and types numbers in (`NumberConvention`) | | `1-Foundations/ambre-spec-locale.md` |
| reader locale | the locale a reader holds on their own device | | `1-Foundations/ambre-spec-locale.md` |
| neutral forms | how a number and a date are written when no locale resolves | | `1-Foundations/ambre-spec-locale.md` |
| chart | figures turned into a drawing of marks, axes and a legend | | `1-Foundations/ambre-spec-charts.md` |
| chart kind | the shape a chart gives its values, one of eight | | `1-Foundations/ambre-spec-charts.md` |
| series | the values of a chart that share a name and a colour | | `1-Foundations/ambre-spec-charts.md` |
| reduction | the points kept of a long series, for the pixels there are | decimation, downsampling | `1-Foundations/ambre-spec-charts.md` |
| heading number | the counters drawn in front of a heading | | `4-Prose/features/ambre-spec-prose-headings.md` |
| headings list | the headings of a document by level, which a reader moves by | | `4-Prose/features/ambre-spec-prose-headings.md` |
| heading in view | the heading of the section at the top of the canvas | | `4-Prose/features/ambre-spec-prose-viewport.md` |
| drop cap | the first letter of a paragraph drawn across several of its lines | lettrine | `4-Prose/features/ambre-spec-prose-drop-caps.md` |
| formatting mark | a sign drawn on screen for a character that shows nothing | | `4-Prose/features/ambre-spec-prose-formatting-marks.md` |

## 5. THE METHOD

| Term | Definition | Forbidden | Reference |
| :--- | :--- | :--- | :--- |
| belt | the floor of tests an increment cannot land without | | `1-Foundations/ambre-spec-testing.md` |
| seam | the joint where a test reaches inside | | `1-Foundations/ambre-spec-testing.md` |
| tier | one of the three places a test runs | | `1-Foundations/ambre-spec-testing.md` |
| mechanism ladder | the ordered strengths a verification can claim | | `1-Foundations/ambre-spec-testing.md` |
| regime | the verification a component shape owes | | `1-Foundations/ambre-spec-testing.md` |
| primitive allowlist | the file naming each site that keeps a bare primitive, and why | | `1-Foundations/ambre-spec-testing.md` |
| issuer | the one source of the sequence numbers of a family | | `1-Foundations/ambre-spec-architecture.md` |
| IssueRight | the value that opens an issuer of a family | | `1-Foundations/ambre-spec-architecture.md` |
| fixture | a stored artifact a test reads instead of building | | `1-Foundations/ambre-spec-fixtures.md` |
| freeze | pin an artifact at a version | | `1-Foundations/ambre-spec-fixtures.md` |
| frozen artifact | a fixture pinned at an older version | | `1-Foundations/ambre-spec-fixtures.md` |
| input fixture | a file in a foreign format that a converter test reads | | `1-Foundations/ambre-spec-interop.md` |
| provenance line | the one row that says where an input fixture comes from | | `1-Foundations/ambre-spec-interop.md` |
| budget | a performance or resource target with a row | | `1-Foundations/ambre-spec-budgets.md` |
| contract row | one falsifiable rule of a specification | | `ambre-spec-template.md` |
| invariant | a contract row holding at every instant | | `ambre-spec-template.md` |
| rejected alternative | an option weighed and set aside, in writing | | `ambre-spec-template.md` |
| reject | settle a pending suggestion against its author | | `4-Prose/features/ambre-spec-prose-track-changes.md` |
| story | one scheduled unit of work | | `ambre-roadmap.md` |
| spike | throwaway code that answers one question before the rows | prototype, POC | `../ai/ambre-story-workflow.md` |
| epic | the stories of one milestone, one section of the roadmap | | `ambre-roadmap.md` |

## 6. THE SPREADSHEET

| Term | Definition | Forbidden | Reference |
| :--- | :--- | :--- | :--- |
| formula source | a cell's text with each reference at its position | | `2-Trame/features/ambre-spec-trame-formula-engine.md` |
| stored formula | a cell's text bound to sheet ids and line identities | | `2-Trame/features/ambre-spec-trame-formula-engine.md` |
| display formula | a cell's text as the formula bar shows it | | `2-Trame/features/ambre-spec-trame-formula-engine.md` |
| function name | the name a formula calls a built-in function by | | `2-Trame/features/ambre-spec-trame-function-library.md` |
| date serial | a spreadsheet date held as days, the time in the fraction: `Instant<SheetDateTime>` | | `2-Trame/features/ambre-spec-trame-function-library.md` |
| date parts | a year, month and day whose day may pass its month | | `2-Trame/features/ambre-spec-trame-function-library.md` |
| civil date | a valid UTC calendar year, month and day | | `4-Prose/features/ambre-spec-prose-headers-footers.md` |
| cell rect | a rectangle of cells, both corners included | | `2-Trame/features/ambre-spec-trame-selection.md` |
| cell number | a finite number a cell holds, as it crosses the bus | | `2-Trame/features/ambre-spec-trame-status-bar.md` |
| grid cursor | the pointer shape the grid sets on the canvas | | `2-Trame/features/ambre-spec-trame-resize.md` |
| frozen pane | the leading rows and columns that stay on screen in a scroll | | `2-Trame/features/ambre-spec-trame-grid-viewport.md` |
| wrapping | a cell's line past its column: overflow, wrap or clip | | `2-Trame/features/ambre-spec-trame-cell-rendering.md` |
| find text | the query of a find, as typed, never empty | | `1-Foundations/ambre-spec-find.md` |
| find options | the refinements a find applies to its query | | `1-Foundations/ambre-spec-find.md` |
