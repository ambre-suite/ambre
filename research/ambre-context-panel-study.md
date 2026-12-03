# AMBRE -- CONTEXT PANEL: WHICH COMMANDS, IN WHICH ORDER, FOLDED OR OPEN

**Type:** Working note (UX study of the context panel of Prose, Trame and Toile)
**Date:** 2026-12-03. **Code read:** the branch `ccr-41109845-p8922d` on that day.
**Mockup proposal:** `research/mockups/shared-chrome-panels-proposal.html`, drawn from section 4.

> A working note, and not a specification. It declares no contract row and changes no spec. Two
> sources set the panel today: `research/mockups/shared-chrome.html` and the verified rows of
> `specs/1-Foundations/ambre-spec-shell.md` and of the Prose feature documents. Neither rests on a
> study. The audit `specs/audits/mockup-comparison-2026-12-02.md` (section 9, rulings 14 and 18,
> now withdrawn) records where the two disagree. The owner decides from this note; the rows follow.

## 1. METHOD

Each command of each panel gets four ratings. The ratings are estimated: Ambre has no usage data,
and section 3 gives the only public figures found.

| Criterion | Values | How it is set |
| :--- | :--- | :--- |
| Frequency (F) | high, medium, low | estimated from the task the application serves, and from what section 3 shows other products put forward |
| Importance when needed (I) | high, medium, low | the cost of not finding the command at the moment it is needed. Suggest changes is rare and high: a missed switch writes edits straight into a shared document |
| Other reach (R) | the surfaces that already run it | a well-known chord, the context bar, the context menu, a slash command, the status bar. The command palette reaches every command, so it never counts |
| Applies (A) | always, or the selection kinds it applies to | read from the code of each panel |

Five rules turn the ratings into a place:

1. **Visible = F x I, discounted by R.** With high = 3, medium = 2 and low = 1, a score of 6 or 9
   opens a section near the top. A score of 3 or 4 opens lower down. A score of 2 or less folds.
   Each well-known chord or bar that reaches the command takes one step off.
2. **The panel stays the one home.** A command of the context bar or of the context menu stays a
   control of the panel (`CHROME-150`, `CHROME-208`, `CHROME-209`). So "leave the panel" means
   "fold it", unless the owner relaxes those rows.
3. **Stable positions.** A section keeps its place whatever the selection. A section of fixed height
   comes before a section whose length varies, such as a list of frames.
4. **Progressive disclosure.** A section the user seldom opens folds to its head. A head costs one
   line, so the commands stay one click away and in view.
5. **The fold state of a section is a setting of the user.** Once the user opens or folds a section,
   it stays so in every document and on every device. Today the panel keeps the folded sections
   in memory alone, for the session (`crates/ambre-chrome/src/context_panel.rs`). Only the fold of
   the whole panel is an account setting (`SETTINGS-026`).

## 2. WHAT THE PANEL SHOWS TODAY

Read from the code on 2026-12-03. "Folded" is the state on the first showing (`CHROME-235`).

| App | Selection | Sections today, in order | Folded first |
| :--- | :--- | :--- | :--- |
| Prose | nothing | Page, Margins, Default styles, Review | none |
| Prose | text | Text, Paragraph, Paragraph style, Actions, Suggestion (caret in a suggestion), Review | none |
| Trame | lone cell | Sheet, Freeze, Cells, Print | Cells, Print |
| Trame | range | Number, Cell, Rows and columns, Sort and filter, Actions, Print | Print |
| Toile | nothing | Board, Frames | none |
| Toile | one shape | Position, Appearance, Text, Arrange | none |
| Toile | several shapes | Appearance, Text, Arrange | none |
| Toile | arrow | Connector | none |

The mockup draws the same orders, without Review, Suggestion, Cells and Print. It folds nothing.

## 3. REFERENCE PRODUCTS

The help pages below could not be fetched from this session: the network blocks their hosts. Each
claim was checked on 2026-12-03 against the search excerpts of the page named.

| Product | What it puts forward | Why | Source |
| :--- | :--- | :--- | :--- |
| Microsoft Word, Excel (ribbon, Home tab) | clipboard, font, paragraph, styles; in Excel also number format, alignment with Merge, cells | usage data of Office 2003. In Word 2003, the top five commands made about 32 % of all command use, and Paste alone over 11 %. A blog of 2008 that republished the list names them: Paste, Save, Copy, Undo, Bold. Harris also names features of low usage and high value as a use of the data | Jensen Harris, "No Distaste for Paste (Why the UI, Part 7)" and "Grading On the Curve (Why the UI, Part 8)", <https://learn.microsoft.com/en-us/archive/blogs/jensenh/no-distaste-for-paste-why-the-ui-part-7>, <https://learn.microsoft.com/en-us/archive/blogs/jensenh/grading-on-the-curve-why-the-ui-part-8>; the republished list, <https://blog.granneman.com/2008/02/21/the-most-popular-commands-in-word> |
| Google Docs, Sheets | one toolbar of frequent formatting, the menus for the rest; a side panel only for one task, such as conditional formatting or version history | the toolbar holds frequency, the panel holds a task that needs room | "Use conditional formatting rules in Google Sheets", <https://support.google.com/docs/answer/78413>; "Switch from Microsoft Word to Google Docs", <https://support.google.com/docs/answer/9310150> |
| Apple Pages, Numbers (Format sidebar) | the controls of what is selected, in tabs per object kind: Text, then Style, then Layout or Arrange | the closest analogue to the context panel: one sidebar, its content picked by the selection | "Change how text looks in Pages on Mac, iPhone, or iPad", <https://support.apple.com/HT212947> |
| Figma (right panel) | alignment, position and size first, then layout, then text, fill, stroke, effects, export | a design tool: the geometry of a layer is its first property | the Figma help article on the properties of the right sidebar, <https://help.figma.com/hc/en-us/articles/360039832014> |
| Miro, FigJam (floating context toolbar) | colour, text format, shape kind and lock in a toolbar over the selection; geometry by direct drag | a whiteboard: the hand moves the object, the bar styles it | the Miro help article on toolbars, <https://help.miro.com/hc/articles/360017730553>; the FigJam help article on sticky notes, <https://help.figma.com/hc/en-us/articles/1500004414382> |

Three lessons follow. Word and Excel put style and cell format first, by measured frequency. Pages
groups by object kind, as Ambre already does. Figma puts geometry first, which fits a design tool
and not Toile: the README states "A Miro, not a Figma".

## 4. PER APPLICATION

Abbreviations of the R column: K a well-known chord, B the context bar, M the context menu, S a
slash command, T the status bar. "Today" is the code; "Mockup" is `shared-chrome.html`.

### 4.1 Prose

| Command | Today | Mockup | F | I | R | A | Score | Placement |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| Suggest changes (mode) | Review, last | absent | low | high | K, chip of the status | always | 3 | leaves the panel: the chip of the status bar (ruling of 2026-12-03) |
| Accept, reject a suggestion | Suggestion section | absent | medium | high | M (palette) | caret in a suggestion | 6 | Suggestion, first, only while the caret is in a suggestion |
| Paragraph style: Body, Heading 1, Heading 2, Quote | Paragraph style | yes | high | high | B, S | text | 9 | first section of text |
| Bold, italic, underline | Text, style row | yes | high | high | K, B, M | text | 9, minus 3 | stays: one icon each |
| Strikethrough, inline code | Text, style row | absent | low | low | K | text | 1 | stays: icons cost no row |
| Font, size | Text | yes | medium | medium | none | text | 4 | open |
| Superscript, subscript | list beside the size | absent | low | medium | K | text | 2 | stays in the size row |
| Colour, highlight | Text | colour alone | medium | medium | none | text | 4 | open |
| Alignment (4) | Paragraph | 3 chips | medium | medium | K | text | 4, minus 1 | open |
| Line spacing | Paragraph | yes | low | medium | none | text | 2 | open: one row, same section |
| Lists: bulleted, numbered, checklist | one "List" chip | one chip | high | medium | S, B on a phone | text | 6 | **missing**: a Lists row in Paragraph |
| Indents, indent steps | Paragraph | indents alone | low | low | K (Tab) | text | 1 | open, last rows of Paragraph |
| Link | Actions | yes | medium | medium | K, B, M | text | 4, minus 3 | Actions, folded |
| Comment | Actions | yes | medium | high | K, B, M | text | 6, minus 3 | Actions, folded |
| Clear formatting | Actions | yes | low | medium | K, M | text | 2, minus 2 | Actions, folded |
| Page format, orientation | Page | yes | low | medium | none | nothing | 2 | open: nothing competes |
| Margins | Margins | yes | low | medium | none | nothing | 2 | joins Page |
| Default fonts | Default styles | yes | low | high | none | nothing | 3 | open |

Proposed order:

| Selection | Section | Fold | Reason |
| :--- | :--- | :--- | :--- |
| caret in a suggestion | Suggestion | open | accept and reject, first. The section shows only while the caret is in a suggestion |
| text | Paragraph style | open | the most frequent change of structure; Word and Docs put the style list near the start |
| text | Text | open | font, size, the five marks, colour, highlight |
| text | Paragraph | open | alignment, line spacing, the new Lists row, indents and steps |
| text | Actions | folded | link, comment and clear formatting each have a chord and a bar or menu entry |
| nothing | Page | open | format, orientation and the four margins: one object, one section |
| nothing | Default styles | open | body and heading fonts; low frequency, but the panel holds nothing else |

Departures: Review leaves the panel. Suggestion moves first and shows only while the caret is in a
suggestion. Paragraph style moves before Text. Margins merges into Page. The "List" chip leaves the style chips for a Lists row. Actions folds.

**Ruling of the owner, 2026-12-03.** The Editing or Suggesting mode applies to the whole document,
so it lives in the chip of the status bar (`PROSE-UI-275`) and leaves the panel. Accept and reject
show in the panel only while the caret is in a suggestion, as a small first section. This ruling
replaces the earlier proposal "Review first", which spent one line in every Prose panel. The
mockup proposal draws both states: the screen state "Caret on a suggestion" shows the section.

### 4.2 Trame

| Command | Today | Mockup | F | I | R | A | Score | Placement |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| Number format | Number (range), Cells (cell) | yes | high | high | B | cell, range | 9, minus 1 | Number, first, both shapes |
| Decimals, fewer and more | Number | count and grouping | medium | medium | none | cell, range | 4 | Number |
| Font, size | Cell | yes | medium | low | none | cell, range | 2 | Cell |
| Bold, italic | Cell, style row | yes | high | medium | K, B, M | cell, range | 6, minus 3 | Cell, icons |
| Underline, strikethrough, text colour | Cell, style row | absent | low | low | K | cell, range | 1 | Cell, icons |
| Fill | Cell | yes | high | medium | B | cell, range | 6, minus 1 | Cell |
| Borders (picker) | Cell | 3 chips | medium | medium | none | cell, range | 4 | Cell |
| Horizontal alignment | Cell | 2 chips | medium | medium | none | cell, range | 4 | Cell |
| Vertical alignment, wrap | Cell | absent | low | medium | none | cell, range | 2 | Cell, one row |
| Merge, unmerge | Actions (range) | Actions | medium | medium | K, B, M | range | 4, minus 3 | Cell, after alignment, as Excel groups it |
| Insert or delete rows and columns | Rows and columns (range) | yes | high | medium | M, header menu | cell, range | 6, minus 2 | folded |
| Sort, filter | Sort and filter (range) | yes | medium | medium | B, M | cell, range | 4, minus 2 | folded |
| Chart of the range | absent | Actions | -- | -- | creation bar | range | -- | leaves: Trame draws no chart (`CHROME-324`) |
| Sheet name | Sheet (cell) | yes | low | low | double click on the tab | always | 1 | Sheet |
| Tab colour, locale, calculation | absent | yes | -- | -- | -- | -- | -- | stay absent (`CHROME-325`) |
| Freeze rows, columns | Freeze (cell) | yes | low | medium | M | always | 2 | joins Sheet |
| Paper, orientation, margins | Print, folded | absent | low | medium | none | always | 2 | Print, folded |

The main defect today: over a lone cell, every formatting control sits in Cells, third and folded.
A lone cell is the most frequent selection of a spreadsheet (estimated: a user types in one cell at a
time). Excel and Numbers show cell formatting for one cell as for a range.

Proposed order, the same for a lone cell and a range:

| Section | Fold | Reason |
| :--- | :--- | :--- |
| Number | open | the highest score of the sheet; first, as on the Home tab of Excel |
| Cell | open | font, style, fill, borders, alignment, vertical and wrap, then Merge |
| Rows and columns | folded | frequent, but the context menu and the headers reach every entry |
| Sort and filter | folded | the context bar and the context menu reach sort and filter |
| Sheet | open | name and freeze: document state, at a fixed place for both shapes |
| Print | folded | rare; keeps `CHROME-225` |

Departures: one order for both shapes, against `CHROME-253`. Cells disappears: Number and Cell show
for a lone cell. Freeze merges into Sheet. Actions disappears and Merge joins Cell, against
`CHROME-324`. Sheet shows over a range too.

### 4.3 Toile

| Command | Today | Mockup | F | I | R | A | Score | Placement |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| Fill | Appearance | yes | high | medium | B (full picker) | shapes, notes | 6, minus 1 | Appearance, first |
| Stroke width, colour | Appearance | width, dash | medium | low | B | shapes, arrows | 2 | Appearance |
| Corners, opacity | Appearance | corners alone | low | low | none | shapes | 1 | Appearance, last rows |
| Font, size, colour, style | Text | font, vertical align | medium | medium | none | shapes, notes, text | 4 | Text |
| Edit the text | Text, last row | in the bar | high | medium | K (Enter), B, double click | shapes | 6, minus 3 | Text, last row |
| Duplicate, delete | Arrange | yes | high | medium | K, B, M | any element | 6, minus 3 | Arrange, folded |
| Bring to front, send to back | Arrange | yes | medium | low | K, B, M | any element | 2, minus 3 | Arrange, folded |
| Group, ungroup | Arrange (2 or more) | yes | medium | medium | K, M | 2 or more | 4, minus 2 | Arrange, folded |
| Lock, unlock | Arrange | yes | low | medium | K, B, M | any element | 2, minus 3 | Arrange, folded |
| Align, distribute | further rows of Arrange | absent | medium | medium | M | 2 or more | 4, minus 1 | **own section** Align, open |
| Position, size, rotation | Position, first | first | low | low | direct drag | one movable shape | 1 | Position, last, folded |
| Arrow stroke, opacity, delete | Connector | absent | medium | low | B, K | arrow | 2 | Connector, open |
| Arrow heads, curved or straight | absent | absent | medium | medium | none | arrow | 4 | **missing**: the board stores neither (ruling 9) |
| Background, grid, snap | Board | yes | low | low | T (grid, snap) | nothing | 1 | Board, open |
| Frames, select one | Frames | yes | medium | medium | none | nothing | 4 | Frames, open |

Proposed order:

| Selection | Section | Fold | Reason |
| :--- | :--- | :--- | :--- |
| shapes | Appearance | open | colour coding is the most frequent edit of a whiteboard |
| shapes | Text | open | font, size, colour, style; ends on Edit the text (`CHROME-340`) |
| 2 or more | Align | open | the context menu is its only other reach |
| shapes | Arrange | folded | every row has a chord and an entry of the bar or the menu |
| one shape | Position | folded | a whiteboard moves by hand; Figma puts geometry first, Miro does not |
| arrow | Connector | open | the only section of an arrow |
| nothing | Board | open | fixed height, so it comes before the list |
| nothing | Frames | open | a list of variable length, last |

Departures: Position moves from first to last and folds. Arrange folds. Align and distribute leave
the further rows of Arrange for a section of their own.

## 5. WHAT THE PROPOSAL CHANGES IN THE SPEC ROWS

| Row | Change it needs |
| :--- | :--- |
| `CHROME-235` | the fold of each section becomes an account setting, beside `SETTINGS-026` |
| `CHROME-253`, `CHROME-319` | Trame shows one order for both shapes, with Number and Cell open over a lone cell |
| `CHROME-315`, `CHROME-316` | the header of a lone cell names the cell, since the panel now shows its format |
| `CHROME-324` | Merge joins Cell, and Actions leaves |
| `CHROME-337`, `CHROME-341` | Arrange folds, and Align takes the align and distribute rows |
| `PROSE-UI-273`, `PROSE-UI-276` | Review leaves the panel; Suggestion comes first, only while the caret is in a suggestion (ruling of 2026-12-03) |
| `PROSE-UI-294` | Paragraph style comes first, and the List chip becomes a Lists row |

## 6. OPEN QUESTIONS FOR THE OWNER

1. Does a lone cell of Trame count as "nothing selected" (`CHROME-163`, `CHROME-316`), or as a
   selection whose format the panel shows first?
2. Answered by the owner on 2026-12-03: Review is not worth one line in every Prose panel. The
   mode lives in the chip of the status bar (`PROSE-UI-275`), and accept and reject show only
   while the caret is in a suggestion. Section 4.1 records the ruling.
3. May a command leave the panel when a chord, the bar and the menu all reach it, or do
   `CHROME-208` and `CHROME-209` stay, so that such a command only folds?
4. Is the fold of a section one setting for the three applications, or one per application, as the
   fold of the panel is (`SETTINGS-026`)?
5. Before rows change, should a short test with five users of each application check the estimated
   frequencies of section 4?
