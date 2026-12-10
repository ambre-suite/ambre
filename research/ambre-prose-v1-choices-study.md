# AMBRE -- TWELVE PRODUCT CHOICES OF PROSE: A SURVEY OF OTHER EDITORS

**Type:** Working note (survey of other editors for the open product choices of Prose)
**Date:** 2026-12-10. **Method:** the help pages of each editor, and the text of ECMA-376, read on
that day. A quote marked "search text" comes from the text a search engine shows for a page, because
the session could not open that page. A quote marked "community" comes from a forum, not from the
vendor's help. A claim with no source is marked "no source".

> A working note, and not a specification. It answers section 4.9 of
> `specs/audits/product-choices-2026-12-10.md`, for the
> `A study settles the open product choices of Prose` Story (`ambre-roadmap.md` V1).
> Where this note and a spec disagree, the spec wins.

## 1. THE QUESTIONS

| Question | Row | Today | Section | Answer |
| :--- | :--- | :--- | :--- | :--- |
| prose-clear-format-link | `PROSE-FEAT-024` | clearing the formatting removes the link | 2 | not settled |
| prose-current-page-rule | `PROSE-FEAT-339` | the current page is the first page the canvas shows | 3 | not settled |
| prose-flow-footnote-placement | `PROSE-UI-362` | a phone flow shows a note after its calling block | 4 | not settled |
| prose-format-bar-controls | `PROSE-UI-262` | bold, italic, underline, link, style list, comment | 5 | not settled |
| prose-keep-block-whole | `PROSE-075` | every block moves whole unless no page holds it | 6 | settled: a paragraph breaks |
| prose-link-hover-cursor | `PROSE-UI-153` | the pointer over a link shows the link cursor | 7 | not settled |
| prose-margin-collapse | `PROSE-069` | the space between two paragraphs is the larger of the two | 8 | settled: keep |
| prose-palette-initial-entries | `PROSE-UI-351` | the palette opens on six fixed commands | 9 | settled: recent commands first |
| prose-phone-text-bar | `PROSE-UI-334` | B, I, U, Link, Bulleted list, Aa, hide the keyboard | 10 | not settled |
| prose-slash-filter | `PROSE-UI-194` | a substring match, in the order of the table | 11 | not settled |
| prose-style-list-entries | `PROSE-UI-294` | Body, Heading 1, Heading 2, Quote, List | 12 | not settled |
| prose-suggestion-affordance-hover | `PROSE-UI-148` | a hover over a suggestion shows accept and reject | 13 | not settled |

A question that is not settled stays open, with its options and a recommendation, in section 14.

## 2. CLEAR FORMATTING AND A LINK

| Editor | What clearing does to a link | Source |
| :--- | :--- | :--- |
| Word | the page lists the marks it clears, and names no link | <https://support.microsoft.com/en-us/office/clear-all-text-formatting-c094c4da-7f09-4cea-9a8d-c166949c9c80>: "clear all formatting (such as bold, underline, italics, color, superscript, subscript, and more)" |
| LibreOffice Writer | keeps a style, and a link carries the `Internet Link` character style | <https://help.libreoffice.org/latest/en-US/text/shared/01/05010000.html>: "Applied styles (paragraph, character, and other types) are not affected by Clear Direct Formatting" |
| Google Docs | no source | -- |

**Not settled.** Writer keeps the link by inference from its help. No page of Word or Google Docs
says what happens to a link. The question stays open (section 14).

## 3. THE CURRENT PAGE

| Editor | Which page the status bar reports | Source |
| :--- | :--- | :--- |
| LibreOffice Writer | the page shown, updated when a scroll ends | <https://help.libreoffice.org/latest/en-US/text/swriter/02/08010000.html>: "The displayed page (x) and the total number of pages (y) are shown in the form Page x/y" |
| Word | no source | -- |
| Google Docs | no page indicator documented | -- |

**Not settled.** Writer names the displayed page and leaves open which one, when two show. The
question goes to the owner.

## 4. A FOOTNOTE IN A FLOW

| Editor | Where a note shows without pages | Source |
| :--- | :--- | :--- |
| Google Docs, pageless format | all notes at the end of the document | <https://support.google.com/docs/answer/86629>: "If your document is in pageless format, footnotes will all appear together at the end of your document." |
| Word, mobile view | no source on the place; a double tap jumps between the call and the note | <https://support.microsoft.com/en-US/Word/insert-endnotes-and-footnotes-on-your-mobile-device> |
| Apple Books, EPUB 3 | a popover on a tap | <https://help.apple.com/itc/booksassetguide/en.lproj/itccf8ecf5c8.html> (search text): "you can create pop-up footnotes" |

**Not settled.** Google Docs and a book reader do two different things, and no source shows a note
after its block. The question stays open (section 14).

## 5. THE CONTROLS OF THE FORMAT BAR

| Editor | The controls of the bar over a selection | Source |
| :--- | :--- | :--- |
| Word, mini toolbar | the font, the alignment, the colour, the indent and the bullets | <https://support.microsoft.com/en-US/Word/use-the-mini-toolbar-to-format-text>: "has options for changing fonts, alignment, text color, indenting, and bullets" |
| Notion | bold, italic, the colour, a comment, a link | <https://www.notion.com/help/writing-and-editing-basics> (search text) |
| Medium | bold, italic, a link, a header, a quote | <https://help.medium.com/hc/en-us/articles/215194537-Edit-post> (search text) |
| Google Docs | no bar over a selection; a button in the margin | <https://support.google.com/docs/answer/65129> |

**Not settled.** Each editor carries another set, and none matches an option of the audit. The
question goes to the owner.

## 6. A PARAGRAPH AT THE FOOT OF A PAGE

| Editor | What breaks a paragraph across pages | Source |
| :--- | :--- | :--- |
| Word | a paragraph breaks; widow and orphan control is on by default, and keeping the lines together is an option | <https://support.microsoft.com/en-us/office/line-and-page-breaks-419441d0-0963-4cfe-a79f-57c83b92e5ae>: "Under Pagination, select Widow/Orphan control." ... "This option is turned on by default." / "Under Pagination, select Keep lines together." |
| LibreOffice Writer | a paragraph breaks unless "Do not split paragraph" is set | <https://help.libreoffice.org/latest/en-US/text/swriter/01/05030200.html>: "Do not split paragraph: Shifts the entire paragraph to the next page or column after a break is inserted." |
| Google Docs | keeping the lines together is a choice of the menu | <https://support.google.com/docs/answer/1663349>: "To keep all lines of text in the same paragraph on the same page, click Keep lines together." |

**Settled.** All three suites break a paragraph at the foot of a page, under the two-line rule, and
keep it whole only when the paragraph asks. Prose keeps a block whole only when it asks to keep its
lines together (`PROSE-075`). A side effect lands with it: the page of a PDF draws a broken block
whole and clipped, so the text of that page holds the lines of another page (`PROSE-IO-131`).

## 7. THE POINTER OVER A LINK

| Editor | What a plain click and the pointer do | Source |
| :--- | :--- | :--- |
| Word | Ctrl and a click follow a link, by default | <https://learn.microsoft.com/office/vba/api/word.options.ctrlclickhyperlinktoopen>: "True if Microsoft Word requires holding down the Ctrl key while clicking to open a hyperlink." |
| LibreOffice Writer | a plain click edits the text; Ctrl and a click follow | <https://help.libreoffice.org/latest/en-US/text/shared/guide/hyperlink_edit.html>: "In Writer documents, you can click anywhere into a hyperlink and edit the visible text." |
| Google Docs | a click shows the details of the link | <https://support.google.com/docs/answer/45893>: "Check Show link details." |

**Not settled.** No page names the shape of the pointer. Word and Writer agree that a plain click
edits, which Prose already does (`PROSE-UI-070`). The question stays open (section 14).

## 8. THE SPACE BETWEEN TWO PARAGRAPHS

| Source | The space between two paragraphs | Quote |
| :--- | :--- | :--- |
| ECMA-376, `w:spacing` | the largest of the two | <https://learn.microsoft.com/en-us/dotnet/api/documentformat.openxml.wordprocessing.spacingbetweenlines?view=openxml-3.0.1>: "a consumer shall use the maximum of the inter-line spacing in each paragraph, the spacing after the first paragraph and the spacing before the second paragraph" |
| ECMA-376, `w:contextualSpacing` | the space of a paragraph drops beside one of the same style | <https://learn.microsoft.com/en-us/dotnet/api/documentformat.openxml.wordprocessing.contextualspacing?view=openxml-3.0.1> |
| LibreOffice Writer | the sum, with an option for the Word form | <https://help.libreoffice.org/latest/en-US/text/shared/optionen/01041000.html>: "In LibreOffice Writer, paragraph spacing is defined differently than in Microsoft Word documents." |
| Google Docs | no source | -- |

**Settled: keep.** The audit read Word as adding the two spaces. The standard that Word writes
says the opposite: the larger of the two, as Prose does. Collapsing keeps the layout of a Word file.

## 9. THE PALETTE BEFORE A QUERY

| Editor | What the palette shows before a query | Source |
| :--- | :--- | :--- |
| Word, search box | the commands used last, and actions the context suggests | <https://support.microsoft.com/en-gb/office/find-what-you-need-with-microsoft-search-in-office-2457d4d8-48a8-4ad4-ab89-5a0657aa8446>: "Search recalls recently used commands and suggests other actions you may want to take based on what you appear to be doing." |
| Google Docs, tool finder | recommended actions, the recent ones among them | <https://support.google.com/docs/answer/13466905>: "View recommended actions. These can include recent actions you took in the document." |
| VS Code, command palette | the commands run last, kept across restarts | <https://code.visualstudio.com/updates/v1_14> (search text): "most recently used (MRU) list of commands" |

**Settled.** The three palettes open on the commands run last, and none opens on a fixed list.
Prose lists first the commands the reader ran last (`PROSE-UI-351`). A reader who ran none sees the
six commands of today (`PROSE-UI-366`).

## 10. THE TEXT BAR OF A PHONE

| Editor | The controls on the keyboard | Source |
| :--- | :--- | :--- |
| Pages, iPhone | the paragraph styles, the type styles, the alignment, the lists, an insert | <https://support.apple.com/guide/pages-iphone/quickly-format-text-and-objects-tan83a228834/ios>: "icons for paragraph styles, type styles, text alignment, bullets and lists, and inserting elements" |
| Word, phone | a bar whose arrow opens the ribbon; no list of its buttons | <https://support.microsoft.com/en-us/accessibility/word/make-your-word-documents-accessible-to-people-with-disabilities> (search text): "In the toolbar above the on-screen keyboard, select Up arrow (More options)." |
| Google Docs, phone | no source on a bar over the keyboard | <https://support.google.com/docs/answer/1663349> |

**Not settled.** Pages alone documents its bar, and its order matches no option of the audit. No
source puts undo and redo first. The question stays open (section 14).

## 11. THE SLASH MENU AND A QUERY

| Editor | How a query filters the menu | Source |
| :--- | :--- | :--- |
| Notion | the typed name filters; the blocks used most and last come first before a query | <https://www.notion.com/help/keyboard-shortcuts> (search text): "a combination of your most used and your recently used blocks at the top of the menu" |
| Confluence Cloud | the typed name filters | <https://support.atlassian.com/confluence-cloud/docs/keyboard-shortcuts-markdown-and-autocomplete/> (search text): "Continue typing the name of the macro to filter the list" |
| Google Docs | the `@` menu takes a typed name | <https://support.google.com/docs/answer/10710316> (search text) |

**Not settled.** No page states a rule of match or of rank. The question stays open (section 14).

## 12. THE STYLE LIST

| Editor | The styles of the list | Source |
| :--- | :--- | :--- |
| Google Docs | Normal text, Title, Subtitle, Heading 1 to 6 | <https://support.google.com/docs/answer/116338>: "Normal text", "Title", "Subtitle", "Heading 1-6" |
| Word | Normal, No Spacing, Heading 1, Heading 2, Title, Subtitle, and more, Quote among them | <https://learn.microsoft.com/en-us/answers/questions/5380902/styles-drop-down-list-has-way-too-many-entries-how> (community) |
| Pages | Title, Body, Heading, among presets | <https://support.apple.com/guide/pages/intro-to-paragraph-styles-tanaa39b0aa3/mac> |
| LibreOffice Writer | a default set, then the styles in use; lists are a family of their own | <https://help.libreoffice.org/latest/en-US/text/shared/02/02010000.html?DbPAR=WRITER> |

**Not settled.** No suite lists List among the paragraph styles, which agrees with
`research/ambre-context-panel-study.md` section 6.5. The number of headings differs from suite to
suite. The question stays open (section 14).

## 13. ACCEPT OR REJECT A SUGGESTION

| Editor | Where accept and reject show | Source |
| :--- | :--- | :--- |
| Google Docs | on the card of the suggestion, once chosen | <https://support.google.com/docs/answer/6033474>: "Choose a comment." "Click Accept" or "Reject." |
| Word | on a click of the change, in its menu, and on the Review tab | <https://support.microsoft.com/en-us/office/accept-or-reject-tracked-changes-in-word-b2dac7d8-f497-4e94-81bd-d64e62eee0e8>: "click on the change, Floatie will open, where you can accept or reject the changes." |
| Pages, Mac | under the pointer, and in the sidebar | <https://support.apple.com/guide/pages/track-changes-tan2685b84ff/mac>: "Move the pointer over the marked text, then click Accept or Reject." |

**Not settled.** Two suites show the choice on a press, and Pages on a hover. The question stays open
(section 14).

## 14. THE OPEN QUESTIONS

No source settles these questions. Each stays open, and its row keeps the behaviour of today until
a ruling. The current option comes first.

| Question | Options | Recommendation |
| :--- | :--- | :--- |
| prose-clear-format-link | removes the link / keeps the link | keep the link: Writer keeps it, as a character style |
| prose-current-page-rule | first page shown / page of the caret / page filling most of the canvas | keep the first page shown: Writer names the displayed page |
| prose-flow-footnote-placement | after the calling block / all notes at the end / a popover on a tap | all notes at the end: the one form a suite documents, Google Docs |
| prose-format-bar-controls | B, I, U, link, style, comment / no style list / strike added | keep the bar: no suite documents a set that the options match |
| prose-link-hover-cursor | link cursor always / text cursor, link cursor with the modifier / text cursor and a tooltip | text cursor, link cursor with the modifier: a plain click edits, as in Word and Writer |
| prose-suggestion-affordance-hover | on a hover / on a press or the caret / in a review list | on a press or the caret, with the hover kept on a desktop: Docs and Word show it on a press |
| prose-phone-text-bar | the seven of today / undo and redo first / B, I, U, list, Aa | keep the seven: no source puts undo first |
| prose-slash-filter | substring, table order / prefix matches first / fuzzy ranked | prefix matches first: the cheapest gain in keystrokes |
| prose-style-list-entries | Body, H1, H2, Quote, List / Normal, Title, H1 to H3, Quote / Normal, H1 to H6, Quote | Body, Heading 1 to 3, Quote, without List: no suite lists List as a style |
