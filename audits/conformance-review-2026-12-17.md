# Conformance review: the MVP interface against its four mockups

**Date:** 2026-12-17. **App:** the branch `ccr-41109845-w42-conformance`, started from
`ccr-41109845-p8922d` at `b6e8ae1`. **Mockups:** `research/mockups/shared-chrome.html` (Prose,
Trame, Toile), research/mockups/murmure-calls.html, `research/mockups/launcher.html` and
`research/mockups/signin.html`. **Story:** `A last conformance review closes the MVP interface`.

This review reads the app whole, once every other interface story of the MVP is ticked. It lists
each gap left between a fresh app shot and the render of the same state of its mockup, and its
outcome: fixed under a row, or put to the owner.

## 1. How the shots were taken

| Set | Recipe | Where the pairs land | States |
| :--- | :--- | :--- | :--- |
| Prose, Trame, Toile | `just chrome-shots` | `target/chrome-shots/<app>-<device>-<state>-<theme>.pair.png` | 54 states, 2 themes: 108 pairs |
| Murmure | `just murmure-shots` | `target/murmure-shots/` | every state, device and theme the recipe writes |
| Home and sign-in | a one-off Playwright run, section 1.1 | `target/entry-shots/<mockup>-<device>-<state>-<theme>-{app,mock}.png` | 11 home states and 18 sign-in states, per device and theme |

The desktop frame is 1280 by 660 pixels and the phone screen 370 by 726, on both sides of a pair.
The shots run Chrome with `--lang=en-US`, so a length in Prose reads inches (section 2.4).

### 1.1 The home and the sign-in

No recipe shoots the home or the sign-in. A Playwright script served the debug build of
`just chrome-shots` through the belt relay and its stand-in provider, then drove each state: the
sign-in face, a refused return, an unreachable relay, the setup faces, the recovery words, the home
of a new account and its menus. The mockup side is the render of `?state=&dev=&theme=` in each
file. Each theme boots in its own browser context, because the page reads the system theme at
boot alone (`UI-THREAD-065`).

The run reaches no session that ended, no kept session renewing, no shared document and no space.
A state it cannot reach keeps its mockup render and no app shot; section 5 names them.

## 2. Gaps fixed under a row

| # | Gap | Pairs | Outcome |
| :--- | :--- | :--- | :--- |
| 1 | The zoom menu stops at 430 px and scrolls: Fit to window and the note of the range fall under the fold. The mockup gives the menu the room of the canvas. | prose-desktop-zoom, trame-desktop-zoom, toile-desktop-zoom | fixed under `CHROME-625` |
| 2 | On a desktop, the two fields of the word check touch, and the second runs past the edge of the face. | signin-desktop-words-check | fixed under `CHROME-626` |
| 3 | The step line of the setup reads its count in the dim ink of the line; the mockup sets `Step 1 of 2.` in bold. | signin-desktop-setup, signin-desktop-words, signin-phone-setup | fixed under `CHROME-627` |
| 4 | On a phone, the sheet the properties button opens heads its title with the line of a selection sheet: `nothing in focus`, `sheet "Expenses"`, `nothing selected`. The mockup heads it with the title alone. | prose-phone-doc-sheet, trame-phone-doc-sheet, toile-phone-doc-sheet | fixed under `CHROME-628` |
| 5 | The text mode of the Prose creation bar reads `Insert text`; the mockup reads `Write text`. | prose-phone-insert-sheet, prose-desktop-palette | fixed under `PROSE-UI-393` |
| 6 | A plain field of the board panel reads `2px`, `10px` and `100%`, its unit glued to its number; the mockup reads `2 px`, `10 px` and `100 %`. | toile-desktop-selection, toile-phone-format-sheet | fixed under `TOILE-UI-461` |
| 7 | The palette rows Zoom in, Zoom out and Zoom to 100% show no chord; the mockup shows `Ctrl+=`, `Ctrl+-` and `Ctrl+0`, the chords that zoom the board (`ZOOM-004`). | toile-desktop-palette | fixed under `TOILE-UI-462` |

## 3. Gaps ruled by the owner

Each gap below set the mockup against a row, or asked a product choice. The review decided none.
The owner ruled each one on 2026-12-17, as the reviewer recommended.

| # | Gap | Pairs | Recommendation | Outcome |
| :--- | :--- | :--- | :--- | :--- |
| 8 | The mockup band reads `5 items` while its Frames section counts 5 and 9 items, against `TOILE-UI-107`. The app reads `23 items`: 5 drawn items, 2 frames, 14 notes, and 2 labels the seed draws as texts of their own. | toile-desktop-none, toile-desktop-panel-closed | the mockup reads `21 items`; the seed types each label into its shape | ruled by the owner on 2026-12-17: the seed types each label into its shape under `CHROME-630`, and the band reads `20 items`: a connector joins two items and counts as none, so the mockup reads `20 items` and not the `21` first asked |
| 9 | The mockup page draws a line height of 1.7 while its panel reads 1.5, and 14 px under the heading. The app draws 1.5 and nothing under the heading. Both are stored defaults of a new document. | prose-desktop-none, prose-desktop-selection | keep 1.5; a heading takes 10.5 points after it | ruled by the owner on 2026-12-17: the mockup page draws 1.5; a heading of a new document takes 10.5 points after it, under `PROSE-UI-394` |
| 10 | The mockup labels its phone page `100%` and draws the text at about 70 percent of 11 points; the app draws a true 100 percent flow (`PROSE-UI-356`). | prose-phone-none | keep the app; the mockup draws its phone page at true size | ruled by the owner on 2026-12-17: the mockup draws its phone page at true size |
| 11 | The mockup grid draws 12.5 px text under a panel that reads `Noto Sans 11`; the app draws 11 points. | trame-desktop-none | keep the app; the mockup grid takes 11 points | ruled by the owner on 2026-12-17: the mockup grid draws 11 points |
| 12 | On a paragraph in Body, the mockup floating bar reads `Heading`; the app bar names the style the paragraph holds. | prose-desktop-selection | keep the app; the mockup bar reads Body | ruled by the owner on 2026-12-17: the mockup bar reads Body |
| 13 | The mockup palette opens with one `Export...` row after Import; the app lists each export further down, and `PROSE-UI-366` names no Export row. | prose-desktop-palette | add an `Export...` row that opens the submenu | ruled by the owner on 2026-12-17: an `Export...` row opens the Export submenu, under `CHROME-629`; `PROSE-UI-366` names it in the order of the palette |
| 14 | Under en-US, Prose indents and the ruler read inches (`PROSE-UI-293`, `PROSE-UI-375`), margins centimetres; the mockup reads centimetres. | prose-desktop-selection, prose-desktop-ruler | keep the rows | ruled by the owner on 2026-12-17: by spec, no change |
| 15 | The mockup lists Start presentation after Print; `TOILE-UI-436` puts it after Rename, under a rule. | toile-desktop-file, toile-phone-file | follow the mockup and amend `TOILE-UI-436` | ruled by the owner on 2026-12-17: Start presentation follows Print; `TOILE-UI-436` reads so |
| 16 | While the member follows a presenter, the mockup frames the followed view in the mention ink; the app draws the banner alone. Present is not built (`MURMURE-705`). | present-desktop | a row bound to the `Present a document in a call` Story | ruled by the owner on 2026-12-17: `MURMURE-875`, unimplemented, bound to the `Present a document in a call` Story |
| 17 | The mockup heads the user's own reply in a thread `You`; the app heads it with the name of the user. | channel-desktop | keep the name; the mockup writes it | ruled by the owner on 2026-12-17: the mockup heads the reply with the name of the user |

## 4. Differences that are no gap of the app

| Difference | Pairs | Why |
| :--- | :--- | :--- |
| The avatars of Bruno, Chloe and the user take other colours | every header | the colour derives from the identity (`PROFILE-010`); the mockup picks its own |
| The status bar shows a frame rate | every desktop pair | a development build shows it (`CHROME-238`); the shots run one |
| `Version history` reads as unavailable | `*-desktop-file`, `*-phone-file` | the history is not built; the row stands greyed until its story |
| The Trame creation bar offers a function alone | trame-desktop-none, trame-phone-insert-sheet | scheduled: `Trame's creation bar offers a chart, a picture and a comment` (`ambre-roadmap.md` V1) |
| `Insert a picture` shows no `/image` | prose-desktop-palette | scheduled with the slash menu items (`PROSE-UI-195`) |
| The letter lacks the link `the room booking` and the grey closing line | prose-* | the seed writes neither; the app holds both |
| The account reads `Alice Martin@dev.local` | `*-account` | the stand-in provider derives the address from the name |
| The words dialog rises over the real home | signin-*-words* | the mockup draws a placeholder home under the dialog |

## 5. The Murmure leads

The desktop follow banner had never been set beside its mockup. The pair present-desktop shows
the banner of the app as the mockup draws it: the face of the presenter, `You are following Ines`,
`presenting` and `Stop following`, in the mention ink (`MURMURE-797`, `MURMURE-852`). The frame
round the followed view is the one difference, gap 16.

The run of `just murmure-shots` stopped on a timeout after the `present` pairs, while a member
waited for `#design`. Every state of research/mockups/murmure-calls.html but the share stop had
written its pairs by then.

The other Murmure differences come from the seed, not the app: the channel topic and the pins of
the header, the categories of the sidebar, the hours of the messages and the face of Tom in a
filled call.

## 6. States the shots did not reach

| Mockup | States | Why |
| :--- | :--- | :--- |
| `signin.html` | `leaving`, `expired`, `unlock-busy` at rest, `offline` with a kept session | the stand-in provider has no page to leave for and no session to end; a signed-out page with the relay out of reach shows the provider control, which `CHROME-562` does not bind |
| `launcher.html` | `murmure`, `shared` with rows, `leave` of a shared document, `offline`, `loading` | the one-off run seeds no space and no peer; the gallery build has no hook for a slow listing |
