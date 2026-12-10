# AMBRE -- CHORDS, A PIN GESTURE AND A MARK SET: WHAT OTHER PRODUCTS DO

**Type:** Working note (a survey of other products, for the product choices of the shell and of Murmure)
**Date:** 2026-12-10. **Code read:** the branch `ccr-41109845-w16-choices-shell-murmure` on that day.
**Sources read:** each URL below was fetched on 2026-12-10, unless its cell says "excerpt". An
excerpt is the summary a search engine gives of the official page, read where the network refused
the host.

> A working note, and not a specification. It declares no contract row. It answers the questions
> that section 4.1 and section 4.5 of `specs/audits/product-choices-2026-12-10.md` file under MVP.
> A row the survey settles cites the section that settles it. A question the survey leaves open goes
> to the owner, with the evidence below.

## 1. METHOD

The survey reads the official keyboard page or help page of each product. "none" means that the
page lists no chord for the command. It does not prove that the product has no binding. The
browsers are Chrome and Edge on Windows. Firefox stays unread: the network refused
`support.mozilla.org`. The network also refused `notion.so`, `slack.com`, `miro.com`,
`support.zoom.com`, `support.discord.com` and `code.visualstudio.com`.

## 2. THE MENU CHORDS: PRINT, RENAME, KEYBOARD SHORTCUTS, SETTINGS

Question `shell-menu-chords` (`CHROME-372`, `CHROME-314`).

| Command (Ambre) | Google Docs [1] | Word for the web [3] | Excel for the web [4] | LibreOffice Writer [5][6] | The system |
| :--- | :--- | :--- | :--- | :--- | :--- |
| Print, `Ctrl+P` | `Ctrl+P` | `Ctrl+P` | `Ctrl+P` | `Ctrl+P` | -- |
| Rename, `F2` | none | none | none | none | Windows: `F2` renames the selected item [10] |
| Keyboard shortcuts, `Ctrl+/` | `Ctrl+/` | none | none, a menu entry | none | -- |
| Settings, `Ctrl+,` | none | none | none | none | macOS: `Command-Comma` opens the settings of the front app [11][12] |

Chrome [8] and Edge [9] bind none of `F2`, `Ctrl+/` and `Ctrl+,`.

**Verdict: the four chords hold.** `Ctrl+P` is the print chord of every suite. `Ctrl+/` is the
shortcut list of Google Docs and Sheets. No suite binds rename or settings, so Ambre takes the
system convention: `F2` renames on Windows, and `Command-Comma` opens the settings on a Mac, which
`Ctrl+,` carries to the other systems.

## 3. THE TOOL KEYS OF A BOARD

Question `shell-toile-tool-keys` (`CHROME-292`).

| Tool (Ambre key) | Miro [13] | FigJam [14] | Figma [15] | Excalidraw [16] | tldraw [17] |
| :--- | :--- | :--- | :--- | :--- | :--- |
| Select, `V` | `V`, excerpt | unread | unread | `V` | `V` |
| Hand, `H` | `H`, excerpt | unread | unread | `H` | `H` |
| Rectangle, `R` | unread | `R` | `R` | `R` | `R` |
| Ellipse, `O` | unread | `O` | `O` | `O` | `O` |
| Arrow, `A` | `L`, excerpt | `X` | `Shift+L` | `A` | `A` |
| Pen, `P` | `P`, excerpt | `M`, excerpt | unread | `P` | `D` |
| Text, `T` | `T`, excerpt | `T` | `T` | `T` | `T` |
| Sticky note, `N` | `N`, excerpt | `S` | none | `N` | `N` |

**Verdict: the eight keys hold.** Each key is the key of at least two of the five boards. Excalidraw
binds all eight alike, and tldraw seven of them.

## 4. THE STACKING AND LOCK CHORDS OF A BOARD

Question `shell-toile-arrange-chords` (`CHROME-345`).

| Command | PowerPoint for the web [18] | PowerPoint desktop [18] | Excalidraw [19] | Google Slides [20] | Keynote, Mac [21] | Figma [22] |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| To front | `Ctrl+Shift+]` | none | `Ctrl+Shift+]` | `Ctrl+Shift+Up` | `Shift+Command+F` | unread |
| To back | `Ctrl+Shift+[` | none | `Ctrl+Shift+[` | `Ctrl+Shift+Down` | `Shift+Command+B` | unread |
| Forward one step | `Ctrl+]` | `Ctrl+Shift+]` | `Ctrl+]` | `Ctrl+Up` | `Option+Shift+Command+F` | unread |
| Backward one step | `Ctrl+[` | `Ctrl+Shift+[` | `Ctrl+[` | `Ctrl+Down` | `Option+Shift+Command+B` | unread |
| Lock | none | none | `Ctrl+Shift+L` [23] | none | `Command+L` | `Ctrl+Shift+L` |

Miro locks on `Ctrl+Shift+L` too, excerpt [13]. Edge binds `Ctrl+Shift+L` to paste and go [9].

**Verdict: Lock holds, and the stacking chords are open.** Lock takes `Ctrl+Shift+L` in Figma,
Miro and Excalidraw. Where a product binds `Ctrl+]`, it moves one step forward, never to the
front. To front and to back take `Ctrl+Shift+]` and `Ctrl+Shift+[` in PowerPoint for the web and
Excalidraw. Ambre binds `Ctrl+]` to the front, as research/mockups/shared-chrome.html draws it, so
the change goes to the owner.

## 5. THE CHORDS OF A SHEET

Question `shell-trame-chords` (`CHROME-457`).

| Command (Ambre) | Google Sheets [2] | Excel for the web [4] | Excel desktop [4] | LibreOffice Calc [7] |
| :--- | :--- | :--- | :--- | :--- |
| Sort A to Z, `Alt+S`; Z to A, `Alt+Shift+S` | none | none | none, the ribbon | none |
| Filter the column, `Ctrl+Shift+F` | none | `Ctrl+Shift+L` | none on the Windows page | none |
| Merge cells, `Ctrl+Shift+M` | none | none | none | none |
| Add a sheet, `Shift+F11` | `Shift+F11` | `Shift+F11` | `Shift+F11` | none |

What the chords of Ambre do elsewhere:

* `Ctrl+Shift+M` switches the profile, or opens a guest window, in Chrome [8] and in Edge [9].
* `Ctrl+Shift+F` opens the font tab in Excel desktop, and compacts the controls in Sheets.
* `Alt+S` is free in each product read. Sheets opens its Sheet menu on `Alt+Shift+S`.

**Verdict: Add a sheet holds, and the four others are open.** `Shift+F11` adds a sheet in Excel and
in Sheets. No suite binds sort or merge, and only Excel binds the filter, on `Ctrl+Shift+L`. The
merge chord meets the profile menu of both browsers. Each change moves a chord the mockup draws, so
it goes to the owner.

## 6. THE PIN OF A CALL TILE

Question `murmure-call-pin-gesture` (`MURMURE-668`).

| Product | Pin | Unpin |
| :--- | :--- | :--- |
| Zoom [24] | hover, then the menu of the tile, then Pin; excerpt | the same menu, Remove pin |
| Google Meet [25] | hover, then the pin icon, then "For myself only" | hover, then Unpin |
| Microsoft Teams [26] | the menu of the tile, "Pin for me"; on a phone, press and hold | the same menu, "Unpin for me" |
| Discord [27] | a press on a tile focuses it, in the Focus view; excerpt | a press on another tile |
| Jitsi Meet [28] | a press on a thumbnail pins it; a forum post, not a help page | a second press |

Each product pins for the viewer alone. research/mockups/murmure-calls.html writes "Hover a tile to
pin it".

**Verdict: open.** The three largest products pin from a menu or a button the hover shows. A press
on the tile pins in Jitsi, and focuses in Discord. The audit also asked for a count of accidental
pins with five users, and no such test ran. The question goes to the owner.

## 7. THE MARKS OF A MESSAGE

Question `murmure-composer-mark-set` (`MURMURE-194`).

| Mark | Slack [29] | Discord [30] | Teams [31] | Signal [32] | WhatsApp [33] | Mattermost [34] | Matrix [35] |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| Strikethrough | yes | yes | yes | yes | yes | yes | yes |
| Underline | unread | yes | yes | unread | unread | unread | unread |
| Heading | unread | yes | yes | no | no | yes | yes |
| Spoiler | unread | yes | unread | yes | unread | unread | yes |

Teams was read whole. The six others are excerpts. The Slack export keeps a strikethrough as
`~text~` in the text of a message [36].

**Verdict: the eight marks lack strikethrough.** Each of the seven products renders it, and Ambre
alone does not. The three other marks split the products. Adding a mark changes the persisted form
of a body, so the change goes to the owner as a story.

## 8. SOURCES

1. https://support.google.com/docs/answer/179738
2. https://support.google.com/docs/answer/181110
3. https://support.microsoft.com/en-us/word/keyboard-shortcuts-in-word-web-app
4. https://support.microsoft.com/en-us/office/keyboard-shortcuts-in-excel-1798d9d5-842a-42b8-9c99-9b7213f0040f
5. https://help.libreoffice.org/latest/en-US/text/shared/04/01010000.html
6. https://help.libreoffice.org/latest/en-US/text/swriter/04/01020000.html
7. https://help.libreoffice.org/latest/en-US/text/scalc/04/01020000.html
8. https://support.google.com/chrome/answer/157179
9. https://support.microsoft.com/en-us/microsoft-edge/keyboard-shortcuts-in-microsoft-edge-50d3edab-30d9-c7e4-21ce-37fe2713cfad
10. https://support.microsoft.com/en-us/windows/keyboard-shortcuts-in-windows-dcc61a57-8ff0-cffe-9796-cb9706c75eec
11. https://support.apple.com/en-us/102650
12. https://developer.apple.com/design/human-interface-guidelines/keyboards
13. https://help.miro.com/hc/en-us/articles/360017731033, excerpt
14. https://help.figma.com/hc/en-us/articles/1500004414322 and https://help.figma.com/hc/en-us/articles/1500004414382
15. https://help.figma.com/hc/en-us/articles/360040450133
16. https://github.com/excalidraw/excalidraw/blob/master/packages/excalidraw/components/HelpDialog.tsx
17. https://github.com/tldraw/tldraw/blob/main/packages/tldraw/src/lib/ui/hooks/useTools.tsx
18. https://support.microsoft.com/en-us/office/use-keyboard-shortcuts-to-create-powerpoint-presentations-ebb3d20e-dcd4-444f-a38e-bb5c5ed180f4
19. https://github.com/excalidraw/excalidraw/blob/master/packages/excalidraw/actions/actionZindex.tsx
20. https://support.google.com/docs/answer/1696717
21. https://support.apple.com/guide/keynote/keyboard-shortcuts-tanfde4a3e6d/mac
22. https://help.figma.com/hc/en-us/articles/360041596573
23. https://github.com/excalidraw/excalidraw/blob/master/packages/excalidraw/actions/actionElementLock.ts
24. https://support.zoom.com/hc/en/article?id=zm_kb&sysparm_article=KB0065767, excerpt
25. https://support.google.com/meet/answer/7501121
26. https://support.microsoft.com/en-us/teams/meetings/use-video-in-microsoft-teams
27. https://support.discord.com/hc/en-us/articles/360041721052-Video-Calls, excerpt
28. https://community.jitsi.org/t/thumbnail-view/107130, excerpt
29. https://slack.com/help/articles/360039953113-Format-your-messages-in-Slack-with-markup, excerpt
30. https://support.discord.com/hc/en-us/articles/210298617-Markdown-Text-101-Chat-Formatting-Bold-Italic-Underline, excerpt
31. https://support.microsoft.com/en-us/teams/chat/use-markdown-formatting-in-microsoft-teams
32. https://support.signal.org/hc/en-us/articles/6325622209178-Text-Formatting, excerpt
33. https://faq.whatsapp.com/539178204879377/?cms_platform=web, excerpt
34. https://docs.mattermost.com/end-user-guide/collaborate/format-messages, excerpt
35. https://spec.matrix.org/unstable/client-server-api/, excerpt
36. https://api.slack.com/reference/surfaces/formatting, excerpt
