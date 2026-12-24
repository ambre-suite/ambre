# AMBRE -- FIVE PRODUCT CHOICES OF PROSE: A SURVEY OF OTHER EDITORS

**Type:** Working note (survey of other editors for the product choices of Prose a release fixes)
**Date:** 2026-12-10. **Method:** the help pages of each editor, read on that day. A quote marked
"search text" comes from the text a search engine shows for an official page, because the session
could not open that page. A claim with no source is marked "no source".

> A working note, and not a specification. It answers section 4.4 of
> `audits/product-choices-2026-12-10.md`, for the
> `A study settles the product choices of Prose a release fixes` (`ambre-roadmap-journal.md`, shipped under MVP).
> Where this note and a spec disagree, the spec wins.

## 1. THE QUESTIONS

| Question | Row | Today | Section |
| :--- | :--- | :--- | :--- |
| prose-escape-collapses | `PROSE-UI-164` | Escape collapses the selection to the caret | 2 |
| prose-internal-link-click | `PROSE-UI-085`, `PROSE-UI-082` | a plain click follows a reference or a contents entry | 3 |
| prose-slash-close-keys | `PROSE-UI-061` | a space closes the slash menu | 4 |
| prose-spell-popover-trigger | `PROSE-UI-248` | a plain press on a misspelled word opens its suggestions | 5 |
| prose-split-next-style | `PROSE-038` | Enter carries the type and the style of the source paragraph | 6 |

## 2. ESCAPE AND THE SELECTION

| Editor | What Escape does | Source |
| :--- | :--- | :--- |
| Word | cancels a command, and stops the extend mode of F8; no row collapses a selection | <https://support.microsoft.com/office/95ef89dd-7142-4b50-afb2-f762f663ceb2>: "Cancel a command. Esc", "Stop extending the selection. Esc" |
| Word for the web | hides the task pane, discards a draft comment | the same page |
| LibreOffice Writer | in a frame with no text selected, selects the frame | <https://help.libreoffice.org/latest/en-GB/text/swriter/04/01020000.html> |
| Google Docs | no source | -- |
| Notion | selects the current block, or clears the selected blocks | <https://www.notion.com/help/keyboard-shortcuts> (search text): "Press esc to select the block you're currently in" |

**Not settled.** No source states that Word, Writer or Docs keep a text selection on Escape. The
pages are silent, and Notion does a third thing. The question goes to the owner.

## 3. A CLICK ON A REFERENCE OR A CONTENTS ENTRY

| Editor | What follows an internal link | Source |
| :--- | :--- | :--- |
| Word | Ctrl+click, by default, for every hyperlink, the contents entries included | <https://learn.microsoft.com/en-us/answers/questions/5689446/how-do-i-make-the-table-of-contents-in-word-hyperl> (a community answer): "by default, Word uses Ctrl + click to prevent accidental navigation while editing" |
| LibreOffice Writer | Ctrl+click, while the option is on | <https://help.libreoffice.org/latest/en-US/text/shared/optionen/securityoptionsdialog.html>: "you must hold down the Ctrl key while clicking a hyperlink to follow that link" |
| Google Docs | each contents entry links to its heading; no source on the click | <https://support.google.com/docs/answer/116338> |

**Not settled.** Word and Writer ask a modifier, as a link of Prose does (`PROSE-UI-070`). The
Docs page is silent, and a touch screen has no modifier. So the gesture on a phone stays open.
The question goes to the owner.

## 4. THE SLASH MENU AND A SPACE

| Editor | Whether a space closes the menu | Source |
| :--- | :--- | :--- |
| Notion | no source; the page says only that a query follows the slash | <https://www.notion.com/help/guides/using-slash-commands> (search text) |
| Confluence Cloud | no source; `/` opens the quick insert | <https://support.atlassian.com/confluence-cloud/docs/keyboard-shortcuts-markdown-and-autocomplete> (search text) |
| Google Docs | no source; the `@` menu filters on the characters typed after it | <https://support.google.com/docs/answer/11276813> (search text) |

**Not settled.** No page states what a space does to the menu. A spike or a usability test can
settle the question. The question goes to the owner with that option.

## 5. THE SUGGESTIONS OF A MISSPELLED WORD

| Editor | How the suggestions open | Source |
| :--- | :--- | :--- |
| Word, Microsoft 365 | a click on the word, and the context menu still works | <https://support.microsoft.com/en-au/office/click-directly-on-spelling-and-grammar-for-corrections-1e72a440-89a6-457c-bd76-cd5cea901dc0>: "click directly on the error"; "If you're in the habit of right-clicking, that still works." |
| Word for the web | a click on the word | <https://support.microsoft.com/en-US/word/check-grammar-spelling-and-more-in-word-for-the-web>: "Left click the underlined text to see replacement suggestions" |
| Google Docs | a click on the word, and the context menu | <https://support.google.com/docs/answer/14701081>: "When you click on the word, you'll find a spelling suggestion."; <https://support.google.com/docs/answer/58193>: "Right-click the red or blue underline." |
| Firefox | the context menu | <https://support.mozilla.org/en-US/kb/how-do-i-use-firefox-spell-checker> (search text) |
| LibreOffice Writer | no source | -- |

**Settled: a plain press opens the suggestions.** Word, Word for the web and Google Docs, the
editors a Prose writer comes from, open them on a plain click. A press on the word still places
the caret, so the press costs the writer nothing. `PROSE-UI-248` keeps its rule.

## 6. ENTER AFTER A HEADING

| Editor | What Enter opens | Source |
| :--- | :--- | :--- |
| Word | the style a style names to follow it; after a heading, usually Normal | <https://learn.microsoft.com/office/vba/api/word.style.nextparagraphstyle> (search text); <https://blogs.helsinki.fi/students-digital-skills/?p=26120>: "after a heading style, for example, a Normal style usually follows" |
| Word, a list | the next item; Enter twice ends the list | <https://support.microsoft.com/en-US/Word/how-do-i-create-a-list-in-word-for-the-web> |
| LibreOffice Writer | the next style of the paragraph style, at the end of a paragraph | <https://help.libreoffice.org/latest/en-US/text/shared/01/05040100.html>: "the next style is applied to an empty paragraph that is created when you press Enter at the end of an existing paragraph" |
| Google Docs | no source | -- |

**The type is settled, and the style is not.** Word and Writer open a body paragraph after a
heading, and only at its end. Neither source says which spacing that body paragraph takes in
Prose, where a paragraph stores its own style. The answer depends on the first-line indent of a new
document (`PROSE-UI-352`). The question goes to the owner with a recommendation.

## 7. RULINGS OF THE OWNER, 2026-12-10

Sections 2, 3, 4 and 6 left a question open, and the owner ruled each one.

| Question | Ruling | Row |
| :--- | :--- | :--- |
| prose-escape-collapses | Escape keeps the selection and dismisses the chrome alone | `PROSE-UI-164` |
| prose-internal-link-click | a press with the modifier follows on a desktop; a tap places the caret and shows a chip with a Go action | `PROSE-UI-085`, `PROSE-UI-082`, `PROSE-UI-364`, `PROSE-UI-365` |
| prose-slash-close-keys | a space stays in the query while an item holds it | `PROSE-UI-061` |
| prose-split-next-style | at the end of a heading, Enter opens a body paragraph with the body style of a new document | `PROSE-038`, `PROSE-148` |

**The spike of the slash menu.** The question: does keeping a space in the query break a gesture
of today? Time box: one test of the view. Every label but Text holds a space, so a query of one
space keeps eleven items open. A writer who types a slash and then a space means a slash, so the
menu must close there. The rule keeps a space only after a non-empty query, and the spike found
no other case. `ambre_prose::ui::input_tests::a_space_stays_in_the_query_while_an_item_holds_it`
holds the three cases: `/heading 1`, `/text ` and `/ `.

## 8. A TYPED MARKER, 2026-12-24

The owner ordered the behaviour on 2026-12-24. This section holds what the two editors do, read as
the search text of their official pages on that day.

| Editor | What starts a list | Source |
| :--- | :--- | :--- |
| Word | an asterisk, or `1.`, and then a space | <https://support.microsoft.com/en-us/office/turn-on-or-off-automatic-bullets-or-numbering-in-word-ac3d9d00-0bb6-4421-92a6-f73e564ce71e> (search text) |
| Google Docs | a hyphen or an asterisk, and then a space | <https://workspaceupdates.googleblog.com/2014/09/automated-lists-backspace-to-undo.html> (search text) |

**Settled: `- ` and `1. ` start a list** (`PROSE-FEAT-450`). Both editors let a person turn the
behaviour off in their settings. Prose has no such setting: one undo gives the characters back.
