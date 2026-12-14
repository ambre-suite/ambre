# Chrome mockup alignment -- 2026-12-02

**Date:** 2026-12-02. **File:** `research/mockups/shared-chrome.html`, edited on the branch
`ccr-41109845-mockup-align`. **Before:** `main` at `21dad01`.

## 1. Purpose and scope

The chrome shots put each state of the app beside the same state of the mockup
(`crates/ambre-belt/src/chrome_shots.rs`). Part of each difference came from the mockup, where it
breaks a rule of Ambre. This audit removes those differences and nothing else.

Five classes of edit are allowed, and every edit cites an owner ruling or a written rule:

1. the fonts;
2. the sizes off the token scale;
3. the words of the palette tags and of the region labels;
4. the commands with no home: listed in section 4, never deleted;
5. the order of the palette rows.

The layout, the structure, the interactions, the colours and the content of each panel section stay
as designed. The state names of the shots, the `#seg-*` controls and every selector the harness
reads stay unchanged.

## 2. What the edits leave out, and why

| Element | Kept as is | Reason |
| :--- | :--- | :--- |
| the page, the grid and the board | their type sizes, radii and spacings | they are content, drawn by the canvas. The token scale binds the interface (`UI-THREAD-029`), and the grid of Trame reads no token |
| the face of the content | Noto Sans for the grid, the board and the page heading; Noto Serif for the Prose page and the board note | the canvas draws Noto Sans (`crates/ambre-core/src/font.rs`), and the owner kept Noto Serif for the Prose page (`chrome-audit-2026-12-01.md` section 10.2) |
| the control strip, the title, the banner layout and the rules cards | every size | they frame the mockup, and the app draws none of them |
| the phone bezel, the status line of the phone, the keyboard and the system menu | every size | the device draws them, not Ambre |
| a width, a height, a position | every value, the palette offset of 70 px included | `ambre-spec-design-tokens.md` section 4: a width, a height and a position are the shape of one component |
| the role overlay labels | their size | an annotation of the mockup, shown by `Show roles` alone; their words follow class 3 |

## 3. Edits

Each row gives the value before, the value after and the rule.

### 3.1 Fonts

| # | Where | Before | After | Rule |
| :--- | :--- | :--- | :--- | :--- |
| 1 | `<link>` of the web faces | Noto Sans, Noto Serif, JetBrains Mono | Noto Sans, Noto Serif | owner ruling of 2026-12-01: the chrome loads no web face; a monospace text of the chrome takes the system face (`chrome-audit-2026-12-01.md` section 3.1). Noto Sans stays for the content, Noto Serif for the Prose page (section 10.2) |
| 2 | `--font-ui`, the chrome face | `"Noto Sans", system-ui, -apple-system, "Segoe UI", sans-serif` | `system-ui, -apple-system, "Segoe UI", sans-serif`, the stack of `--font-sans` in `crates/ambre-app/styles.css` | owner ruling of 2026-12-01 (section 3.1) |
| 3 | `--font-mono`: the chords, the formula bar | `"JetBrains Mono", ui-monospace, monospace` | `ui-monospace, monospace` | owner ruling of 2026-12-01 (section 3.1) |
| 4 | `--font-content`, new | none: the content read `--font-ui` | `"Noto Sans", system-ui, sans-serif` | keeps the content face out of class 1: the ruling binds the chrome alone |
| 5 | `.page h2`, the Prose page heading | `var(--font-ui)` | `var(--font-content)` | the page is content (section 2); the face stays Noto Sans |
| 6 | `.sheet`, the Trame grid | inherits `--font-ui` | `var(--font-content)` | the grid is content (section 2); the face stays Noto Sans |
| 7 | `.shape`, the Toile shapes | inherits `--font-ui` | `var(--font-content)` | the board is content (section 2); the face stays Noto Sans |
| 8 | `.formula .fx`, the formula bar | `var(--font-page)`, Noto Serif italic | `var(--font-ui)` italic | owner ruling of 2026-12-01: the formula bar is chrome, so it loads no web face |

### 3.2 Sizes

The scale is the one of `crates/ambre-canvas/tokens.ron`: spacings 2 to 28 in steps of 2, then 40
and 48; radii 4, 6, 8 and 12, and 999 for a pill; type 11, 12, 13, 14, 15, 16, 20, 26 and 32. A value
off the scale takes its nearest step. A value halfway between two steps takes the upper one: 12.5 px
reads 13 px, an odd spacing reads the even step above, and a radius of 10 px reads 12 px. The rule
is `UI-THREAD-029` (`ambre-spec-design-tokens.md`); the parent task named 13.5, 10.5, 11.5 and a 14 px
radius.

| # | Selector | Property | Before | After | Rule |
| :--- | :--- | :--- | :--- | :--- | :--- |
| 9 | `.stage` | border-radius | `14px` | `12px` | `UI-THREAD-029`, radius scale |
| 10 | `.mock` | border-radius | `14px` | `12px` | `UI-THREAD-029`, radius scale |
| 11 | `.logo` | padding | `5px 8px` | `6px 8px` | `UI-THREAD-029`, space scale |
| 12 | `.sync` | font-size | `12.5px` | `13px` | `UI-THREAD-029`, type scale |
| 13 | `.cmdk` | border-radius | `9px` | `8px` | `UI-THREAD-029`, radius scale |
| 14 | `.cmdk kbd,.kbd` | border-radius | `5px` | `6px` | `UI-THREAD-029`, radius scale |
| 15 | `.cmdk kbd,.kbd` | padding | `0 5px` | `0 6px` | `UI-THREAD-029`, space scale |
| 16 | `.formula` | font-size | `12.5px` | `13px` | `UI-THREAD-029`, type scale |
| 17 | `.vt` | gap | `5px` | `6px` | `UI-THREAD-029`, space scale |
| 18 | `.vt` | padding | `3px 7px` | `4px 8px` | `UI-THREAD-029`, space scale |
| 19 | `.zoom` | padding | `3px 8px` | `4px 8px` | `UI-THREAD-029`, space scale |
| 20 | `.tab` | padding | `3px 10px` | `4px 10px` | `UI-THREAD-029`, space scale |
| 21 | `.icobtn` | border-radius | `7px` | `8px` | `UI-THREAD-029`, radius scale |
| 22 | `.row` | margin-top | `7px` | `8px` | `UI-THREAD-029`, space scale |
| 23 | `.row` | font-size | `12.5px` | `13px` | `UI-THREAD-029`, type scale |
| 24 | `.field` | border-radius | `7px` | `8px` | `UI-THREAD-029`, radius scale |
| 25 | `.mini .field` | font-size | `12.5px` | `13px` | `UI-THREAD-029`, type scale |
| 26 | `.chip` | padding | `3px 8px` | `4px 8px` | `UI-THREAD-029`, space scale |
| 27 | `.chip` | border-radius | `7px` | `8px` | `UI-THREAD-029`, radius scale |
| 28 | `.sw` | border-radius | `5px` | `6px` | `UI-THREAD-029`, radius scale |
| 29 | `.act` | padding | `7px 8px` | `8px 8px` | `UI-THREAD-029`, space scale |
| 30 | `.act` | border-radius | `7px` | `8px` | `UI-THREAD-029`, radius scale |
| 31 | `.act` | font-size | `12.5px` | `13px` | `UI-THREAD-029`, type scale |
| 32 | `.float` | border-radius | `11px` | `12px` | `UI-THREAD-029`, radius scale |
| 33 | `.float .b` | padding | `0 7px` | `0 8px` | `UI-THREAD-029`, space scale |
| 34 | `.float .b` | border-radius | `7px` | `8px` | `UI-THREAD-029`, radius scale |
| 35 | `.float .b` | font-size | `12.5px` | `13px` | `UI-THREAD-029`, type scale |
| 36 | `.float .sep` | margin | `0 3px` | `0 4px` | `UI-THREAD-029`, space scale |
| 37 | `.tools` | padding | `5px` | `6px` | `UI-THREAD-029`, space scale |
| 38 | `.pop` | border-radius | `11px` | `12px` | `UI-THREAD-029`, radius scale |
| 39 | `.pop .it` | padding | `7px 9px` | `8px 10px` | `UI-THREAD-029`, space scale |
| 40 | `.pop .it` | border-radius | `7px` | `8px` | `UI-THREAD-029`, radius scale |
| 41 | `.pop .it .kbd,.pop .it .sub` | font-size | `11.5px` | `12px` | `UI-THREAD-029`, type scale |
| 42 | `.pop hr` | margin | `5px 4px` | `6px 4px` | `UI-THREAD-029`, space scale |
| 43 | `.pop .who` | padding | `8px 9px 6px` | `8px 10px 6px` | `UI-THREAD-029`, space scale |
| 44 | `.pop .note` | font-size | `11.5px` | `12px` | `UI-THREAD-029`, type scale |
| 45 | `.pop .note` | padding | `4px 9px 6px` | `4px 10px 6px` | `UI-THREAD-029`, space scale |
| 46 | `.ctxmenu .it` | padding | `6px 9px` | `6px 10px` | `UI-THREAD-029`, space scale |
| 47 | `.ctxmenu .note` | margin-top | `5px` | `6px` | `UI-THREAD-029`, space scale |
| 48 | `.ctxmenu .note` | padding-top | `7px` | `8px` | `UI-THREAD-029`, space scale |
| 49 | `.palette` | border-radius | `14px` | `12px` | `UI-THREAD-029`, radius scale |
| 50 | `.palette li` | font-size | `13.5px` | `14px` | `UI-THREAD-029`, type scale |
| 51 | `.palette li .tag` | font-size | `10.5px` | `11px` | `UI-THREAD-029`, type scale |
| 52 | `.palette li .tag` | padding | `1px 6px` | `2px 6px` | `UI-THREAD-029`, space scale |
| 53 | `.palette li .tag` | border-radius | `5px` | `6px` | `UI-THREAD-029`, radius scale |
| 54 | `.palette .foot` | font-size | `11.5px` | `12px` | `UI-THREAD-029`, type scale |
| 55 | `.fab` | border-radius | `16px` | `12px` | `UI-THREAD-029`, radius scale |
| 56 | `.pinch` | font-size | `11.5px` | `12px` | `UI-THREAD-029`, type scale |
| 57 | `.pinch` | border-radius | `99px` | `999px` | `UI-THREAD-029`, radius scale |
| 58 | `.acc` | padding | `5px 6px` | `6px 6px` | `UI-THREAD-029`, space scale |
| 59 | `.sheetp` | border-radius | `18px 18px 0 0` | `12px 12px 0 0` | `UI-THREAD-029`, radius scale |
| 60 | `.sheetp .grab` | border-radius | `9px` | `8px` | `UI-THREAD-029`, radius scale |
| 61 | `.quick .b` | border-radius | `10px` | `12px` | `UI-THREAD-029`, radius scale |
| 62 | `.toolgrid` | padding | `6px 14px 18px` | `6px 14px 20px` | `UI-THREAD-029`, space scale |
| 63 | `.mlist .it` | border-radius | `9px` | `8px` | `UI-THREAD-029`, radius scale |
| 64 | `.mlist .note` | font-size | `11.5px` | `12px` | `UI-THREAD-029`, type scale |
| 65 | `.lp-hint` | border-radius | `99px` | `999px` | `UI-THREAD-029`, radius scale |
| 66 | `.pnote` | border-radius | `9px` | `8px` | `UI-THREAD-029`, radius scale |
| 67 | `.pnote` | padding | `6px 9px` | `6px 10px` | `UI-THREAD-029`, space scale |
| 68 | `.tip` | padding | `6px 9px 7px` | `6px 10px 8px` | `UI-THREAD-029`, space scale |
| 69 | `.tip` | font | `500 12.5px/1.35 var(--font-ui)` | `500 13px/1.35 var(--font-ui)` | `UI-THREAD-029`, type scale |
| 70 | `.tip-l2` | margin-top | `3px` | `4px` | `UI-THREAD-029`, space scale |
| 71 | `.sub` of the Toile Frames section, inline | font-size | `11.5px`, twice | `12px`, twice | `UI-THREAD-029`, type scale |
| 72 | the toast of `flash()`, inline | border-radius | `9px` | `8px` | `UI-THREAD-029`, radius scale |

### 3.3 Palette tags and region labels

The palette tag shows the home region of the command (`CHROME-157`). The eight region names are
the ones of `ambre-spec-shell.md` section 2 and of `Home::name` in `crates/ambre-commands/src/lib.rs`.
A tag keeps its colour.

| # | Where | Before | After | Rule |
| :--- | :--- | :--- | :--- | :--- |
| 73 | palette tag, the home field of `def()` | `File` | `Ambre menu` | `CHROME-157`; shell spec section 2 |
| 74 | palette tag, the home field of `def()` | `View` | `Status bar` | `CHROME-157`; shell spec section 2 |
| 75 | palette tag, the home field of `def()` | `Selection` | `Context panel` | `CHROME-157`; shell spec section 2 |
| 76 | palette tag, the home field of `def()` | `Document` | `Context panel` | `CHROME-157`; shell spec section 2 |
| 77 | palette tag, the home field of `def()` | `Creation` | `Creation bar` | `CHROME-157`; shell spec section 2 |
| 78 | palette tag, the home field of `def()` | `Account` | `Avatar menu` | `CHROME-157`; shell spec section 2 |
| 79 | role label: the logo, desktop and phone | `The file` | `Ambre menu` | shell spec section 2, the region table and the placement table |
| 80 | role label: the avatar, desktop and phone | `Moi` | `Avatar menu` | shell spec section 2, the region table and the placement table |
| 81 | role label: the search field | `The catalogue` | `Command palette` | shell spec section 2, the region table and the placement table |
| 82 | role label: the status bar, the phone pinch chip, the phone sheet tabs | `My view` | `Status bar` | shell spec section 2, the region table and the placement table |
| 83 | role label: the panel with a selection | `Document (middle dot) the selection` | `Context panel (middle dot) the selection` | shell spec section 2, the region table and the placement table |
| 84 | role label: the panel with no selection | `Document (middle dot) no selection` | `Context panel (middle dot) no selection` | shell spec section 2, the region table and the placement table |
| 85 | role label: the rail | `Collapsed panel` | `Context panel (middle dot) collapsed` | shell spec section 2, the region table and the placement table |
| 86 | role label: the phone quick sheet | `Document (middle dot) the selection` | `Context panel (middle dot) the selection` | shell spec section 2, the region table and the placement table |
| 87 | role label: the phone add button | `Modes` | `Creation bar` | shell spec section 2, the region table and the placement table |
| 88 | role label: the Trame formula bar | `Cell content` | `Formula bar` | shell spec section 2: the formula bar of Trame is no region, and the spec names it so |

### 3.4 Palette order

`CHROME-008` holds the rows in the declaration order of the table of the active application
(`ambre_chrome::palette::tests::rows_keep_the_declaration_order`). The mockup drew one list for the
three applications. Each application now lists the commands its table declares first, in the
order of the table. The commands the table lacks follow, in the order the mockup drew them; section 4
lists them.

| # | Application | Before, first rows | After, first rows | Rule |
| :--- | :--- | :--- | :--- | :--- |
| 89 | Prose | Cut, Copy, Paste, Back to home, Import, Export, Print | Bold, Italic, Underline, Link, Import, Export, Insert a picture, Insert a table, Comment, Cut, Copy, Paste | `CHROME-008`; `crates/ambre-prose/src/ui/commands/table.rs` |
| 90 | Trame | the same list | Bold, Italic, Merge cells, Sort A to Z, Sort Z to A, Filter the column, Copy, Cut, Paste, Import, Export, Page format, Page margins, Zoom to selection, Insert a function | `CHROME-008`; `crates/ambre-trame/src/ui/commands.rs` |
| 91 | Toile | the same list | Cut, Copy, Paste, Duplicate, Group, Lock, Zoom in, Zoom out, Zoom to 100%, Zoom to selection, Show gridlines, Import, Link, Export, Rectangle, Comment | `CHROME-008`; `crates/ambre-toile/src/ui/commands.rs` |

### 3.5 Banner

| # | Where | Before | After | Rule |
| :--- | :--- | :--- | :--- | :--- |
| 92 | the banner above the controls | frozen, one amendment of 2026-12-01 | a second amendment of 2026-12-02, which points to this audit | the banner states that the file is frozen; without the line it would state a fact that no longer holds. It shows in no shot |

## 4. Commands the mockup shows with no home

Read on 2026-12-02 against the three tables the palette is fed (`crates/ambre-app/src/shell/app_root/root.rs`),
the rows the shell draws itself, and the open rows of `specs/ambre-roadmap.md`. A command counts as
homed when a table or the shell declares it, or when an open roadmap row names it. Every command
below stays in the mockup.

### 4.1 No registry entry and no roadmap row

| Command | Application | Where the mockup shows it | Ruling |
| :--- | :--- | :--- | :--- |
| Chart of the selection | Trame | the Actions section of the context panel, desktop and the phone format sheet. The open row "Trame's creation bar offers a chart, a picture and a comment" inserts a chart from the creation bar, which is a different command | 6.1 |
| Page margins, Page format | Toile | the palette. A board has no page | 6.2 |

### 4.2 Homed outside the palette, with no palette row

The palette lists the table of the application alone (`CHROME-008`). These commands exist as a
control of the shell, or an open row promises their menu row, but no table and no row puts them in
the palette.

| Command | Where it is homed today | Where the mockup shows it | Ruling |
| :--- | :--- | :--- | :--- |
| Show the panel (`Ctrl+.`) | a button of the panel head and of the rail, `crates/ambre-chrome/src/context_panel.rs` | the palette, the three applications | 6.3 |
| Back to home | the link "All documents" of the Ambre menu; the row "The Ambre and avatar menus of the chrome mockup" | the palette, the three applications | 6.3 |
| Dark theme | the theme toggle of the avatar menu, `crates/ambre-app/src/shell/app_root/root.rs` | the palette, the three applications | 6.3 |
| Settings (`Ctrl+,`), Sign out | the row "The Ambre and avatar menus of the chrome mockup" | the palette, the three applications | 6.3 |

### 4.3 Rows of one application shown in the palette of another

The mockup drew one palette for the three applications. These rows have a home in another
application only.

| Application | Rows with no entry in its table | Ruling |
| :--- | :--- | :--- |
| Prose | Merge cells, Sort A to Z, Sort Z to A, Filter the column, Duplicate, Group, Lock, Rectangle, Insert a chart, Insert a function, Show gridlines; Page margins and Page format exist as panel fields alone | 6.4 |
| Trame | Underline, Link, Comment, Duplicate, Group, Lock, Insert a table, Rectangle, Show the ruler | 6.4 |
| Toile | Bold, Italic, Underline, Merge cells, Sort A to Z, Sort Z to A, Filter the column, Insert a table, Insert a chart, Insert a function, Show the ruler | 6.4 |

### 4.4 Chords no table declares

Trame Sort A to Z (`Alt+S`), Sort Z to A (`Alt+Shift+S`), Filter the column (`Ctrl+Shift+F`) and
Merge cells (`Ctrl+Shift+M`). Toile Bring to front (`Ctrl+]`), Send to back (`Ctrl+[`) and Lock
(`Ctrl+Shift+L`). Trame Add a sheet (`Shift+F11`). Prose Align left (`Ctrl+Shift+L`). The rows "The
context menu of the chrome mockup" and "The status bar and zoom menu of the chrome mockup" promise
the chords of their menus, which cover the zoom chords `Shift+1` and `Shift+2`. Ruling 6.4 resolves the nine chords before the zoom chords.

## 5. Verification

The 106 states of the shots, 53 per theme, were rendered before and after the edits with the state
script of `chrome_shots.rs`, in headless Chromium at 1440 by 1200. Each pair was compared by eye
and by pixel count. The differences come from the face, the sizes, the tags, the labels and the
palette order.

One difference is wider than its edit. The interface face of the render machine is Inter, which is
wider than Noto Sans. In the Prose panel, the Alignment row then wraps `Justified` to a second line.
With Noto Sans forced at the new sizes, the row holds one line, so the face causes the wrap. The app
draws its chrome in `system-ui` too, so the mockup now shows the wrap the app meets.

## 6. Rulings of 2026-12-02

The owner of the project ruled on 2026-12-02 on the commands of section 4, one line each.

| # | Ruling |
| :--- | :--- |
| 6.1 | Chart of the selection folds into the row "Trame's creation bar offers a chart, a picture and a comment". Insert a chart is one command, in the creation bar and the panel Actions. The mockup panel now reads Insert a chart |
| 6.2 | Page margins and Page format leave the Toile palette. A board has no page, and the export gesture chooses the page format |
| 6.3 | The new row "The command palette of the chrome mockup lists the shell rows" puts the five shell rows in the three palettes. It amends `CHROME-008` |
| 6.4 | The mockup draws one palette per application: its table rows in table order, then the shell rows. The new row "The command tables declare the chords of the chrome mockup" holds the nine chords |
