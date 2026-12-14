# Shared chrome audit: Prose, Trame and Toile against the mockup

**Date:** 2026-12-01. **Mockup:** `research/mockups/shared-chrome.html` (frozen snapshot of
2026-11-21). **App:** branch `ccr-41109845-chrome-audit` at `b8ec4e9`, `trunk build --features
dev-login,chrome-gallery`, debug relay. **Command:** `just chrome-shots`.

This audit compares what each application draws with what the mockup draws, state by state. It
proposes roadmap stories that close each gap. It changes no application code. A gap counts only
where the mockup shows something the app draws differently or lacks. Where the mockup is silent,
the app is out of scope, and section 9 names the case in one line.

## 1. Method

`crates/ambre-belt/src/chrome_shots.rs` holds the harness, on the pattern of
`murmure_shots.rs`. One member, `Alice Martin`, signs in on the belt relay and seeds three
documents:

| Application | Seed |
| :--- | :--- |
| Prose | the letter of the mockup, imported as Markdown; the selection is `the workshop calendar` |
| Trame | the budget of the mockup, imported as CSV; the cursor is on B2, the selection is B2:D5 |
| Toile | a rectangle drawn by hand and selected, and the other shapes imported as SVG |

The app takes the viewport of the mockup frame, so no side of a pair is resized:

| Device | App viewport | Mockup capture |
| :--- | :--- | :--- |
| desktop | 1280 x 660 CSS pixels | the `#mock` frame, 1280 x 660, at a viewport of 1440 |
| phone | 370 x 726, mobile | the phone frame less its bezel of 10 and its system bar of 34 |

Both sides are captured at a device scale of 2. The app theme is set through the avatar menu; the
mockup theme through `data-theme`.

### 1.1 The states of the mockup

The control strip of the mockup offers the application, the screen and the selection. The frame
then offers the overlays below. The roles overlay is a reading aid, not a state of the product, so
no shot takes it.

| Device | State | What the mockup shows | Selection |
| :--- | :--- | :--- | :--- |
| desktop | `none` | the panel of the document | none |
| desktop | `selection` | the panel of the selection, the context bar | yes |
| desktop | `panel-closed` | the rail of the collapsed panel | none |
| desktop | `file` | the Ambre menu | none |
| desktop | `file-export` | the Ambre menu with its Export submenu open, added on 2026-12-01 | none |
| desktop | `account` | the avatar menu | none |
| desktop | `zoom` | the zoom menu of the status bar | none |
| desktop | `palette` | the command palette | none |
| desktop | `context` | the context menu, from Shift+F10 | yes |
| phone | `none` | the content, the insert button, the pinch chip | none |
| phone | `selection` | Prose: the text bar over the keyboard; Trame and Toile: the quick sheet | yes |
| phone | `file`, `account` | the two menus | none |
| phone | `file-export` | the Export submenu as a nested sheet, added on 2026-12-01 | none |
| phone | `doc-sheet` | the sheet of the document, from the properties icon | none |
| phone | `insert-sheet` | the insert sheet, from the insert button | none |
| phone | `format-sheet` | the sheet of the selection | yes |
| phone | `context` | Trame and Toile: the context menu as a bottom sheet, from a long press | yes |

Each state runs in the light and the dark theme: 106 pairs in all, as of the run of 2026-12-01 with `file-export`. A pair is
`target/chrome-shots/<app>-<device>-<state>-<theme>.pair.png`, the app on the left. Beside it lie
the app shot, the mockup render and a JSON file of measured boxes and fonts. An app shot named
`.app-closest-<state>.png` shows the closest state the app reaches, because no control reaches the
state of the mockup.

The pairs are 84 MB, so none is committed. `just chrome-shots` writes them again in about seven
minutes once the services run.

## 2. Text size: viewport or density

The question: the desktop text of the app looked smaller than the text of the Murmure mockup in
the Murmure pairs. Both causes hold, and the viewport is the larger one.

| Cause | Murmure pairs | Factor on the mockup text |
| :--- | :--- | :--- |
| viewport | the app shot is 1440 x 900; the mockup stage is 1320 x 700 | `side_by_side` scales the mockup to the taller image: 900 / 700 = 1.29 |
| density | the chrome of the app sets 13 px (`font_ui`); the mockups set 14 px | 14 / 13 = 1.08 |
| both | | 1.29 x 1.08 = 1.38 |

So a 14 px label of the mockup reads as about 18 px beside a 13 px label of the app. The chrome
shots remove the viewport cause: the app takes 1280 x 660, the size of the frame. The density
cause remains, measured on the desktop `none` state:

| Element | App | Mockup |
| :--- | :--- | :--- |
| body text of the chrome | 13 px, `system-ui` | 14 px, Noto Sans |
| header height | 44 px | 48 px |
| search field | 300 x 27 px | 300 x 34 px |
| Share button | 79 x 24 px | 85 x 32 px |
| avatar | 26 px | 28 px |
| status bar height | 26 px | 32 px |
| panel width | 300 px | 284 px |
| panel head height | 47 px | 61 px |
| creation bar height | 42 px | 48 px |

The 13 px is `font_ui` in `crates/ambre-canvas/tokens.ron:191`; the heights are
`crates/ambre-app/styles.css:15` (`--header-h`) and `:20` (`--status-h`). A fix of
`murmure_shots.rs` would take the viewport of the frame, as this harness does.

## 3. Findings shared by the three applications

### 3.1 Tokens and type

The light chrome tokens match the mockup, except `border_strong` (`#bdb3a4` against `#cfc7ba`),
which the token file darkens on purpose for contrast. The dark theme differs where it shows most.

| Token | App (`tokens.ron`) | Mockup | Seen in |
| :--- | :--- | :--- | :--- |
| dark `accent` | `#f2a93d` | `#ec8a3c` | Share, the mark, the selection: yellow in the app, orange in the mockup |
| dark `on_accent` | `#1b1b1d` | `#1d1206` | the label of Share |
| dark `border_strong` | `#5a5145` | `#453e35` | control borders |
| `success` (light, dark) | `#2b9d6a`, `#4ad295` | `#2f8f5b`, `#4fbf83` | the sync dot |
| canvas `selection` (light) | `#b06f0a` | `#b4530b` | the cell and shape selection |
| chrome font | `system-ui` (`styles.css:18`) | Noto Sans; JetBrains Mono for the formula bar and the chords | answered: out of scope, see below |
| chrome size | 13 px | 14 px | all chrome text |

The surface of every popover differs. The Ambre menu, the context menu and the palette lay on
`--surface-2` (`#efece6`) in the app (`styles.css:153`, `:3691`, `:5144`). The mockup lays each
`.pop` and the palette on `--surface` (`#ffffff`).

The stylesheet states that the chrome loads no web face (`styles.css:16`). The font gap is
answered: on 2026-12-01 the owner ruled that the chrome keeps `system-ui` and loads no web face.
Noto Sans and JetBrains Mono of the mockup are out of scope; a monospace text of the chrome takes
the system face. The 14 px size, the dark accent, the tokens and the popover surfaces stay in scope.

### 3.2 Header (desktop)

Pairs: `<app>-desktop-none-<theme>.pair.png`.

| Element | Mockup | App |
| :--- | :--- | :--- |
| mark | a gradient from `#f2a24a` to the accent, ring 2 px at 60 % white | a flat accent square (`styles.css:96`) |
| document name | an inline editable field (`contenteditable`) | a plain `span` (`crates/ambre-app/src/shell/app_root/root.rs:477`) |
| presence | a stack of peer avatars, 28 px, overlapping by 8 px, left of Share | none at all in the header |
| search field | 34 px tall, `Ctrl K` in a key cap | 27 px tall, `Ctrl+K` |
| Share | 32 px tall, padding 6 x 12 | 24 px tall |
| avatar | 28 px, initials of the account (`AL` for Alice) | 26 px, `AM` |
| height | 48 px | 44 px |

The seed had one member, so the absence of peers is partly the seed. The header has no slot for
them either way: no element of `.ambre-header` draws a peer.

### 3.3 Ambre menu and avatar menu

Pairs: `<app>-desktop-file-<theme>`, `<app>-desktop-file-export-<theme>`, `<app>-desktop-account-<theme>`, `<app>-phone-file-<theme>`, `<app>-phone-file-export-<theme>`,
`<app>-phone-account-<theme>`.

| Element | Mockup | App |
| :--- | :--- | :--- |
| Ambre menu items | Ambre home; New document with a submenu; Import... `Ctrl O`, one picker for every format; Export with a submenu, the state `file-export`; Print `Ctrl P`; Version history; Rename `F2`; Keyboard shortcuts `Ctrl /`; Help. The phone adds Search for a command | All documents; Search for a command; every import and export command of the application, one row each; Undo and Redo; Find and Replace in Trame and Toile; About Ambre (`app_root.rs:434` to `:461`) |
| Ambre menu size | 230 x 353 px, an icon per row | 220 x 685 px in Prose, two icons in the list |
| Export submenu | one row per format, the name and the extension, an ellipsis where an options dialog opens; on a phone a nested sheet | no submenu: each export is a row of the Ambre menu, so the `file-export` shot shows the plain menu |
| avatar menu | the name and the address; Settings `Ctrl ,`; Theme with its value; Sign out | the name; Dark theme; a language list; Toile adds three pointer choices (`app_root.rs:313`) |

### 3.4 Status bar and zoom menu

Pairs: `<app>-desktop-none-<theme>`, `<app>-desktop-zoom-<theme>`.

| Element | Mockup | App |
| :--- | :--- | :--- |
| Prose statistics | `312 words`, `1,840 characters`, `page 1 of 2` | `89 words`, `440 characters`, `528 with spaces`, `5 paragraphs`, `1 page` |
| Trame statistics | the sheet tabs, then `Sum EUR 18,960`, `Average EUR 1,580` | the tabs, then `Sum: 12580`, `Avg: 1048.33`, `Min`, `Max`, `Count` |
| Toile statistics | `1 item`, `x 240 . y 120 . 220 x 120` | `1 element` |
| view toggles | two labelled toggles: Ruler and Page breaks; Gridlines and Headers; Grid and Snap | none in Prose and Trame; one bare grid icon in Toile |
| zoom chip | `100%` and a chevron | `100 %`, no chevron |
| Toile layout | one line | the frame rate and the zoom wrap on two lines, and `Start presentation` stretches over the rest of the bar |
| zoom ladder | one ladder: 10, 25, 50, 67, 75, 90, 100, 110, 125, 150, 200, 400, 1000, cut to the range of the application | Prose 25 to 400 with 300 and without 67, 90, 110; Toile adds 600 and 800 (`crates/ambre-core/src/zoom.rs:103`) |
| zoom menu foot | Fit to window `Shift 1`; Zoom to selection `Shift 2` over a selection; a note on the ladder | none |
| Toile zoom menu place | above the chip, at the right edge | at the left of the bar, where the wrapped chip sits |

The frame rate shows because the build is a debug one; `CHROME-238` to `CHROME-245` already rule it
out of a release.

### 3.5 Command palette

Pairs: `<app>-desktop-palette-<theme>`.

| Element | Mockup | App |
| :--- | :--- | :--- |
| query | placeholder `Search for a command or a setting...` | an empty field (`crates/ambre-chrome/src/palette.rs:240`) |
| row | an icon, the name, the chord, then the home as a coloured tag (`CONTEXT MENU`, `FILE`) | the name, the home in plain grey, then the chord; no icon |
| foot | `Up Down navigate`, `Enter run`, `Esc close`, and a note on the tag | none |
| surface | white, 560 px | `--surface-2`, 560 px |

### 3.6 Context menu

Pairs: `<app>-desktop-context-<theme>`, trame-phone-context-<theme>, toile-phone-context-<theme>.

| Element | Mockup | App |
| :--- | :--- | :--- |
| row | an icon, the name, the chord | Prose: the name alone; Trame and Toile: an icon and the name, no chord |
| width | 252 px | 184 px in Prose |
| foot | `After the clipboard, each row is also in the context panel.` | none |
| place on desktop | beside the selection | Prose: under the caret. Trame and Toile: at the top left of the window, over the header |
| Prose rows | Cut, Copy, Paste; Bold, Italic, Link; Comment, Clear formatting | Cut, Copy, Paste, Paste as plain text; Bold, Italic, Underline, Strikethrough, Clear formatting |
| Trame rows | the clipboard; insert a row above and below, a column left, delete the row and the column; Sort A to Z, Sort Z to A, Filter the column, Merge cells | the clipboard; six insert and delete rows; four sorts, Sort range..., Filter by column; Merge and Unmerge; three freeze rows |
| Toile rows | the clipboard; Duplicate, Delete; Bring to front, Send to back, Group, Lock | the clipboard; Duplicate, Delete; five reactions; four order rows; Lock |
| phone | a bottom sheet with a grab bar, the title and count of the selection and a close button | a full-height list with no title and no close |

### 3.7 Context panel frame

Pairs: `<app>-desktop-none-<theme>`, `<app>-desktop-panel-closed-<theme>`.

| Element | Mockup | App |
| :--- | :--- | :--- |
| width | 284 px | 300 px (`styles.css:26`) |
| head | the title, the count under it, one collapse button | the title, the count, a dock-left button and a collapse button (`crates/ambre-chrome/src/context_panel.rs:467`) |
| section head | an uppercase label, 11 px, no icon | an icon and an uppercase label, 34 px tall (`context_panel.rs:505`) |
| rail | 46 px: show the panel, Formatting `Aa`, Arrange | 44 px: show the panel and one icon per section (four in Prose, six in Trame) |

### 3.8 Creation bar

Pairs: `<app>-desktop-none-<theme>`.

| Element | Mockup | App |
| :--- | :--- | :--- |
| current mode | the default mode on the accent (Write text, Select) | no mode marked in Prose and Trame; Select on the soft accent in Toile |
| size | buttons of 36 px, bar 48 px, radius 11 px | bar 42 px, radius 8 px (`styles.css:408`) |
| Trame modes | Insert a function, Insert a chart, Insert a picture, Add a comment | Insert a function alone |
| Toile modes | Select, Hand, Rectangle, Ellipse, Arrow, Pencil, Text, Note, Insert a picture | twelve, in another order: a connector, a shape menu, a line, a pen, a sticky note, text, comment, a pointer, Hand, then a web page and a page |

### 3.9 Phone

Pairs: `<app>-phone-<state>-<theme>`.

| Element | Mockup | App |
| :--- | :--- | :--- |
| header | the mark and a chevron, the name, a document properties icon when nothing is selected, the avatar | the mark and a chevron, the name, the sync dot, a search icon, a Share icon, the avatar |
| nothing selected | the content alone, an insert button at the bottom right and a `100% . pinch to zoom` chip | the panel of the document open as a sheet over half the screen, the creation bar over it |
| insert | the insert button opens an `Insert` sheet: a grid of labelled tiles | the creation bar, over the panel sheet |
| document sheet | opens from the properties icon: a grab bar, the title, a close button | always open; the head keeps the two desktop buttons |
| cell or shape selected | a quick sheet: the title and count, `Show all`, a row of labelled quick actions | the panel sheet of the selection |
| Trame sheet tabs | a bar of tabs at the bottom with the zoom | under the panel sheet |

## 4. Prose

Pairs: prose-desktop-none-light, prose-desktop-selection-light, and their dark twins.

| Element | Mockup | App |
| :--- | :--- | :--- |
| page | 500 px wide, cream, Noto Serif 14.5 px, line height 1.7, 12 px between paragraphs | about 580 px wide at 100 %, a sans face, no space between paragraphs |
| heading | `Meeting of 12 December` in Noto Sans 21 px | bold at the size of the body: the imported level-2 heading does not grow |
| margins | a dashed rectangle while the ruler shows | a ruler bar above the page |
| dark theme | the page stays cream, `#fbf8f2` | the page is a brighter white than the mockup |
| context bar | Bold on, Italic, Underline, Link, a separator, `Heading` with a chevron, Comment; centred above the selection | Bold, Italic, Underline, Link, `Body` with a chevron; at the left above the line before the selection |
| panel, nothing selected | Page: Format `A4 . 21 x 29.7 cm`, Orientation as two labelled chips. Margins: four fields in cm and a note. Default styles: `Noto Serif 14.5`, `Noto Sans 600` | Page: Paper `A4`, Orientation as two icons, Margins as a preset list. Default styles: `Inter`, `Body font`. Review: Suggest changes |
| panel, selection | Text: Font, Size and a style list, Style as three chips, Colour as four swatches. Paragraph: Alignment as three labelled chips, Line spacing, Indents in cm. Paragraph style: Body, Heading 1, Heading 2, Quote, List. Actions: Link, Comment, Clear formatting with chords | Text: Font, Size, Style as five buttons, Colour, Highlight, Script, Clear. Paragraph: Alignment as four icons, Line spacing, two steppers in mm, Indent, List |
| phone, selection | a text bar over the keyboard: Bold, Italic, Underline, Link, List, then `Aa` and a hide-keyboard key; the system menu above the text; a note | the panel sheet of the selection; no bar |
| phone page | 330 px, fit to the width, no ruler | the page runs past the right edge, with the ruler |

## 5. Trame

Pairs: trame-desktop-none-light, trame-desktop-selection-light, and their dark twins.

| Element | Mockup | App |
| :--- | :--- | :--- |
| formula bar | 32 px: the name box, 78 px, then an italic `fx`, then the content, in JetBrains Mono 12.5 px; the face is out of scope (section 3.1) | 28 px: the name box, then the content, in the chrome face |
| grid | columns of 92 px, rows of 26 px, row headers of 40 px | columns of 80 px, rows of 20 px, row headers of 50 px |
| range bar | Bold, Fill, `Format` with a chevron, a separator, Merge, Sort; centred above the range | Bold, Fill, `General` with a chevron, Merge, two sorts; at the left, over the column headers |
| panel, cursor on one cell | `Sheet "Expenses"`, `nothing selected`. Sheet: Name, Tab colour. Freeze: Rows, Columns. Workbook: Locale, Calculation | `B2`, `1 cell`. Sheet: Name, Freeze. Cells: the cell controls |
| panel, range | `Cells`, `B2:D5 . 12 cells`. Number: Format, Decimals. Cell: Font, Style, Fill swatches, Borders, Alignment. Rows and columns, Sort and filter, Actions: plain rows with an icon and a chord | `B2:D5`, `12 cells`. Cells: Number, Decimals, Font, Font size, Style, Colours, Horizontal, Vertical, Borders, Merge. Rows and columns: outlined buttons |
| phone | the tab bar with the zoom at the bottom; a long press opens the context sheet | the panel sheet covers the tab bar |

## 6. Toile

Pairs: toile-desktop-none-light, toile-desktop-selection-light, and their dark twins.

| Element | Mockup | App |
| :--- | :--- | :--- |
| zoom at open | 75 % | 100 % |
| panel, nothing selected | `Board`, `nothing selected`. Board: Background as three swatches, Grid `Dots . 22 px`, Snap `On`. Frames: one row per frame with its count | `Document`, `nothing selected`. Board: Select all, Comments, Order the deck as buttons, Grid as a magnet icon, Background as a list. Frames: `No frames` |
| panel, selection | `Rectangle`, the label in quotes. Position: X, Y, W, H in four columns, then Rotation. Appearance: Fill swatches, Stroke width and style, Corners. Text: Font, Alignment. Arrange: plain rows with chords | `Selection`, `1 element`. Position: five stepper rows. Shape: ten fill swatches, ten stroke swatches, Width, Opacity, Link. Text |
| position values | 240, 120, relative to the board corner | -278, -155, relative to the board centre |
| selection bar | Fill, Stroke, Text, a separator, Duplicate, Bring to front, Lock, Delete | Fill, Text colour, Duplicate, Delete, Lock |

## 7. Conflicts between the two mockups

research/mockups/murmure-calls.html draws the chrome of Prose in its `bubble` and `present`
states. Where it differs from `shared-chrome.html`, the conflict stays open for the owner.

| Element | `shared-chrome.html` | murmure-calls.html |
| :--- | :--- | :--- |
| logo | `Ambre` and a chevron | `Ambre . Prose`, the name of the application in grey, no chevron |
| search | `Search for a command`, 300 px | `Search or go to...`, 340 px |
| header right | peers, Share, the avatar | the avatar, and one peer in Prose; no Share |
| own avatar | `AL`, `#c9a227` | `MI`, `#8a4fd1` |
| status bar | 32 px: the statistics, the view toggles, the zoom chip | 30 px: `Page 1 of 3`, `412 words`, `100 %` |
| context panel | 284 px; head on two lines: the title, then the count | 300 px; head on one line, 44 px: `Text` and `selection: 1 sentence` at the right |
| panel sections | Text, Paragraph, Paragraph style, Actions | Style, Paragraph, Comment |
| page | 500 px, cream `#fffdf9`, no border, 14.5 px | 640 px, the surface colour, a 1 px border and a radius of 4 px, 15.5 px |
| creation bar | at the bottom of the content | not drawn |
| tokens | the shared values, plus `--sel` and the role colours | the same shared values, plus `--ok-soft`, `--danger`, `--mention`, `--stage`, `--shadow-float` |

The shared token values are identical in both files: no colour conflicts.

**Resolution.** The owner ruled on 2026-12-01:

| Region | Authoritative mockup |
| :--- | :--- |
| the views of Murmure, among them the call bubble and the follow banner it draws over another application | murmure-calls.html |
| the shared chrome of Prose, Trame and Toile: the logo, the search, the header right, the status bar, the panel, the page, the creation bar | `shared-chrome.html` |

Every row of section 10 takes its shared chrome from `shared-chrome.html`, so no proposed row
contradicts the resolution.

## 8. Verdict on the three open MVP rows

| Row | Verdict | Evidence |
| :--- | :--- | :--- |
| The context panel, bar and menu | partly done | Every row its done clause names reads `verified` except `CHROME-168`, `CHROME-212` and `CHROME-213`, which read `unimplemented`. The shots agree: on a phone the panel sheet covers the content and replaces no keyboard, and the Prose bar is no bar over the keyboard. Trame's docked toolbar has left. `ACTION_COMMANDS` still lists the comment (`crates/ambre-prose/src/view/panel.rs:202`); the mockup draws Comment in the Actions section, so keeping it matches the mockup |
| Panel states with and without a selection | done; ticked on this branch | `CHROME-246` to `CHROME-253` and `TRAME-FEAT-027` read `verified`. The shots show the Trame sections change with the shape of the selection, a range bar over B2:D5, and the Toile position, frames section and swatches. The content still differs from the mockup; section 10 proposes stories for that |
| A font the panel names reaches the text | not started | No row states the map, the load or the layout after the load. No face of the map (Gelasio, Carlito, Caladea, Liberation) is in the tree. The Prose panel names `Inter` while the canvas draws its sans |

## 9. Not covered by the mockup

* The tooltips: the mockup draws them on hover, and no shot hovers.
* The Prose Review section and the Suggest changes mode.
* The comments panel, find and replace, and the sort dialog.
* The Toile presentation mode, the deck and its `Order the deck` button.
* The home list and the sign-in screen.
* The share dialog.

## 10. Proposed stories

Each story covers one region of the mockup and fits one session. Each one is a row of
`specs/ambre-roadmap.md` section 3, under `Foundations: platform and architecture` for the shared
regions and under its application otherwise.

| Story | Region | Main files |
| :--- | :--- | :--- |
| The tokens and type of the chrome mockup | 3.1 | `tokens.ron`, generated `theme.css`, `styles.css` `:root` and popover surfaces |
| The header of the chrome mockup | 3.2, header of 3.9 | `crates/ambre-chrome/src/header.rs`, the header of `app_root.rs`, `shell/header.rs` |
| The Ambre and avatar menus of the chrome mockup | 3.3 | the menus of `app_root.rs`, `crates/ambre-chrome/src/menu.rs` |
| The status bar and zoom menu of the chrome mockup | 3.4 | `crates/ambre-chrome/src/status.rs`, `crates/ambre-core/src/zoom.rs`, `shell/prose_status.rs`, the status of Trame and Toile |
| The command palette of the chrome mockup | 3.5 | `crates/ambre-chrome/src/palette.rs` |
| The context menu of the chrome mockup | 3.6 | `crates/ambre-chrome/src/context_menu.rs`, the menu lists of the three applications |
| The context panel frame of the chrome mockup | 3.7 | `crates/ambre-chrome/src/context_panel.rs` |
| The creation bar of the chrome mockup | 3.8 | `crates/ambre-chrome/src/creation.rs`, the modes of Trame and Toile |
| The phone sheets of the chrome mockup | 3.9 | `shell/panel.rs`, the phone rules of `styles.css` |
| The Prose page, bar and panel of the chrome mockup | 4, desktop | `crates/ambre-prose/src/view/panel.rs`, the bar and the page of Prose |
| The Prose phone text bar of the chrome mockup | 4, phone | the phone view of Prose |
| The Trame formula bar, grid, bar and panel of the chrome mockup | 5 | `crates/ambre-trame`: the formula bar, the grid metrics, the range bar, the panel |
| The Toile board, bar and panel of the chrome mockup | 6 | `crates/ambre-toile`: the panel, the selection bar, the open zoom |

### 10.1 Parallel groups

Every story touches `crates/ambre-app/styles.css`, each in its own rule blocks. The groups below
avoid every shared Rust file; two stories of one group meet in that sheet alone.

| Group | Stories | Order |
| :--- | :--- | :--- |
| A | The tokens and type of the chrome mockup | first, alone: every pair after it reads its type and colours |
| B | The header; The status bar and zoom menu; The command palette; The context panel frame | in parallel, after A |
| C | The Ambre and avatar menus (shares `app_root.rs` with the header); The context menu; The creation bar | in parallel, after B |
| D | The Prose page, bar and panel; The Trame formula bar, grid, bar and panel; The Toile board, bar and panel | in parallel, after the context panel frame |
| E | The phone sheets, then The Prose phone text bar | in order, after the context panel frame |

C and D can overlap: the context menu and the creation bar touch the lists and modes of each
application, not its panel or its bar.

### 10.2 Rulings of 2026-12-01

The owner's standing rule is that the app does not depart from the mockups. The rows carry each
ruling below.

| Point | Ruling | Row |
| :--- | :--- | :--- |
| the Prose page face | Noto Serif in a Latin subset, regular, bold and italic. The faces are served at `/fonts/` and fetched on the first open of a Prose page, outside Main. The weight is about 600 KB raw, by analogy with `NotoSans-Regular.ttf` at 201,644 bytes; the story measures it | The Prose page, bar and panel |
| the Ambre menu | the nine file rows of the mockup | The Ambre and avatar menus |
| the panel head | the collapse button alone | The context panel frame |
| the status bar statistics | only those the mockup draws | The status bar and zoom menu |
| the zoom ladder | the ladder of the mockup; 300, 600 and 800 leave | The status bar and zoom menu |
| import and export | one `Import...` picker for every format; Export as a submenu of formats, each with its extension, added to the mockup as `file-export`; the formats the mockup omits stay as rows | The Ambre and avatar menus |

## 11. Limits of the seed

* The documents stay `Untitled`. The header has no field to name a document, and a rename through
  the home list did not land in a probe of the harness.
* The seed signs one member in, so no peer shows in any header.
* The Toile importer places the SVG labels outside their shapes, in white, and the label of the
  drawn rectangle is not typed. The shapes themselves stand where the mockup puts them at 75 %.
* The Prose selection holds the three words `the workshop calendar`, as the mockup highlights
  them. The mockup labels its selection `4 words`; the app counts `3 words`.
* A headless phone raises no system keyboard and no system menu, so the Prose phone pairs show
  neither on the app side.

## 12. The most telling pairs

| Pair | What it shows |
| :--- | :--- |
| target/chrome-shots/prose-desktop-selection-light.pair.png | the page, the bar and the panel of a selection |
| target/chrome-shots/prose-desktop-file-light.pair.png | the Ambre menu: a list of every command against nine file rows |
| target/chrome-shots/trame-desktop-context-light.pair.png | the context menu at the top left, over the header |
| target/chrome-shots/toile-desktop-none-light.pair.png | the board panel, the status bar wrapped, the twelve modes |
| target/chrome-shots/prose-phone-none-light.pair.png | the phone with the panel sheet always open |
| target/chrome-shots/prose-desktop-none-dark.pair.png | the dark accent, the dark page |
