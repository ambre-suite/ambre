# Mockup comparison: the app against the HTML mockups

**Date:** 2026-12-02. **App:** `main` at `4600d28a`. **Mockups:** `research/mockups/shared-chrome.html`
and research/mockups/murmure-calls.html. **Recipes:** `just chrome-shots` and `just murmure-shots`
for the app; Playwright shots of the mockups at the same viewport.

This audit lists the visible gaps between each mockup shot and the app shot of the same state. It
records gaps and proposes nothing. The partial seed of Toile distorts every Toile pair: section 8
names the defect.

How to read the tables:

* One row covers one state, in its light pair and its dark pair. The two shots show the same gaps,
  except where the row names one theme.
* The pair file names, without `.png`, are the identifiers. The number is the order of the pair.
* A "common" table lists the gaps that a series of rows shares. A row names the series once.
* "Instead of" introduces what the mockup shows. "Extra" names what the app shows and the mockup
  does not.
* Quoted strings are transcribed in ASCII: accents are dropped, and a middle dot reads `-`.

## 1. Prose

### 1.1 Common gaps

| Series | Gaps |
| :--- | :--- |
| Prose desktop | a horizontal ruler above the page in the app, absent from the mockup; page wider (about 610 px against 385), with no grey background on each side; body in sans-serif (Inter) with no space between paragraphs, instead of Noto Serif with space; "The committee" not greyed; 1 529 characters against 1 840; peer avatars in the order CH BR instead of BR CH; no "Page breaks" button in the status bar; "Ruler" with a pencil icon instead of a ruler icon; the 4th icon of the creation bar differs (dotted grid instead of a separator line); red spelling underline under "Ambre"; in dark, the app page is pure white, lighter than the cream of the mockup |
| Prose phone | app header with peer avatars CH BR and no settings button (sliders); a ruler under the header; the page overflows to the right (text cut, page not contained in the screen) instead of a full page with margins; larger sans-serif body; Document panel always open at the bottom (lower half), with the floating creation bar over it, instead of a free page; no floating "+" button and no "100 % - pinch to zoom" indicator; in dark, the ruler area is black and the page is pure white |

### 1.2 Pairs

| Pairs | State | Gaps |
| :--- | :--- | :--- |
| `001-prose-desktop-none-light`, `002-prose-desktop-none-dark` | no selection, desktop | Prose desktop; panel: margins 2 instead of 2.5; default styles "Inter" / "Body font" (chevron lists) instead of "Noto Serif 14.5 v" / "Noto Sans 600 v"; extra REVIEW section (Mode: Suggest changes) with the tooltip `Ctrl+Shift+E` shown; format as a chevron list instead of `v` |
| `003-prose-desktop-selection-light`, `004-prose-desktop-selection-dark` | selection, desktop | Prose desktop; context bar placed on the right (above the text, cuts line 2) instead of on the left above the selection; Heading as a chevron list, with no "H" icon; B not highlighted; "3 words" instead of "4 words"; panel: Font/Size "Default" instead of "Noto Serif" / "14.5 pt", "Nor..." truncated; style with extra strikethrough and code; extra Highlight line; alignment with an extra right button; Line spacing "Default" instead of 1.5; indents 0/0 instead of 0 cm/0.5 cm; extra Steps line; PARAGRAPH STYLE pushed off screen (Body/Heading 1/Heading 2/Quote/List not visible); ACTIONS not visible; selected colour circled in orange |
| `005-prose-desktop-panel-closed-light`, `006-prose-desktop-panel-closed-dark` | panel closed, desktop | Prose desktop; extra settings icon (sliders) right of "Synced" in the header; right rail identical (3 icons); centred page wider |
| `007-prose-desktop-zoom-light`, `008-prose-desktop-zoom-dark` | zoom menu, desktop | Prose desktop; the zoom menu opens at the top right over the panel (anchored on the panel) instead of above the 100 % button; no "Fit to window  Shift 1" entry; 400 % outlined (focus); menu with no scroll bar, footnote visible directly |
| `009-prose-phone-none-light`, `010-prose-phone-none-dark` | no selection, phone | Prose phone; panel: margins 2, Body "Inter" |
| `011-prose-phone-selection-light`, `012-prose-phone-selection-dark` | selection, phone | Prose phone; no system menu Cut/Copy/Paste/Select all, no explanatory banner, no format bar above the keyboard (B I U link list Aa keyboard), no keyboard; instead, the Selection panel (3 words instead of 4) with Font/Size "Default", strikethrough and code, Highlight; selection not highlighted in the visible text |
| `013-prose-phone-doc-sheet-light`, `014-prose-phone-doc-sheet-dark` | Document sheet, phone | Prose phone; the app has no dedicated sheet (nearest state: panel at the bottom); no handle and no close cross; no dark scrim on the page; title "Document" + "nothing selected" and a panel icon instead of "Document" + x; margins 2 instead of 2.5; Body Inter instead of Noto Serif 14.5 |
| `015-prose-phone-insert-sheet-light`, `016-prose-phone-insert-sheet-dark` | Insert sheet, phone | Prose phone; no "Insert" sheet (5 tiles Write text, Insert a picture, Insert a table, Insert a separator, Add a comment); the app shows the Document panel and the floating creation bar with 5 icons, whose 4th (dotted grid) differs from the separator |
| `017-prose-phone-format-sheet-light`, `018-prose-phone-format-sheet-dark` | Format sheet, phone | Prose phone; no "Selection 4 words" sheet with x and no system menu; app panel: Font/Size Default instead of Noto Serif/14.5 pt, B not active, extra strikethrough/code and Highlight, alignment with 4 buttons, Line spacing Default instead of 1.5, indents not visible; the creation bar covers the PARAGRAPH header |

The Prose rows of the Ambre menu, the Export submenu, the avatar menu, the palette and the context
menu are in section 5.

## 2. Trame

### 2.1 Common gaps

| Series | Gaps |
| :--- | :--- |
| Trame desktop | avatars CH BR instead of BR CH; headers Q1...Q4/Total aligned left instead of right; "Communication" overflows instead of "Communic..." truncated; column and row of the active cell (B, 2) highlighted in pale orange; floating creation bar reduced to one `fx` button instead of sum / chart / picture / comment, placed further right; status bar: no "Sum EUR 18,960 / Average EUR 1,580" with no selection, no Gridlines and Headers buttons, extra "5x fps" counter; sheet tabs as vertical separators, active tab underlined |
| Trame phone | app header with avatars CH BR and no sliders button; formula bar "B2 fx 2400" visible under the header (absent from the phone mockup); headers Q1/Q2 aligned left; "Communication" not truncated; panel always open on the lower half, with the floating `fx` button over it; no floating "+" button; no tab bar Expenses/Income/Summary/+ and no "100%" |

### 2.2 Pairs

| Pairs | State | Gaps |
| :--- | :--- | :--- |
| `019-trame-desktop-none-light`, `020-trame-desktop-none-dark` | no selection, desktop | Trame desktop; panel: title placed lower; no Tab line (colour swatches); Freeze Rows/Columns "None" instead of "1"; WORKBOOK section (Locale French - EUR, Calculation Automatic) absent; extra collapsed sections CELLS and PRINT |
| `021-trame-desktop-selection-light`, `022-trame-desktop-selection-dark` | selection, desktop | Trame desktop; name bar "D5 / 650" instead of "B2:D5 / 2400"; context bar (B, fill, Format, ...) slightly further right and over the column headers; status bar "Sum 12580 Average 1048.33" with no EUR sign and no thousands separator; panel: Format "Custom" instead of "Currency - EUR", Decimals as two icons instead of "0 / 1,234"; Font as two lists "Default" instead of "Noto Sans 11"; style with extra underline, strikethrough and text colour; Fill with an extra bucket, first swatch circled; Borders as one button instead of three (frame, grid, None); Alignment as three icons instead of Left/Right; extra Vertical line; ROWS AND COLUMNS section (Insert a row above...) not visible |
| `023-trame-desktop-panel-closed-light`, `024-trame-desktop-panel-closed-dark` | panel closed, desktop | Trame desktop; extra sliders icon next to "Synced"; grid widened up to column M (the mockup stops at J, with an empty background on the right); right rail identical |
| `025-trame-desktop-zoom-light`, `026-trame-desktop-zoom-dark` | zoom menu, desktop | Trame desktop; zoom menu anchored at the top right on the panel (under Freeze Rows) instead of above the 100 % button; no "Fit to window  Shift 1" entry; 200 % outlined (focus); no scroll bar |
| `027-trame-phone-none-light`, `028-trame-phone-none-dark` | no selection, phone | Trame phone; panel: no Tab line, Freeze "None" instead of 1, CELLS/PRINT instead of WORKBOOK; grid visible only up to row 10 |
| `029-trame-phone-selection-light`, `030-trame-phone-selection-dark` | selection, phone | Trame phone; no bubble "Long press on the cell: context menu"; no selection bar at the bottom (Cells B2:D5 - 12 cells, Bold / Fill / Format / Merge cells, horizontal scroll); instead, a floating context bar on the column headers (B, bucket, % Format, merge..., cut on the right) and the Cells panel (Format Custom, Decimals as icons, Font Default/Default); formula bar "D5 650" |
| `031-trame-phone-doc-sheet-light`, `032-trame-phone-doc-sheet-dark` | Document sheet, phone | Trame phone; no modal sheet (handle, x, grey scrim on the grid); panel "nothing selected" with no Tab and no WORKBOOK, Freeze None |
| `033-trame-phone-insert-sheet-light`, `034-trame-phone-insert-sheet-dark` | Insert sheet, phone | Trame phone; no "Insert" sheet (Insert a function, Insert a chart, Insert a picture, Add a comment); the app shows the Sheet panel and one `fx` button |
| `035-trame-phone-format-sheet-light`, `036-trame-phone-format-sheet-dark` | Format sheet, phone | Trame phone; no modal sheet with x; app panel: Format Custom instead of Currency - EUR, Decimals as icons instead of 0 / 1,234, Font Default/Default instead of Noto Sans 11, extra underline/strikethrough/text colour, the `fx` button covers the Style/Fill line, Borders as one button, Alignment not visible; floating context bar at the top |

The Trame rows of the shared menus are in section 5.

## 3. Toile

The Toile seed placed only part of the board (section 8). The gaps on the content of the board
come in part from that defect.

### 3.1 Common gaps

| Series | Gaps |
| :--- | :--- |
| Toile desktop | avatars CH BR; toolbar of 15 tools (select, hand, rectangle, ellipse, arrow, pencil, text, yellow underlined note, picture, connector, comment, laser pointer, globe, document...) instead of 9; select arrow icons filled instead of outlined; no Snap button in the status bar, extra "Start presentation" button and fps counter; status bar "Toile" with no "1 item - x 240 - y 120 - 220 x 120" when nothing is selected; sticky note in larger sans-serif, text overflows ("mouth." cut in dark) instead of small serif; in dark, the labels "First trial" / "Retention" nearly invisible (dark ink on a black background) |
| Toile phone | app header with avatars CH BR, no sliders button, title truncated "works..."; Board panel always open at the bottom, with the toolbar (scrolling, cut on the right) over it; no floating "+" button and no "75% - pinch to zoom" indicator; "Discovery" a white rectangle with no outline, no arrow (section 8, Toile seed); sticky note in large sans-serif |

### 3.2 Pairs

| Pairs | State | Gaps |
| :--- | :--- | :--- |
| `037-toile-desktop-none-light`, `038-toile-desktop-none-dark` | no selection, desktop | Toile desktop; board content incomplete (section 8, Toile seed); panel: Background with 3 swatches, the 1st circled in orange (dark mockup: 2 swatches); Grid "Dots - 20 px" instead of 22 px; Snap "Off" instead of "On"; Frames "No frames" instead of Customer journey (5 items) / Loose ideas (9 items) |
| `039-toile-desktop-selection-light`, `040-toile-desktop-selection-dark` | selection, desktop | Toile desktop; subtitle "1 element" instead of "Discovery" in quotes; square handles at the corners + a rotation handle instead of a double outline with round corners; context bar with duplicate/group/lock/bin, fill and pencil icons underlined; panel: Stroke 1px + pencil button instead of 2 px / Solid; Corners 0px instead of 10 px; extra Opacity line (slider 100 %); TEXT: Font Default/12 instead of Noto Sans 13, Colour, Style B I U S and a "Text Enter" line instead of Alignment Top/Centre; ARRANGE section (Duplicate `Ctrl D`, Delete `Del`, Bring to front `Ctrl ]`) not visible; status bar "220 x 120.0" with a decimal |
| `041-toile-desktop-panel-closed-light`, `042-toile-desktop-panel-closed-dark` | panel closed, desktop | Toile desktop; extra sliders icon next to "Synced"; the board centres again (content moved right) and shows the green rectangle at the top; right rail identical |
| `043-toile-desktop-zoom-light`, `044-toile-desktop-zoom-dark` | zoom menu, desktop | Toile desktop; menu anchored on the right over the panel instead of above the 75 % button; scale with an extra 10 % and "Fit to window" visible at the bottom; 1000 % outlined (focus); Grid changed to "32 px" behind the menu (state left by an earlier step) |
| `045-toile-phone-none-light`, `046-toile-phone-none-dark` | no selection, phone | Toile phone; panel: Grid 20 px instead of 22, Snap Off, "No frames"; Background with 3 swatches, the 1st circled |
| `047-toile-phone-selection-light`, `048-toile-phone-selection-dark` | selection, phone | Toile phone; nothing is selected in the app (panel "Board - nothing selected"), while the mockup selects Discovery: no handles, no bubble "Long press on the shape: context menu", no bar "Rectangle "Discovery"" with Fill / Stroke / Text / Duplicate |
| `049-toile-phone-doc-sheet-light`, `050-toile-phone-doc-sheet-dark` | Document sheet, phone | Toile phone; no modal sheet (handle, x, scrim on the board); Grid 20 px / Snap Off / No frames instead of 22 px / On / two frames |
| `051-toile-phone-insert-sheet-light`, `052-toile-phone-insert-sheet-dark` | Insert sheet, phone | Toile phone; no "Insert" sheet with 9 tiles (Select, Hand, Rectangle, Ellipse, Arrow, Pencil, Text, Note, Insert a picture); the app shows a horizontal toolbar of icons with no labels, over the panel |
| `053-toile-phone-format-sheet-light`, `054-toile-phone-format-sheet-dark` | Format sheet, phone | Toile phone; nothing is selected (Board panel); no sheet "Rectangle "Discovery"" (Position, Appearance Fill/Stroke 2 px Solid/Corners 10 px, Text Noto Sans 13) |

The Toile rows of the shared menus are in section 5.

## 4. Home and settings

The mockup draws no home screen and no settings dialog. Each row records what the app shows, for
reference.

| Pairs | State | Gaps |
| :--- | :--- | :--- |
| `055-chrome-home-desktop-light`, `056-chrome-home-desktop-dark` | home screen, desktop | no home screen in the mockup (only "The Ambre home would open here"); for reference, the app shows a centred page with no shared header bar (no "C" tile, no command search, no avatar menu), with "Ambre" in orange text, buttons Alice / Change passphrase / Sign out / New document / Open a file; "Change passphrase" drawn as a native browser button (white background, black border); Trame and Toile listed as "Untitled" in italic, while their documents carry "Budget 2027" and "Customer journey workshop"; link "Recover an account with its recovery words" |
| `057-chrome-home-phone-light`, `058-chrome-home-phone-dark` | home screen, phone | same gaps as the desktop row; at 370 px the header overflows: "Change passphrase" and "Sign out" wrap to two lines, "New document" cut on the right, "Open a file" off screen; each card shows Rename / Delete buttons |
| `059-chrome-settings-desktop-light`, `060-chrome-settings-desktop-dark` | settings, desktop | no Settings dialog in the mockup (only the entry "Settings  Ctrl ," of the avatar menu); the app opens a small centred modal box "Settings" with one language list (English) and a Close button, document blurred behind |
| `061-chrome-settings-phone-light`, `062-chrome-settings-phone-dark` | settings, phone | same gaps as the desktop row: the same small centred box, no full-screen sheet |

## 5. Shared menus

This section covers the Ambre menu, the Export submenu, the avatar menu, the command palette and
the context menu, in Prose, Trame and Toile.

### 5.1 Common gaps

| Series | Gaps |
| :--- | :--- |
| Ambre menu, desktop | app menu: entries New document, Print, Version history, Rename and Keyboard shortcuts greyed (disabled); shortcuts written `Ctrl+O`, `Ctrl+P`, `Ctrl+/` instead of `Ctrl O`; "Keyboard shortcuts" on one line; tighter vertical spacing; "Ambre home" highlighted on open; a separator after Rename instead of a spaced block; the "Ambre v" button of the header shows no pressed state |
| Ambre menu, phone | app menu: New document, Print, Version history, Rename and Keyboard shortcuts greyed; no shortcut shown (mockup: `Ctrl O`, `Ctrl P`, `F2`, `Ctrl /`); "Ambre home" highlighted; app header with avatars CH BR instead of the sliders button; the panel docked at the bottom stays visible under the menu; no floating "+" button and no "pinch to zoom" indicator |
| avatar menu, desktop | app menu: header "Alice" alone, with no full name "Alice Martin" and no e-mail address; shortcut `Ctrl+,` instead of `Ctrl ,`; "Settings" highlighted on open; menu narrower, against the right edge |
| avatar menu, phone | app menu: "Alice" alone, with no "Alice Martin" and no e-mail; no `Ctrl ,` shortcut on Settings; Settings highlighted; menu against the right edge; panel docked at the bottom visible behind |
| palette | app palette wider and moved right; background blurred instead of darkened; shortcuts written `Ctrl+B` instead of `Ctrl B` |

The Toile rows below show the board of the partial Toile seed (section 8).

### 5.2 Ambre menu

| Pairs | State | Gaps |
| :--- | :--- | :--- |
| `063-prose-desktop-file-light`, `064-prose-desktop-file-dark` | Ambre menu, desktop | Ambre menu, desktop; the menu covers the ruler and the start of the title |
| `065-trame-desktop-file-light`, `066-trame-desktop-file-dark` | Ambre menu, desktop | Ambre menu, desktop; the menu hides the formula bar and the columns A-B (as in the mockup); "Import..." highlighted in dark |
| `067-toile-desktop-file-light`, `068-toile-desktop-file-dark` | Ambre menu, desktop | Ambre menu, desktop; Grid of the panel at "32 px" |
| `093-prose-phone-file-light`, `094-prose-phone-file-dark` | Ambre menu, phone | Ambre menu, phone; behind, document text in sans-serif and a ruler at the top |
| `095-trame-phone-file-light`, `096-trame-phone-file-dark` | Ambre menu, phone | Ambre menu, phone; formula bar visible under the header |
| `097-toile-phone-file-light`, `098-toile-phone-file-dark` | Ambre menu, phone | Ambre menu, phone; Board panel (Grid 20 px, Snap Off, No frames) and toolbar visible under the menu |

### 5.3 Export submenu

| Pairs | State | Gaps |
| :--- | :--- | :--- |
| `069-prose-desktop-file-export-light`, `070-prose-desktop-file-export-dark` | Export submenu, desktop | submenu of 8 formats instead of 3 (extra: Word with comments and suggestions, OpenDocument text, ODT with comments..., Web page, Web page with comments...); submenu aligned at the top on "Import..."; hovered row highlighted; PDF printer icon identical, the other icons are download icons |
| `071-trame-desktop-file-export-light`, `072-trame-desktop-file-export-dark` | Export submenu, desktop | submenu of 5 formats instead of 3 (extra: OpenDocument spreadsheet .ods and Selection as PDF); "Comma-separated values (.csv)" on one line; "Import..." highlighted instead of Export |
| `073-toile-desktop-file-export-light`, `074-toile-desktop-file-export-dark` | Export submenu, desktop | submenu of 5 formats instead of 3 (extra: PowerPoint .pptx and "Showcase page, readable by anyone (.html)"); "SVG image" highlighted |
| `099-prose-phone-file-export-light`, `100-prose-phone-file-export-dark` | Export submenu, phone | Export sheet of 8 formats instead of 3 (extra: Word with comments, ODT, ODT with comments, Web page, Web page with comments), as high as the middle of the screen; behind, sans-serif text, ruler, grey scrim on a document that stays light in the dark theme |
| `101-trame-phone-file-export-light`, `102-trame-phone-file-export-dark` | Export submenu, phone | Export sheet of 5 formats instead of 3 (extra: OpenDocument spreadsheet .ods, Selection as PDF); formula bar and Sheet panel visible behind; headers Q1/Q2 aligned left |
| `103-toile-phone-file-export-light`, `104-toile-phone-file-export-dark` | Export submenu, phone | Export sheet of 5 formats instead of 3 (extra: PowerPoint .pptx, Showcase page .html); behind, Discovery grey with no orange outline and no connector, Board panel visible |

### 5.4 Avatar menu

| Pairs | State | Gaps |
| :--- | :--- | :--- |
| `075-prose-desktop-account-light`, `076-prose-desktop-account-dark` | avatar menu, desktop | avatar menu, desktop |
| `077-trame-desktop-account-light`, `078-trame-desktop-account-dark` | avatar menu, desktop | avatar menu, desktop; the menu covers the panel header |
| `079-toile-desktop-account-light`, `080-toile-desktop-account-dark` | avatar menu, desktop | avatar menu, desktop; the menu covers the panel header |
| `105-prose-phone-account-light`, `106-prose-phone-account-dark` | avatar menu, phone | avatar menu, phone; behind, full-width sans-serif text and a ruler |
| `107-trame-phone-account-light`, `108-trame-phone-account-dark` | avatar menu, phone | avatar menu, phone |
| `109-toile-phone-account-light`, `110-toile-phone-account-dark` | avatar menu, phone | avatar menu, phone; Discovery white with no outline behind |

### 5.5 Command palette

| Pairs | State | Gaps |
| :--- | :--- | :--- |
| `081-prose-desktop-palette-light`, `082-prose-desktop-palette-dark` | command palette, desktop | palette; app list: Bold, Italic, Underline, Strikethrough, Inline code, Superscript, Subscript, Clear formatting, Link..., all CONTEXT PANEL, instead of the mockup mix Bold/Italic/Underline/Link, Import a file... and Export... (AMBRE MENU), Insert a picture `/image` and Insert a table `/table` (CREATION BAR) |
| `083-trame-desktop-palette-light`, `084-trame-desktop-palette-dark` | command palette, desktop | palette; app list: Bold, Italic, Undo, Redo (AMBRE MENU), Insert a row above/below, Insert a column to the left, Insert column right, Delete the row, Delete the column, instead of Bold, Italic, Merge cells, Sort A to Z / Z to A, Filter the column, Copy / Cut / Paste (CONTEXT MENU); search field with an active cursor |
| `085-toile-desktop-palette-light`, `086-toile-desktop-palette-dark` | command palette, desktop | palette; app list: Cut, Copy, Paste, Duplicate, Delete, Group, Ungroup, Bring to front, Bring forward, Send backward, instead of Cut, Copy, Paste, Duplicate, Group, Lock, Zoom in / Zoom out / Zoom to 100 % (STATUS BAR); behind, a green rectangle at the top left and Discovery with no colour (section 8, Toile seed) |

### 5.6 Context menu

| Pairs | State | Gaps |
| :--- | :--- | :--- |
| `087-prose-desktop-context-light`, `088-prose-desktop-context-dark` | context menu, desktop | menu opens right of the selection, against the panel, instead of above the text in the centre; shortcuts `Ctrl+X`, `Ctrl+\` (Clear formatting) instead of `Ctrl Space`; app floating bar with "Heading" and a comment button, with no orange outline on B; selection of 3 words instead of 4; panel: Font Default/Default/Nor... instead of Noto Serif 14.5 pt Normal, Style with extra strikethrough and code button, extra Highlight and Steps lines, Line spacing Default instead of 1.5, indents 0/0 cm instead of 0 / 0.5 cm; document text in sans-serif with no space between paragraphs |
| `089-trame-desktop-context-light`, `090-trame-desktop-context-dark` | context menu, desktop | same list and same anchor; shortcuts only on Cut/Copy/Paste (`Ctrl+X`); no shortcuts `Alt S` / `Alt Shift S` / `Ctrl Shift F` / `Ctrl Shift M` on Sort, Filter, Merge; Merge cells last; formula bar "D5 650" instead of "B2:D5 2400"; panel: Format Custom, Decimals as icons, Font Default/Default, Style with underline/strikethrough and text colour, Borders as one button, Alignment as icons instead of Left / Right, extra Vertical line, ROWS AND COLUMNS section not visible; status bar Sum 12580 / Average 1048.33 not formatted, fps counter, no Gridlines/Headers; avatars CH BR |
| `091-toile-desktop-context-light`, `092-toile-desktop-context-dark` | context menu, desktop | app list: Cut, Copy, Paste, Duplicate, Delete, Bring to front, Send to back, Lock (no Group); shortcuts `Ctrl+X`, `Ctrl+Shift+L`; app context bar with no group icon, with duplicates; Discovery white with no orange fill, ellipse "First trial" absent (label alone), no arrow, green rectangle at the top left (section 8, Toile seed); panel: subtitle "1 element", Stroke 1px, Corners 0px, extra Opacity, TEXT Default/12, Colour, Style, Text Enter instead of Noto Sans 13 / Top-Centre, ARRANGE not visible; toolbar of 15 tools, fps, Start presentation, no Snap, "220 x 120.0" |
| `111-trame-phone-context-light`, `112-trame-phone-context-dark` | context menu, phone | Cells sheet identical in content and order; different icons (insert/delete as grid icons, filled funnel for Filter, merge icon); "Cut" highlighted; floating context bar (B, bucket, Format, merge) visible above the sheet; formula bar "D5 650"; app header greyed by the scrim |
| `113-toile-phone-context-light`, `114-toile-phone-context-dark` | context menu, phone | nothing is selected in the app: sheet "Board nothing selected" with only Cut / Copy (greyed) / Paste and "Nothing selected: only the clipboard applies.", instead of the sheet "Rectangle "Discovery"" with 9 actions (Duplicate, Delete, Bring to front, Send to back, Group, Lock); Discovery grey with no handles |

## 6. Murmure desktop

### 6.1 Common gaps

| Series | Gaps |
| :--- | :--- |
| Murmure desktop | app drawn smaller at equal height (smaller fonts and controls); app header "Ambre - Murmure v" with "Synced", avatar MI yellow instead of MC purple; extra line "< # design" under the header and a "<" chevron to collapse the sidebar; channel header with no description "Mockups, UX reviews and design decisions" and no pin icon "2", extra sliders icon; sidebar: one section "NORTH STUDIO" instead of PRODUCT / ENGINEERING / PRIVATE, channel "leadership" absent, forum icon absent before "ideas", no pink badge "3" on Followed threads, Unread 3 instead of 12, Tom Leroy with a dot instead of "1", extra "Create a channel" and "Invite people"; avatars in other colours (LM pink instead of blue, KB and IR green); every time "10:29 PM" instead of 10:12 / 10:41 / 14:18 / 14:21; thread: "Michael" with avatar M instead of "You" MC, extra message from Tom Leroy; reply field with the hint `Alt+Enter`; in dark, app background more neutral (grey-black) than the brown of the mockup |
| Murmure call | app video tiles show the green test pattern of the fake browser camera (animated disc, timestamp) instead of the illustrated portraits; avatar IR green instead of pink; short call timer (00:24 to 11:26) instead of 18:11 to 28:54 |

### 6.2 Pairs

| Pairs | State | Gaps |
| :--- | :--- | :--- |
| `115-murmure-channel-desktop-light`, `116-murmure-channel-desktop-dark` | channel, desktop | Murmure desktop; reply avatars KB TL IR instead of KB IR, "Last reply from Karim just now"; no "Today" line above the thread (present in the app in the centre) |
| `121-murmure-switcher-desktop-light`, `122-murmure-switcher-desktop-dark` | space switcher, desktop | Murmure desktop; shortcuts `Alt+Shift+1/2/3` instead of `Ctrl 1/2/3`; North Studio framed by an outline instead of a pale orange background; menu narrower, covers the line Followed threads/Unread/Bookmarks in another way (the North Studio header stays above) |
| `125-murmure-band-desktop-light`, `126-murmure-band-desktop-dark` | call: band, desktop | Murmure desktop and Murmure call; band of 4 tiles + a smaller "You" thumbnail, against the right, with no green speaker border on Lea (dark: on no tile); call buttons of the header smaller, video button struck through in orange, extra sliders icon; the message "Call in progress" framed by an orange outline; messages visible down to Ines Roux (the thread is not cut under the call); no "New" separator |
| `129-murmure-fill-desktop-light`, `130-murmure-fill-desktop-dark` | call: grid, desktop | Murmure desktop and Murmure call; grid of 2 columns x 3 rows (Lea, Karim / Ines, Tom / You) instead of 3 + 2; video as 16:9 strips in taller cells; in dark, Tom Leroy with no image (empty cell); speaker border on Karim in dark only |
| `133-murmure-scene-desktop-light`, `134-murmure-scene-desktop-dark` | call: scene, desktop | Murmure desktop and Murmure call; the scene shows the green test pattern instead of the shared spreadsheet "Trame - Budgets 2027, shared by Ines" (no document header, no table or chart, no pointer); label "Ines Roux's screen" instead of "Ines's screen"; thumbnail column narrower; in dark, Karim with no image |
| `137-murmure-bubble-desktop-light`, `138-murmure-bubble-desktop-dark` | call: bubble, desktop | app in the nearest state (bubble over a channel): channel #general ("Michael - Welcome to North Studio.") instead of the Prose document "Scoping note: UX overhaul" with the header "Ambre - Prose", the cursor "Lea" and the status bar "Page 1 of 3 - 412 words"; call bubble smaller, against the corner, with no dotted border and no "..." button, no speaker border on KB, video button struck through; avatars LM pink, KB/IR/TL green; Murmure desktop for the sidebar |
| `141-murmure-present-desktop-light`, `142-murmure-present-desktop-dark` | call: presentation, desktop | app in the nearest state (bubble and banner over a channel): channel #general instead of the Prose document "Budgets 2027: review" framed in pink, with the Text panel (STYLE, PARAGRAPH, COMMENT) and the cursor "Karim"; banner "You are following Ines Roux - Stop following" smaller, with no "- she is presenting", over the "Today" line; call bubble in the lower right corner instead of the lower left corner |
| `145-murmure-fill-20-desktop-light`, `146-murmure-fill-20-desktop-dark` | call with twenty: grid, desktop | app in the nearest state (fill-10), but it shows the scene state (screen share of Ines Roux still active from an earlier step of the test, section 8): shared screen with the green test pattern, column of five thumbnails and pager "1 / 3", instead of the 4x3 grid of eleven portraits (Samia Haddad, Noe Garnier, Julie Petit, Benoit Faure, Amandine Roy, Hugo Morel, Claire Dubois...) with "1-11 of 20" and arrows; call counter of the header at 11 instead of 21; Murmure desktop and Murmure call |

The desktop rows of create and join are in section 7.

## 7. Murmure phone and create/join

### 7.1 Common gaps

The Murmure call series is in section 6.1. The series below hold for this section.

| Series | Gaps |
| :--- | :--- |
| Murmure phone | app header bar (C tile v, green dot, search, avatar MI) above the screen, absent from the mockup; no phone frame and no status bar; avatars in other colours (LM pink, KB/IR/TL green); times "10:29 PM" |
| Murmure create/join | real invite link "http://127.0.0.1:32845/murmure#inviter=..." and key "3F9C-1E7A-D25B-4C80" instead of "https://ambre.example/murmure#pin=7Q4M-..." and "7Q4M-K2XD-9HVA-3TNE"; on phone, no phone frame and no status bar, colour chart as 7+3 instead of 6+4, "<" button higher than the title (no app header bar on this dedicated screen, as in the mockup) |

### 7.2 Phone pairs

| Pairs | State | Gaps |
| :--- | :--- | :--- |
| `117-murmure-channel-phone-light`, `118-murmure-channel-phone-dark` | channel, phone | the app shows the thread ("4 replies", Ines Roux, Michael, Tom Leroy, Karim Bensaid, field "Reply... / Also send to #design") instead of the channel #design (messages, call in progress, field "Message #design"); app header bar (C tile, green dot, search, avatar MI) above the channel header, no phone frame and no status bar 14:32 |
| `119-murmure-channel-no-thread-phone-light`, `120-murmure-channel-no-thread-phone-dark` | channel with no thread, phone | extra app header bar (C tile, green dot, search, avatar MI); times "10:29 PM"; avatars LM pink, KB/IR green; reply avatars KB TL IR and "Last reply from Karim 2 min ago" on the same line, cut; no "New" separator; call "Started by Lea - 10:29 PM" |
| `123-murmure-switcher-phone-light`, `124-murmure-switcher-phone-dark` | space switcher, phone | SPACES sheet: North Studio with an orange outline in addition to the background; no dot on Open Collective; behind: extra app header bar and "<" line, section NORTH STUDIO instead of PRODUCT/ENGINEERING, Followed threads with no badge 3, Unread 3, design with no avatars and no "Call in progress" (phone icon 3), no phone frame |
| `127-murmure-band-phone-light`, `128-murmure-band-phone-dark` | call: band, phone | Murmure phone and Murmure call; page arrow ">" on the 3rd tile; indicator "1-3 of 4" overlaps the "Today" line; message "Call in progress" framed in orange, with no Join button; no "New" separator |
| `131-murmure-fill-phone-light`, `132-murmure-fill-phone-dark` | call: grid, phone | Murmure phone and Murmure call; large tile = Lea Martin (light) or Tom Leroy (dark) instead of Karim Bensaid; thumbnails Karim / Ines / Tom (or Lea / Karim / Ines); video button struck through on a white background, share and message buttons greyed |
| `135-murmure-scene-phone-light`, `136-murmure-scene-phone-dark` | call: scene, phone | Murmure phone and Murmure call; green test pattern instead of the shared spreadsheet; "Ines Roux's screen"; arrow ">" and "1-3 of 4" under the thumbnails; You thumbnail smaller with a red struck-through microphone; video button struck through |
| `139-murmure-bubble-phone-light`, `140-murmure-bubble-phone-dark` | call: bubble, phone | app in the nearest state: channel #general instead of the document "Scoping note" (title, avatar LM, "...", text, counter 412 words); call bar "#design" with 4 avatars LM KB IR TL instead of 3, with no speaker ring; extra app header bar |
| `143-murmure-present-phone-light`, `144-murmure-present-phone-dark` | call: presentation, phone | app in the nearest state: channel #general instead of the document "Scoping note"; banner "You are following Ines Roux" (full name); call bar with 4 avatars; extra app header bar; no document title and no word counter |
| `147-murmure-fill-20-phone-light`, `148-murmure-fill-20-phone-dark` | call with twenty: grid, phone | app in the nearest state, in the scene layout (section 8): screen of Ines Roux at the top, thumbnails Lea/Karim/Ines with "1-3 of 10" and a small You thumbnail, instead of a large Karim tile with Lea/Ines/Tom under it; video button struck through; Murmure phone and Murmure call |

### 7.3 Create/join pairs

| Pairs | State | Gaps |
| :--- | :--- | :--- |
| `149-murmure-create-join-empty-desktop-light`, `150-murmure-create-join-empty-desktop-dark` | create/join: empty, desktop | smaller dialog, blurred background that shows the call scene and its green tiles instead of the channel #design darkened with its thread; circled x button; Murmure create/join |
| `151-murmure-create-join-empty-phone-light`, `152-murmure-create-join-empty-phone-dark` | create/join: empty, phone | placeholder "Paste the link the owner sent you" instead of "Paste the link"; Murmure create/join |
| `153-murmure-create-join-filled-desktop-light`, `154-murmure-create-join-filled-desktop-dark` | create/join: filled, desktop | smaller dialog, background = blurred channel instead of the channel #design darkened with its thread; circled x button; Murmure create/join |
| `155-murmure-create-join-filled-phone-light`, `156-murmure-create-join-filled-phone-dark` | create/join: filled, phone | content and texts identical; only the host of the link and the key differ; Murmure create/join |
| `157-murmure-create-join-invalid-desktop-light`, `158-murmure-create-join-invalid-desktop-dark` | create/join: invalid link, desktop | error text identical; link cut at another place (127.0.0.1...); smaller dialog, blurred background, circled x; Murmure create/join |
| `159-murmure-create-join-invalid-phone-light`, `160-murmure-create-join-invalid-phone-dark` | create/join: invalid link, phone | error text identical; link cut at another place (127.0.0.1...); Murmure create/join |
| `161-murmure-create-join-created-desktop-light`, `162-murmure-create-join-created-desktop-dark` | create/join: space created, desktop | space shortcuts `Alt+Shift+1..4` instead of `Ctrl 1..4`; North Studio circled and marked with a dot; the menu overlaps "Create a channel"; empty-state text and buttons smaller; header "Climbing Club - Only you, for now" identical; Murmure desktop (section 6.1) |
| `163-murmure-create-join-created-phone-light`, `164-murmure-create-join-created-phone-dark` | create/join: space created, phone | call bar "#design 33:05" with 4 avatars (call still active); no toast "Climbing Club created"; segmented control "Channels / Direct messages / Search" at mid-height instead of a bottom tab bar Channels/Activity/Search; Followed threads with no badge 3; Unread 1 instead of 12; Tom Leroy with a dot instead of "1"; avatar LM pink; Murmure phone |
| `165-murmure-create-join-expired-desktop-light`, `166-murmure-create-join-expired-desktop-dark` | create/join: expired link, desktop | the light shot shows the app in the dark theme (theme lost after the reload, section 8), grey background; expired link of the form "/murmure/01a238de-..."; error text identical; Murmure create/join |
| `167-murmure-create-join-expired-phone-light`, `168-murmure-create-join-expired-phone-dark` | create/join: expired link, phone | error text identical; expired link of the form "/murmure/01a238de-..."; Murmure create/join |

## 8. Seed and test defects

These defects come from the seed or from the test steps, not from a drawn state. Each one distorts
the pairs it names. The rows above keep the gaps that each defect causes.

| Defect | What the run shows | Pairs |
| :--- | :--- | :--- |
| Toile seed ignores errors | the Toile seed placed only part of the board, and the test did not fail: it ignores the returns of `paint` and `set_field`. "Discovery" stays a white rectangle with no fill and no orange outline (stroke 1 px, corners 0 px). The ellipse "First trial" and the rectangle "Retention" of the SVG import are not in their place: only their labels are there. A green rectangle shows at the top left, cut, off the frame in the standard view. The connector arrow Discovery -> First trial is absent | every Toile pair: `037` to `054`, `067`, `068`, `073`, `074`, `079`, `080`, `085`, `086`, `091`, `092`, `097`, `098`, `103`, `104`, `109`, `110`, `113`, `114` |
| Murmure lost message | the log of `just murmure-shots` records `SEED-LOST "Q1 milestones are in the board." never showed in the list of its author; sent again`. The test passed | no pair names the message |
| fill-20 screen-share leak | the screen share of Ines Roux stays active from an earlier step of the test. The fill-20 shots show the scene layout instead of the grid of twenty | `145-murmure-fill-20-desktop-light`, `146-murmure-fill-20-desktop-dark`, `147-murmure-fill-20-phone-light`, `148-murmure-fill-20-phone-dark` |
| theme lost after reload | the light shot of the expired link shows the app in the dark theme: the reload loses the theme | `165-murmure-create-join-expired-desktop-light` |

## 9. Rulings of 2026-12-03

The owner ruled each conflict that the sessions of wave 2 reported between a verified row and the
mockup. A ruling that says "the mockup changes" edits `research/mockups/shared-chrome.html` or
`research/mockups/murmure-calls.html`, not the app.

| # | Conflict | Ruling |
| :--- | :--- | :--- |
| 1 | chord form, `Ctrl+X` (shell spec section 2) against `Ctrl X` | `Ctrl+X` everywhere; the mockups change |
| 2 | export formats beyond the three of the mockup (`CHROME-300`) | the three of the mockup first, a separator, then the others; the mockup lists them |
| 3 | properties button in the desktop header while the panel is folded (`CHROME-268`) | removed on the desktop, kept on a phone; `CHROME-268` narrows to the phone |
| 4 | "Alice Martin" over the initials "AL" (`PROFILE-002`) | the mockup reads "Alice Martin" and "AM"; the seed names Alice Martin |
| 5 | Pen, Highlighter, Comment and the embeds on the Toile bar (`CHROME-289`, `CHROME-152`) | Pen and Highlighter share a Draw button with a submenu, the embeds sit under Insert, Comment stays; the mockup changes |
| 6 | "Start presentation" in the Toile status bar (`TOILE-UI-087`) | the Ambre menu, the palette and `F5`; it leaves the status bar; the mockup changes |
| 7 | empty Toile status band with no selection (`TOILE-UI-107`) | "N items" with no selection, "N selected" with one; the mockup draws both |
| 8 | Toile grid of 22 px with snap on | 20 px and snap off stay: 22 px lands on 16.5 CSS px at 75 % and on no common scale; the mockup changes |
| 9 | connector drawn as a muted 2 px curve | the default stays; the seed styles its connector, and a roadmap row opens if no curved style exists |
| 10 | note text in 13 px serif | the auto-sized default stays; the seed styles its note |
| 11 | tint on the headers of the active row and column (`TRAME-UI-045`, `TRAME-UI-122`) | kept; the mockup draws it |
| 12 | name box "B2:D5" and the formula of B2 (`TRAME-UI-030`, `TRAME-UI-091`) | the active cell is the anchor, the name box names the range, the bar shows the anchor; both rows change |
| 13 | "Sum" over a lone cell (`TRAME-UI-108`) | the row stays; the mockup changes |
| 14 | Trame panel sections and controls (`CHROME-319` to `CHROME-331`, `CHROME-225`) | the section order of the mockup, CELLS and PRINT folded by default, the controls of the verified rows; the mockup changes |
| 15 | currency in the Trame mockup | `#,##0` stays; the mockup reads Number with no euro sign |
| 16 | Prose page of 794 px at 100 % (`PROSE-UI-296`) | kept; the seed opens on Fit to window and the mockup names its scale |
| 17 | Prose ruler above the page | hidden by default, shown by the Ruler toggle, the choice follows the account |
| 18 | Prose panel: REVIEW and the controls of `PROSE-UI-295` | the section order of the mockup, REVIEW folded unless suggestion mode is on, Steps on the list row; the mockup changes |
| 19 | `Shift+1` for Fit to window (`CHROME-279`) | `Ctrl+Alt+0` in the three applications, `Shift+1` also in Toile; the mockup changes |
| 20 | status bar across the panel column | the status bar and the Trame formula bar end at the canvas, the panel runs full height |
| 21 | "Synced" in the Murmure header (`CHROME-257`) | shown only offline or while reconnecting; `CHROME-257` takes the exception |
| 22 | sidebar fold `<` of Murmure (`CHROME-031`, `MURMURE-161`) | the button shows at every width and the fold is a setting of the account; the `<` of a thread goes back to its channel; `MURMURE-161` changes |
| 23 | device panel icon in the Murmure header (`MURMURE-607` to `MURMURE-616`) | the panel opens from chevrons beside the microphone and camera of the ready card and the bubble, and from Settings; the icon leaves the header |
| 24 | "Create a channel" and "Invite people" at the foot of the sidebar (`MURMURE-584`, `MURMURE-585`) | a `+` on the section head creates a channel, Invite people moves to the space switcher menu; the mockup draws the `+` |
| 25 | `Ctrl+1..9` and `Ctrl+Enter` in Murmure (`MURMURE-171`, `MURMURE-544`) | the rows stay, the browser owns those chords; the mockup changes |
| 26 | "10:29 PM" (`MURMURE-418`) | the browser locale stays; the shots run Chrome with `--lang=en-US` |
| 27 | "she is presenting" | no pronoun; the mockup changes |
| 28 | the video of a filled call drawn whole (`draw_video` contains) | faces cover their tile, a shared screen stays whole; an MVP row opens |
| 29 | `ZK-033` names the instant each share stops | accepted: the SFU already sees the share start and the stream end |

The owner's choice on the Prose seed comes on top: only the client that creates a Prose document
writes its default look.
