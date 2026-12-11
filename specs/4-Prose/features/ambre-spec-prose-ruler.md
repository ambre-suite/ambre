# AMBRE -- FEATURE: THE RULER

**Type:** Vertical (feature)

> A horizontal scale above the page, carrying three handles. Where the first line starts, where the
> rest of the paragraph starts, and where every line ends. Drag one and the paragraph moves with it.

The three values it writes are the paragraph's, and they belong to
`features/ambre-spec-prose-inline-styles.md`. The page width it is drawn against belongs to
`features/ambre-spec-prose-pagination.md`.

---

## 1. CONTRACT

The only mandatory read. Stated in user terms: no container, no type, no function. Grammar and
status values are normative in `ambre-spec-template.md`.

### 1.1 The state

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-064` | `OBS` | The handles MUST show the indents of the block the caret is in, whichever block that is. | this spec section 3 | `ambre_prose::view::ruler::tests::the_handles_show_the_caret_blocks_laid_out_indents` | none | verified |
| `PROSE-UI-075` | `OBS` | The values the handles show MUST be the ones the page is laid out with, not the block's own stored keys. | this spec section 3; this spec section 5 | `ambre_prose::view::ruler::tests::the_handles_show_the_caret_blocks_laid_out_indents` | none | verified |
| `PROSE-UI-065` | `OBS` | The scale MUST stay aligned with the page's content width, at any zoom and at any horizontal offset of the page column. | this spec section 3 | `ambre_prose::view::ruler::tests::the_scale_follows_the_column_at_any_zoom` -- the canvas coordinates; `ambre_prose::chrome_panel::the_ruler_element_sits_on_the_column_it_was_given` -- the element and its handles moved onto the page by the canvas origin, in a headless document | none | verified |
| `PROSE-UI-257` | `OBS` | Each handle MUST be drawn from the theme tokens, in the dimmed text at rest and in the accent under the pointer and while it is dragged. | this spec section 4; this spec section 3, the values the owner ruled | `ambre_canvas::theme::stylesheet_tests::the_ruler_markers_read_the_tokens_with_a_hover_and_a_drag_state` -- the rules of the shell sheet: the colour at rest, under the pointer and in a drag, the triangle painted in it, and the track; `ambre_prose::tests::chrome_ui::a_ruler_drag_hands_back_one_release` -- wasm tier: the marker carries no glyph, and shows its drag state from the press to the release | none | verified |
| `PROSE-UI-346` | `OBS` | On a phone, the page MUST show no ruler, whatever the choice of its user. | this spec section 3; `PROSE-UI-307`; `PROSE-UI-299` | `ambre_app::shell::prose_phone::a_phone_page_shows_no_ruler` -- wasm tier, a ruler shown by its user in frames of 370 and 800 px under the shell stylesheet | none | verified |

### 1.2 Drag a handle

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-230` | `POST` | Releasing the first-line handle MUST write the first-line indent alone, counted from the left indent. | this spec section 3 | `ambre_prose::view::ruler::tests::the_first_line_handle_writes_the_first_line_indent_alone` | none | verified |
| `PROSE-UI-063` | `POST` | Releasing a handle MUST write the paragraph once, whatever the length of the drag. | this spec section 3 | `ambre_prose::view::ruler::tests::a_drag_of_any_length_writes_the_paragraph_once`; `ambre_prose::tests::chrome_ui::a_ruler_drag_hands_back_one_release` -- wasm tier: the pointer's release hands back one value, at the point it let go | none | verified |
| `PROSE-UI-076` | `FRAME` | A handle in motion MUST NOT touch the document: the paint follows the pointer and nothing is written until the release. | this spec section 3 | `ambre_prose::view::ruler::tests::a_drag_of_any_length_writes_the_paragraph_once`; `ambre_prose::tests::chrome_ui::a_ruler_drag_hands_back_one_release` -- wasm tier: the handle element follows each move, and no move hands a release back | none | verified |
| `PROSE-UI-228` | `POST` | A released handle MUST stay inside the content column. | this spec section 3 | `ambre_prose::view::ruler::tests::a_handle_stays_inside_the_column_and_short_of_the_other` | none | verified |
| `PROSE-UI-229` | `POST` | A released handle MUST leave at least 36 points between the two indents. | this spec section 3, the values the owner ruled | `ambre_prose::view::ruler::tests::a_handle_stays_inside_the_column_and_short_of_the_other` | none | verified |

### 1.3 Toggle the ruler

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
|---|---|---|---|---|---|---|
| `PROSE-UI-284` | `FRAME` | The ruler toggle of the status bar MUST write nothing into the document; a hidden ruler MUST leave the page bare for that user alone. | this spec section 3; `CHROME-149`, `CHROME-272` | `ambre_prose::tests::chrome_ui::a_hidden_ruler_leaves_the_page_bare` -- wasm tier, the handles leave and come back and no release is handed back; `ambre_app::host::prose::tests::the_zoom_chip_closes_the_band_and_zooms_the_page` -- the toggle of the band flips the view state alone | none | verified |
| `PROSE-UI-307` | `POST` | The ruler MUST stay hidden until its user shows it, and the choice MUST follow the account on every device. | this spec section 3; `SETTINGS-056`; `SETTINGS-012` | `ambre_app::shell::prose_status::tests::the_ruler_follows_the_account` -- wasm tier, the account moves the ruler, a press reaches the account, and no value of the account is written back; `ambre_prose::tests::chrome_ui::a_hidden_ruler_leaves_the_page_bare` -- wasm tier, the ruler is hidden by default | none | verified |
| `PROSE-UI-308` | `FRAME` | Until the settings of the account answer, a page MUST show the ruler its device showed last, so the ruler never shows and then leaves. | this spec section 3; `SETTINGS-010` | `ambre_app::shell::prose_status::tests::a_page_boots_with_the_ruler_the_device_kept` -- wasm tier, a fresh device shows no ruler and a kept word holds at boot | none | verified |

* **Budget.** none of its own. A drag paints the handle and nothing else until release, the point
  of `PROSE-UI-063`. The frame it sits inside is the row of `ambre-spec-budgets.md section 2`, and
  no document write happens during the gesture.
* **Boundary.** none: the ruler reads view state and emits one command on release. It holds no key
  and opens no socket (`PROSE-UI-002`).
* **Verification.** 13 `verified`. Host tests hold every row on the view's state: a drag of any
  length yields one command on release, and the motion writes nothing. The element has no command
  queue, so it cannot write during the gesture. The browser tier holds the placement in CSS pixels
  at three zooms (`ambre-spec-testing.md section 6`).

---

## 2. WHAT EACH USER SEES

The ruler is local; the indents it writes are the document's. No test resolves yet: the last column
names the row each scenario rests on.

| Alice does | Bob does | The document holds | Each user sees | Test |
|---|---|---|---|---|
| drags the left indent across the page | watches | nothing, until she releases | Alice's handle moving; Bob's paragraph unchanged | none -- `PROSE-UI-063` |
| releases it | watches | one left indent | the paragraph indented on both screens | none -- `PROSE-UI-063` |
| sets the left indent | sets the spacing of the same paragraph | both properties, neither lost | Alice's indent and Bob's spacing | none -- `PROSE-FEAT-025` |
| sets the left indent | sets the left indent of the same paragraph | one of the two values | the same paragraph on both screens | none -- `PROSE-FEAT-025` |
| moves the caret into a quote | watches | nothing: a caret is local | Alice's handles at the quote's indents | none -- `PROSE-UI-064` |
| shows the ruler on her laptop | works with no ruler | nothing: the choice is Alice's setting | the ruler for Alice on her laptop, none on her phone, and none for Bob | none -- `PROSE-UI-307`, `PROSE-UI-346` |

---

## 3. MODEL

**Containers.** This feature owns none. It writes three of the nine paragraph properties, through
the command of `features/ambre-spec-prose-inline-styles.md`.

**The state the view publishes.** The ruler is a DOM element fixed to the editor chrome, so it does
not scroll with the page. The canvas view is what knows where the page column sits and how wide it
is. It publishes that (`ambre-spec-ui.md section 2`).

```rust
// ambre-prose/src/view/ruler.rs -- published to the chrome component, never drawn on the canvas

pub struct RulerState {
    pub visible:       RulerHandles,  // Hidden | Visible
    /// Where the content column starts and how wide it is, from the canvas's corner.
    pub page_left:     Px<View>,
    pub content_width: Px<View>,
    /// How wide one point is on the canvas, at the zoom the column is drawn at.
    pub point_width:   Px<View>,
    /// The indents of the block the caret is in, as laid out.
    pub indent_first:  PrintLength<Pt>,
    pub indent_left:   PrintLength<Pt>,
    pub indent_right:  PrintLength<Pt>,
}

pub enum RulerHandle { IndentFirst, IndentLeft, IndentRight }
```

The view publishes pixels of the view, from the canvas's corner, and the host publishes where that
corner sits on the page. The element moves the ruler onto the page by that origin, and moves each
pointer back by it. It holds the drag, a `RulerDrag`, and hands back a `RulerRelease`: the handle
and the indent in points, so no pixel crosses back.

**A phone shows no ruler.** The phone of `research/mockups/shared-chrome.html` fits the page to
the width and draws no ruler. The stylesheet hides the element under the phone width, and the
choice of the user stays as the account holds it (`PROSE-UI-346`). The same user sees the ruler
again on a wider window.

**Steps, for one drag:**

1. a press on a handle records which one, and the element paints it at the pointer. The element
   holds no queue, so the document is untouched (`PROSE-UI-076`);
2. the release converts the handle's position into whole points, against the content column, kept
   inside it and short of the other handle (`PROSE-UI-065`, `PROSE-UI-228`, `PROSE-UI-229`);
3. the view sends one `SetParagraphStyle` carrying the one property that moved, or nothing when it
   did not. An absent property is left alone. A concurrent change to another one survives,
   and an inherited value stays inherited (`PROSE-FEAT-025`).

**One command per gesture.** Writing on release makes a drag one operation on the wire and one
undo step (`features/ambre-spec-prose-undo.md`).

**The handles follow the caret** (`PROSE-UI-064`), and read the block's effective settings through
the cascade rather than its stored keys. A paragraph inheriting its indents from a style shows
the values it is laid out with (`PROSE-FEAT-020`, `PROSE-UI-075`).

**The scale is the page's.** Zero is the page's left margin and the length is the content width,
both from the layout. A zoom moves the ruler with the page (`PROSE-UI-065`,
`features/ambre-spec-prose-viewport.md`).

**Shown or hidden is a choice of the user.** The ruler is hidden by default. The Ruler toggle of
the status bar shows it, and the choice is a setting of the account (`SETTINGS-056`). So the
choice follows the user to each device, and no peer sees it (`PROSE-UI-307`). The toggle writes
nothing into the document (`PROSE-UI-284`).

**The boot shows no ruler that then leaves.** The settings answer after the first frame. So each
device also keeps the last choice it showed, and the page boots from that word (`PROSE-UI-308`):

1. A device that kept no word shows no ruler, the default.
2. A device that kept a word shows that choice at once.
3. Once the account answers, its choice wins. A device that kept no word then shows the ruler
   of an account that holds it shown, with no ruler hidden after it showed.

**Code:** `crates/ambre-prose/src/view/ruler.rs`, the element `ProseRuler` in
`crates/ambre-prose/src/chrome/ruler.rs`, and the host's `take_ruler` and `publish_ruler`. The
binding to the account is `bind_ruler` in `crates/ambre-app/src/shell/prose_status.rs`.

**The values the owner ruled.** The owner ruled each value of this table on 2026-12-10. Each row
it names cites the reason the table gives.

| Row | Value | Reason |
| :--- | :--- | :--- |
| `PROSE-UI-257` | a handle is dimmed at rest, in the accent under the pointer | a dimmed ruler stays quiet, and the accent marks the live handle, as elsewhere in the chrome |
| `PROSE-UI-229` | 36 pt at least between the two indents | the value matches the 36 pt indent step of `PROSE-UI-267` and leaves room for a word |

---

## 4. SURFACE

| Trigger | What happens |
|---|---|
| a press on a handle | the handle follows the pointer, and nothing is written |
| the release | the paragraph's indent is set, in one operation |
| the ruler toggle of the status bar | the ruler hides or shows for this user on each of their devices, and nothing is written into the document (`PROSE-UI-284`, `PROSE-UI-307`) |
| a caret move to another block | the three handles jump to that block's values |
| a zoom, or a horizontal scroll | the scale and the handles move with the page column |
| the pointer over a handle | the handle takes the accent |

**The look.** A hairline track; the first-line handle points down from its top, the side handles
up from its bottom. Each is a triangle the sheet draws in a token colour (`PROSE-UI-257`).

The element, its keyboard reachability and its pointer capture are the shared chrome toolkit's, and
are not respecified here (`ambre-spec-chrome.md`).

---

## 5. REJECTED ALTERNATIVES

| Decision | Rejected alternative | Why not |
| :--- | :--- | :--- |
| The write happens on release | writing on every pointer move | it floods the document and the network for a gesture that lasted a second: hundreds of deltas on the wire, and an undo stack no author can walk back through. A drag is one intent and deserves one operation |
| The ruler is DOM chrome, fixed above the page | drawing the ruler as a `DrawSurface` band inside the scrolled column | the canvas owns content and the DOM owns everything else (`UI-THREAD-001`), and a band on the canvas scrolls with the page it is measuring. Fixed in the chrome, it stays visible while the author reads page four |
| It shows the effective values, not the stored ones | reading the block's own keys | it shows nothing for every paragraph that uses a style. A paragraph inheriting its indents has no stored indent, so zero tells the author the opposite of what the page shows, and the cascade already answers the question |
| It shows one paragraph | showing the selection's common values | it is blank for most real selections and needs a fourth, mixed rendering. The handles are a few numbers and a selection can span two hundred paragraphs with two hundred different triples, so following the caret is the one rule that always has an answer |

---

## 6. NOT BUILT, AND NOT YET RULED

* **The first-line handle stops at the left indent.** A hanging indent is laid out as none
  (`PROSE-FEAT-310`), so the handle shows zero for it and cannot drag past the left indent. It
  lands with the `Hanging indents` Story (`ambre-roadmap.md` E5).
* **A block outside the page column shows no handles.** A table cell, a header, a footer and a
  note are measured against another width than the content column. The ruler hides its handles
  there.
* **The drag over a multi-block selection is unruled.** The handles show the caret's block, and a
  drag writes one `SetParagraphStyle` addressed to one block. Whether a selection spanning ten
  paragraphs indents ten paragraphs or one is undecided, and it is what an author expects to
  differ.
* **The ruler carries no tab stops and no margin handles.** It writes three of the nine paragraph
  properties. The page margins, which the same scale displays in every comparable editor, are
  `meta/page` and reach no gesture at all (`ambre-spec-prose-schema.md section 3`).
* **The scale carries no graduation.** A release rounds to whole points, and the page format is in
  millimetres. No document says what the scale is graduated in, or what a locale changes about it.
  The element draws the column and its handles, and no tick.
