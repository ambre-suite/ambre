# AMBRE -- CONTEXT PANEL: WHICH COMMANDS, IN WHICH ORDER, FOLDED OR OPEN

**Type:** Working note (UX study of the context panel of Prose, Trame and Toile)
**Date:** 2026-12-03. **Code read:** the branch `ccr-41109845-p8922d` on that day.
**Sources read:** each URL below was fetched on 2026-12-03 with curl, unless its row says otherwise.
**Mockup:** research/mockups/shared-chrome.html, whose context panels are drawn from section 6.
The panels were first drawn in a separate proposal page. On 2026-12-03 that page was merged into
the reference mockup and deleted, so every "proposal" below now reads in the reference mockup.

> A working note, and not a specification. It declares no contract row and changes no spec. Two
> sources set the panel today: research/mockups/shared-chrome.html and the verified rows of
> `specs/1-Foundations/ambre-spec-shell.md` and of the Prose feature documents. The audit
> `audits/mockup-comparison-2026-12-02.md` (section 9, rulings 14 and 18, now withdrawn)
> records where the two disagree. The owner decides from this note; the rows follow. They followed
> on 2026-12-03: the shell spec and the Prose feature documents carry them, as `unimplemented`
> rows bound to one roadmap story per application.
>
> This version replaces the first one of the same day. The first version read the vendors through
> search excerpts alone, because the network refused their hosts. This version reads their own
> pages. Section 8 lists the hosts that still refused.
>
> Five rulings of the owner, of 2026-12-03, came after this version and are recorded in it. A Prose
> caret shows the formatting, and the second ruling refines the first: a folded Page section closes
> the panel of the caret (sections 6.1 and 7). The form of each control follows four rules
> (section 6.6). The fourth ruling amends rule 4. The fifth replaces its framed rows with one
> button system (section 6.6).

## 1. METHOD

Each command gets four ratings. Frequency is an estimate: Ambre has no usage data, and section 3
gives the only public measurements found.

| Criterion | Values | How it is set |
| :--- | :--- | :--- |
| Frequency (F) | high, medium, low | estimated from the task of the application, and from what section 4 shows other products put forward |
| Importance when needed (I) | high, medium, low | the cost of not finding the command at the moment it is needed |
| Other reach (R) | the surfaces that already run it | a well-known chord (K), the context bar (B), the context menu (M), a slash command (S), the status bar (T). The command palette reaches every command, so it never counts |
| Applies (A) | always, or the selection kinds it applies to | read from the code of each panel |

Five rules turn the ratings into a place:

1. **Visible = F x I, discounted by R.** With high = 3, medium = 2 and low = 1, a score of 6 or 9
   opens a section near the top. A score of 3 or 4 opens lower down. A score of 2 or less folds.
   Each chord or bar that reaches the command takes one step off.
2. **The panel stays the one home.** A command of the context bar or of the context menu stays a
   control of the panel (`CHROME-150`, `CHROME-208`, `CHROME-209`). So "leave the panel" means
   "fold it". Section 7 gives the verdict on those rows.
3. **Stable positions.** A section keeps its place whatever the selection. A section of fixed height
   comes before a section whose length varies, such as a list of frames.
4. **Progressive disclosure.** A section the user seldom opens folds to its head. A head costs one
   line, so its commands stay one click away and in view.
5. **The fold of each section is an account setting** (ruling of the owner). Today the panel keeps
   the folds in memory, for the session (`crates/ambre-chrome/src/context_panel.rs`). Only the fold
   of the whole panel is an account setting (`SETTINGS-026`).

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

The reference mockup draws the same orders, without Review, Suggestion, Cells and Print. It folds
nothing.

## 3. THE EVIDENCE ON USAGE

### 3.1 Measured

| Finding | Kind | Source |
| :--- | :--- | :--- |
| In Word 2003, Paste, Save, Copy, Undo and Bold made about 32 % of all command use. Paste alone made over 11 %. | measured: every command run by opted-in Word 2003 users, through any surface | Jensen Harris, "No Distaste for Paste (Why the UI, Part 7)", <https://learn.microsoft.com/en-us/archive/blogs/jensenh/no-distaste-for-paste-why-the-ui-part-7> |
| Paste made 15 % of command use in Excel and 12 % in PowerPoint. | measured, same program | the same post |
| Change Font Size ranked 11th in Word 2003, and Accept Change ranked 100th. Beyond the top 10, the curve flattens. | measured, same program | the same post |
| The Paste button got more clicks than any other button, though most users also knew `Ctrl+V` and the context menu. | measured, same program | the same post |
| The program held about 1.3 billion sessions, and 352 million clicks on Word command bars in 90 days. | measured: the size of the sample | Jensen Harris, "Inside Deep Thought (Why the UI, Part 6)", <https://learn.microsoft.com/en-us/archive/blogs/jensenh/inside-deep-thought-why-the-ui-part-6> |
| Superscript, a button the user had to add by hand, got more clicks than 30 % of the buttons of the Formatting toolbar. | measured | Jensen Harris, "Grading On the Curve (Why the UI, Part 8)", <https://learn.microsoft.com/en-us/archive/blogs/jensenh/grading-on-the-curve-why-the-ui-part-8> |
| A card sort with 17 Word users and 9 Excel users placed commands into the proposed tabs. | measured, small sample; Harris gives no figure per tab | Jensen Harris, "1000 Card Pick-Up", <https://learn.microsoft.com/en-us/archive/blogs/jensenh/1000-card-pick-up> |
| In AutoCAD, which has thousands of commands, the largest group of users runs about 31 to 40 of them. | measured; read from a search excerpt, because dl.acm.org refused | Matejka, Li, Grossman, Fitzmaurice, "CommunityCommands", UIST 2009, <https://doi.org/10.1145/1622176.1622214> |
| A static menu was faster than an adaptive one, and most of 27 users preferred a menu they adapt themselves. | measured in a lab; read from a search excerpt | Findlater and McGrenere, "A Comparison of Static, Adaptive, and Adaptable Menus", CHI 2004, <https://doi.org/10.1145/985692.985704> |
| In a field study of 20 Word 2000 users, a personal interface the user chose beat the adaptive menus of Word on navigation and learning. | measured in the field; read from a search excerpt | McGrenere, Baecker, Booth, "An evaluation of a multiple interface design solution for bloated software", CHI 2002, <https://doi.org/10.1145/503376.503401> |

The Office figures date from 2006 and measure desktop Word 2003. No vendor publishes a figure per
panel section. Every frequency in sections 5 and 6 stays an estimate.

### 3.2 Design guidance

| Guidance | Source |
| :--- | :--- |
| Harris states that data alone cannot produce a design: "data + human = design". He promotes features of low use and high value, such as watermarks. | Part 8, above |
| Most people do not click an unlabeled 16x16 icon. Bold, Italic, Center and a few others get many clicks, and the curve falls off after about eight. | Jensen Harris, "Enter the Ribbon", <https://learn.microsoft.com/en-us/archive/blogs/jensenh/enter-the-ribbon> |
| The ribbon is "the one and only place to look" for a command. Word 2003 spread its commands over menus, 31 toolbars and about 20 task panes. | the same post |
| A contextual tab holds the commands of a selected object, and goes away when the object is deselected. The default tabs hold only the commands no object owns. | Jensen Harris, "It's All About Context", <https://learn.microsoft.com/en-us/archive/blogs/jensenh/its-all-about-context> |
| The Home tab comes first and holds the most frequently used commands. Its standard groups are Clipboard, Font, Paragraph and Editing, in that order. | Microsoft, "Ribbons" (Windows desktop design guidelines), <https://learn.microsoft.com/en-us/windows/win32/uxguide/cmd-ribbons> |
| The groups in the centre of a tab get more attention than the leftmost group. Put the most used groups in the most prominent places. | the same page |
| Put frequent contextual commands on context menus and mini-toolbars. Do not put a command only on a contextual tab if users need it without a selection. | the same page |
| Show only the few most important options first, and the rest on request. Everything users need often must show up front. | Jakob Nielsen, "Progressive Disclosure", NN/g, 2006, <https://www.nngroup.com/articles/progressive-disclosure/> |
| An accordion suits content where users need only a few parts. Avoid it when users need most of the content, or when little content remains visible. | Huei-Hsin Wang, "Accordions on Desktop", NN/g, 2023, <https://www.nngroup.com/articles/accordions-on-desktop/> |
| The commands of a context menu must also be available elsewhere in the visible interface. The most used go at the top. | Anna Kaley, "Contextual Menus", NN/g, 2019, <https://www.nngroup.com/articles/contextual-menus/> |
| "Universal" icons are rare: home, print and the magnifying glass for search. Most icons stay ambiguous, so an icon needs a text label. | Aurora Harley, "Icon Usability", NN/g, 2014, <https://www.nngroup.com/articles/icon-usability/> |
| Add an average of 30 % more space for any text. A localized string can need twice the space. | Microsoft, "Localization Guidelines for Your User Interface", <https://learn.microsoft.com/en-us/previous-versions/office/developer/office-xp/aa163857(v=office.10)> |

## 4. THE COMPETITORS, FROM THEIR OWN DOCUMENTATION

Each table reads four questions: where formatting lives, which sections and in which order, what is
folded first, and what changes with the selection. "Not documented" means that the pages reached
do not say, and this note does not guess.

### 4.1 Microsoft Word, desktop and web

| Question | Answer |
| :--- | :--- |
| Where | the ribbon. The Home tab comes first and carries the frequent formatting. Paste is the first big button on its left |
| Sections | Clipboard, Font, Paragraph, then Editing, the standard order of the guidelines. Word adds Styles between Paragraph and Editing |
| Defaults | Word for the web shows a single-line ribbon by default. A command that does not fit goes behind a "More options" button or a drop-down arrow |
| Contextual | a contextual tab appears for a table, a picture or a shape, and goes away on deselection. The mini-toolbar and the context menu repeat frequent commands in place |

Sources:

* the Harris posts and the ribbon guidelines of section 3;
* "Using the single line ribbon in Word for the web",
  <https://support.microsoft.com/en-us/word/using-the-simplified-ribbon-in-word-for-the-web>.

The guidelines do not list Styles. Its place comes from the Word ribbon, not from a fetched page.

### 4.2 Microsoft Excel, desktop and web

| Question | Answer |
| :--- | :--- |
| Where | the ribbon, the Home tab first. The Format Cells dialog holds the rest |
| Sections | the dialog opens on Number, then Alignment, Font, Border, Patterns (Fill in newer versions) and Protection |
| Defaults | every cell starts in the General number format |
| Contextual | the ribbon formats the active cell as it formats a range. Merge Cells is a text control of the Alignment tab, beside Wrap Text |

Sources:

* "Control settings in the Format Cells dialog box",
  <https://learn.microsoft.com/en-us/troubleshoot/microsoft-365-apps/excel/format-cells-settings>;
* "Quick Start: Format a worksheet", the Font and Alignment groups of the Home tab,
  <https://support.microsoft.com/en-us/excel/quick-start-format-a-worksheet>;
* "Use the Simplified Ribbon", the single-line ribbon of the web versions,
  <https://support.microsoft.com/en-us/office/use-the-simplified-ribbon-44bef9c3-295d-4092-b7f0-f471fa629a98>.

### 4.3 Microsoft PowerPoint, the Format pane

| Question | Answer |
| :--- | :--- |
| Where | the Format Shape task pane, beside the slide |
| Sections | two groups, Shape Options and Text Options. Shape Options holds Fill and Line, then Effects, then Size and Properties |
| Defaults | the user expands Fill or Line to see its controls |
| Contextual | the pane follows the selected object |

Sources: "Set text direction and position in a shape or text box in PowerPoint",
<https://support.microsoft.com/en-us/powerpoint/training/set-text-direction-and-position-in-a-shape-or-text-box-in-powerpoint>;
"Format object fill pane", <https://support.microsoft.com/en-au/office/graphics-visuals/format-object-fill-pane>.

### 4.4 Google Docs, Sheets and Slides

| Question | Answer |
| :--- | :--- |
| Where | one toolbar of frequent formatting, and the menus. Docs and Sheets have no formatting sidebar |
| Sections | the Docs toolbar holds the styles, the font, the size, the marks, the colours, the link, the comment, the alignment, the spacing, the lists and the clear formatting |
| Defaults | Slides opens a Format options side panel. Its groups (size and rotation, position, text fitting, drop shadow, reflection) open on a click on their name |
| Contextual | the toolbar shows some options only for a table or an image |

support.google.com redirected every request to a check page on www.google.com, which is not an
allowed host. Each claim comes from the search excerpt of a page:

* "Change how paragraphs and fonts look", <https://support.google.com/docs/answer/1663349>;
* "Create your first document", <https://support.google.com/a/users/answer/9300311>;
* "Insert and arrange text, shapes, and lines", <https://support.google.com/docs/answer/1696521>.

The fold of the Slides groups comes from a third-party guide,
<https://www.customguide.com/google-slides/format-objects>.

### 4.5 Apple Pages

| Question | Answer |
| :--- | :--- |
| Where | the Format sidebar on the right. It "shows formatting options for whatever is selected". The Document sidebar holds orientation, size and margins |
| Sections | the Text tab shows the paragraph style "near the top of the sidebar". Under it, the Style button holds the Font section, the colour, the alignment, the indents and the spacing |
| Defaults | not documented |
| Contextual | with nothing selected, the sidebar shows the Section controls, or the Page controls in a page layout document. Text in a shape or a table adds a Text tab |

Sources:

* "Use sidebars in Pages on Mac", <https://support.apple.com/guide/pages/use-sidebars-tan0870f78aa/mac>;
* "Apply a paragraph style in Pages on Mac",
  <https://support.apple.com/guide/pages/apply-a-paragraph-style-tan2a4a61fcf/mac>;
* "Change how text looks in Pages", <https://support.apple.com/en-us/118123>.

### 4.6 Apple Numbers

| Question | Answer |
| :--- | :--- |
| Where | the Format sidebar, in tabs |
| Sections | the Cell tab holds the Data Format list, the Fill and the Border. The Text tab holds the font, the size, the colour and the style. The Table tab holds the outline and the gridlines |
| Defaults | every cell starts in the Automatic data format |
| Contextual | the same Cell and Text tabs format the selected cells or the whole table |

Sources:

* "Format dates, currency, and more in Numbers on Mac",
  <https://support.apple.com/guide/numbers/format-dates-currency-and-more-tan23393f3a/mac>;
* "Change the look of table text in Numbers on Mac",
  <https://support.apple.com/guide/numbers/change-how-table-text-looks-tanc0d802398/mac>;
* "Change table gridlines and colors in Numbers on Mac",
  <https://support.apple.com/guide/numbers/change-table-grid-colors-tane80651fe1/mac>.

### 4.7 Apple Keynote

| Question | Answer |
| :--- | :--- |
| Where | the Format sidebar, Style tab, for a shape or a text box |
| Sections | Fill, Border, Shadow, Reflection, Opacity |
| Defaults | Fill, Border and Shadow each fold behind a disclosure arrow. A colour well beside Fill picks a preset without opening it |
| Contextual | the Style tab formats one object or several selected objects |

Sources:

* "Fill shapes and text boxes with color or an image in Keynote on Mac",
  <https://support.apple.com/guide/keynote/fill-shapes-text-boxes-color-image-tan754f55080/mac>;
* "Add a reflection or shadow in Keynote on Mac",
  <https://support.apple.com/guide/keynote/add-a-reflection-or-shadow-tan315eaae29/mac>.

### 4.8 Apple Freeform

| Question | Answer |
| :--- | :--- |
| Where | formatting tools over the selection, each opening an inspector |
| Sections | Fill, Stroke, Text, Line Ends, then Connection Line for a connector |
| Defaults | each inspector stays closed until its button is pressed |
| Contextual | Line Ends and Connection Line show only for a line or a connector. Change Shape sits in the context menu |

Source: "Add shapes, lines, or arrows to a Freeform board on Mac",
<https://support.apple.com/guide/freeform/add-a-shape-line-or-arrow-frfm8479c716/mac>.

### 4.9 LibreOffice Writer, Calc and Draw

| Question | Answer |
| :--- | :--- |
| Where | the toolbars, and the Properties deck of the sidebar (`Alt+1`) |
| Sections | the help lists the panels in this order: Style, Character, Table Design, Paragraph, Number Format, Alignment. Number Format and Alignment are the panels of Calc |
| Defaults | the help tells the user to "expand" the Paragraph panel and the Alignment panel, so a panel folds to its head. The fold on first showing is not documented |
| Contextual | each panel shows only for its context. Table Design needs a selected table. The Draw panels are not documented on the pages reached |

Sources:

* "Properties Sidebar", <https://help.libreoffice.org/latest/en-US/text/shared/01/sidebar_properties.html>;
* "Paragraph Panel", <https://help.libreoffice.org/latest/en-US/text/shared/01/sidebar_paragraph_panel.html>;
* "Alignment", <https://help.libreoffice.org/latest/en-US/text/scalc/01/sidebar_alignment.html>.

The Paragraph panel lists the alignment first, then the lists, then the spacing and the indents.

### 4.10 OnlyOffice

| Question | Answer |
| :--- | :--- |
| Where | the Home tab of the top toolbar for frequent formatting, and a right sidebar of settings for the selected object |
| Sections | Shape settings: Fill, Line, Size, Rotation, Wrapping Style. Cell settings: Fill, then the border style. Paragraph settings: the indents, among others |
| Defaults | a "Show advanced settings" link opens a dialog with the rest |
| Contextual | the sidebar shows the settings icon of the selected object kind |

Sources:

* "Insert autoshapes",
  <https://helpcenter.onlyoffice.com/docs/userguides/document-editor/operations-on-objects/insert-autoshapes>;
* "Paragraph indents",
  <https://helpcenter.onlyoffice.com/docs/userguides/document-editor/paragraph-formatting/paragraph-indents>;
* "Adding cell background and borders",
  <https://helpcenter.onlyoffice.com/docs/userguides/spreadsheet-editor/editing-cell-properties/add-borders>.

### 4.11 Zoho Writer and Zoho Sheet

| Question | Answer |
| :--- | :--- |
| Where | Writer: a toolbar and a Format tab. Since 2026, Writer offers a classic interface: a "unified top-band view" with "more contextual groups of tools". Sheet: a Home tab and a Format tab |
| Sections | not documented on the pages reached |
| Defaults | not documented |
| Contextual | Sheet keeps a right side pane for the functions and the conditional formatting rules |

Sources:

* "Zoho Writer New UI", <https://www.zoho.com/writer/journals/zoho-writer-new-ui-interface-update.html>;
* "Switching from Microsoft Excel to Zoho Sheet",
  <https://www.zoho.com/workplace/transition/microsoft-excel-to-zoho-sheet.html>.

Every help page redirects to help.zoho.com, which is not an allowed host.

### 4.12 Figma

| Question | Answer |
| :--- | :--- |
| Where | the properties panel on the right, Design tab |
| Sections | alignment, rotation and position first, then frame size, corner radius, constraints, layout guides, component properties, auto layout, blend modes, text, fill, stroke, effects, export |
| Defaults | an unset property shows its head and an add button, such as "Add stroke" |
| Contextual | with nothing selected, the tab shows the local styles, the canvas background and the page export |

Sources:

* the Figma Learn article on the properties panel, <https://help.figma.com/hc/en-us/articles/360039832014>;
* "Apply and adjust stroke properties",
  <https://help.figma.com/hc/en-us/articles/360049283914-Apply-and-adjust-stroke-properties>.

### 4.13 FigJam

| Question | Answer |
| :--- | :--- |
| Where | a toolbar that opens over the selected object. FigJam has no properties panel |
| Sections | the colour, the shape, the text size and weight, the lists |
| Defaults | none: the toolbar shows only while an object is selected |
| Contextual | for several objects, the selection toolbar offers the six alignments |

Sources: "Apply colors in FigJam", <https://help.figma.com/hc/en-us/articles/1500004291341-Apply-colors-in-FigJam>;
"Visualize information using shapes with text", <https://help.figma.com/hc/en-us/articles/1500004414382>;
"Select, move, and order objects in FigJam", <https://help.figma.com/hc/en-us/articles/1500004292221>.

### 4.14 Miro

| Question | Answer |
| :--- | :--- |
| Where | a context menu that floats over the selection |
| Sections | the shape, the colour, the text size, alignment and style |
| Defaults | not documented |
| Contextual | for several sticky notes, the menu offers Align. Shift hides the menu |

Sources: help.miro.com answered with a bot check (HTTP 403) twice, 30 s apart. Each claim comes
from the search excerpts of "Sticky notes", <https://help.miro.com/hc/en-us/articles/360017572054-Sticky-notes>,
and "Shapes", <https://help.miro.com/hc/en-us/articles/360017730713-Shapes>.

### 4.15 Lucid (Lucidchart)

| Question | Answer |
| :--- | :--- |
| Where | a right panel, and a shape editing bar next to the selection while the right panel is closed |
| Sections | Fill "at the top of the right panel", then Border, then Object (size and rotation), then Arrange (the X and Y position, the distribution) |
| Defaults | rotation hides behind an "Object settings" button of the Object section |
| Contextual | a selection of several shapes adds distribution to Arrange |

Source: "Add and customize shapes in Lucidchart",
<https://help.lucid.co/hc/en-us/articles/16390096079764-Add-and-customize-shapes-in-Lucidchart>.

## 5. WHAT THE COMPETITORS AGREE ON, AND WHERE THEY DISAGREE

| Question | Agreement | Disagreement | This note recommends |
| :--- | :--- | :--- | :--- |
| Paragraph style or font first, in a word processor | Pages and LibreOffice, the two sidebars, put the style first | the Word ribbon puts Font and Paragraph before Styles | style first: a sidebar reads from top to bottom, and the two sidebars agree |
| Lists inside Paragraph | LibreOffice puts the lists right after the alignment; Word groups the lists with the indent steps | Pages puts the bullets under its own control | alignment, lists and steps together, then spacing and indents |
| Number format or font first, in a spreadsheet | the Excel dialog opens on Number; the Numbers Cell tab holds the data format | the Excel ribbon shows Font before Number | number first: it is the property a spreadsheet alone has |
| Format of one cell | Excel, Numbers and OnlyOffice format the active cell as they format a range | none found | one panel for both shapes (ruling of the owner) |
| Merge | Excel puts Merge Cells in the alignment controls | none found | Merge in Cell, after the alignment |
| Geometry first or last, on a board | Lucid, PowerPoint, Keynote and OnlyOffice put fill first and size or position later | Figma puts position first | position last and folded: Toile is "a Miro, not a Figma" (README) |
| Align for several shapes | FigJam and Miro put it on the bar of a multiple selection | Figma puts it at the top of the panel | a section of its own, shown for two elements or more |
| Fold of the details | Keynote, PowerPoint and LibreOffice fold sections behind a head | Google Docs and Sheets have no panel to fold | fold the rare sections, open the frequent ones |

## 6. PROPOSED PANEL PER APPLICATION

Abbreviations of the R column: see section 1. "Today" is the code; "Mockup" is the reference
mockup research/mockups/shared-chrome.html. Every F rating is an estimate.

### 6.1 Prose

| Command | Today | Mockup | F | I | R | A | Score | Placement |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| Suggest changes (mode) | Review, last | absent | low | high | K, T | always | 3 | leaves the panel: the chip of the status bar (ruling) |
| Accept, reject a suggestion | Suggestion section | absent | medium | high | M (palette) | caret in a suggestion | 6 | Suggestion, first, only with the caret in a suggestion (ruling) |
| Paragraph style | Paragraph style | yes | high | high | B, S | text | 9 | first section of text |
| Bold, italic, underline | Text, style row | yes | high | high | K, B, M | text | 9, minus 3 | stays: one icon each |
| Strikethrough, inline code | Text, style row | absent | low | low | K | text | 1 | stays: icons cost no row |
| Font, size | Text | yes | medium | medium | none | text | 4 | open |
| Superscript, subscript | list beside the size | absent | low | medium | K | text | 2 | stays in the size row |
| Colour, highlight | Text | colour alone | medium | medium | none | text | 4 | open |
| Alignment (4 icons) | Paragraph | 3 chips | medium | medium | K | text | 4, minus 1 | open, icon only (ruling) |
| Lists: bulleted, numbered, checklist | one "List" chip | one chip | high | medium | S, B on a phone | text | 6 | a Lists row, right after the alignment |
| Indent steps | Paragraph | absent | medium | low | K (Tab) | text | 2 | beside the lists |
| Line spacing | Paragraph | yes | low | medium | none | text | 2 | open, after the lists |
| Indents (fields) | Paragraph | yes | low | low | none | text | 1 | open, last row of Paragraph |
| Link | Actions | yes | medium | medium | K, B, M | text | 4, minus 3 | Actions, folded |
| Comment | Actions | yes | medium | high | K, B, M | text | 6, minus 3 | Actions, folded |
| Clear formatting | Actions | yes | low | medium | K, M | text | 2, minus 2 | Actions, folded |
| Page format, orientation, margins | Page, Margins | yes | low | medium | none | nothing in focus | 2 | Page, open: nothing competes |
| Default fonts | Default styles | yes | low | high | none | nothing in focus | 3 | open |

The A column reads "text" for a selection of text and for a caret with no selection. A ruling of
the owner of 2026-12-03 gives the caret the panel of a selection (section 7, question 1). Word,
Docs and Pages format at the caret. A second ruling of the same day adds a Page section, folded,
last, to the panel of the caret. The caret sits in a page, and the Document tab of the Pages
sidebar is always there (section 4.5). A selection of text has no Page section.

"Nothing in focus" means that the document holds no caret and no selection. A click in the margin
around the page, outside the text, reaches it and shows the full Page view.

| Selection | Section | Fold | Reason |
| :--- | :--- | :--- | :--- |
| caret in a suggestion | Suggestion | open | ruling of the owner. Accept Change ranked 100th in Word 2003 (section 3.1): rare, so the section shows only when it applies. The sections of text follow it |
| text or caret | Paragraph style | open | Pages shows the style "near the top", and LibreOffice lists Style first. It sets the font and the spacing at once |
| text or caret | Text | open | Bold is in the top five of Word 2003, and Change Font Size ranks 11th (section 3.1). Every sidebar of section 4 shows these controls open |
| text or caret | Paragraph | open | alignment, then lists and indent steps, then line spacing, then the two indents. LibreOffice and Word keep lists next to the alignment or the steps |
| text or caret | Actions | folded | link, comment and clear formatting each have a chord, and an entry of the bar or of the menu. Folded, the section avoids a scroll at a height of 580 px |
| caret, or caret in a suggestion | Page | folded, last | ruling of the owner. The panel shows the context of the caret, and the caret is in a page. The Document tab of Pages is always there |
| nothing in focus | Page | open | format, orientation and the four margins: one object, one section. Pages puts the same three in its Document sidebar |
| nothing in focus | Default styles | open | body and heading fonts. Low frequency, but the panel holds nothing else, and NN/g warns against folds that leave the panel empty |

**Page setup... (ruling of the owner, 2026-12-03).** The command joins the Ambre menu and the
palette. It opens the full Page view: Page and Default styles, both open.

* It opens the context panel when the panel is closed. On a phone, it opens the panel sheet.
* It moves the keyboard focus to the first control of Page. The caret keeps its position.
* Typing, or Escape that gives the focus back to the document, brings back Text and Paragraph.
* It opens no dialog. A dialog would repeat the controls of the panel, against `CHROME-208`.
  Word and Docs use a dialog only because they have no inspector.

### 6.2 Trame

| Command | Today | Mockup | F | I | R | A | Score | Placement |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| Number format | Number (range), Cells (cell) | yes | high | high | B | cell, range | 9, minus 1 | Number, first, both shapes |
| Decimals, fewer and more | Number | count and grouping | medium | medium | none | cell, range | 4 | Number |
| Font, size | Cell | yes | medium | low | none | cell, range | 2 | Cell |
| Bold, italic | Cell, style row | yes | high | medium | K, B, M | cell, range | 6, minus 3 | Cell, icons |
| Underline, strikethrough, text colour | Cell, style row | absent | low | low | K | cell, range | 1 | Cell, icons |
| Fill | Cell | yes | high | medium | B | cell, range | 6, minus 1 | Cell |
| Borders (picker) | Cell | 3 chips | medium | medium | none | cell, range | 4 | Cell |
| Horizontal alignment | Cell | 2 chips | medium | medium | none | cell, range | 4 | Cell, icon only (ruling) |
| Vertical alignment, wrap | Cell | absent | low | medium | none | cell, range | 2 | Cell, one row |
| Merge, unmerge | Actions (range) | Actions | medium | medium | K, B, M | range | 4, minus 3 | Cell, after the alignment |
| Insert or delete rows and columns | Rows and columns (range) | yes | high | medium | M, header menu | cell, range | 6, minus 2 | folded |
| Sort, filter | Sort and filter (range) | yes | medium | medium | B, M | cell, range | 4, minus 2 | folded |
| Filter views | absent | one line each | low | medium | palette | always | 2 | Sort and filter, under its commands |
| Data validation | absent | yes | low | high | M | over a rule | 3, minus 1 | its own section, over a rule or once opened |
| Conditional formatting | absent | one line each | medium | high | M | over a format | 5, minus 1 | its own section, over a format or once opened |
| Comments | absent | yes | medium | medium | M | over a thread | 4, minus 1 | its own section, over a thread or once opened |
| Sheet name | Sheet (cell) | yes | low | low | double click on the tab | always | 1 | Sheet, folded |
| Freeze rows, columns | Freeze (cell) | yes | low | medium | M | always | 2 | Sheet, folded |
| Paper, orientation, margins | Print, folded | absent | low | medium | none | always | 2 | Print, folded |
| Chart; tab colour, locale, calculation | absent | yes | -- | -- | -- | -- | -- | stay absent (`CHROME-324`, `CHROME-325`) |

The same order serves a lone cell and a range. A lone cell is the most frequent selection of a
sheet (estimate). `TRAME-097` already requires the panel to report the style of the active cell.

| Section | Fold | Reason |
| :--- | :--- | :--- |
| Number | open | the Excel dialog opens on Number, and the Numbers Cell tab holds the data format. Only a spreadsheet has the property |
| Cell | open | font, style, fill, borders, alignment, vertical and wrap, then Merge. Excel files Merge Cells under the alignment, beside Wrap Text |
| Rows and columns | folded | frequent, but the context menu and the header menu reach every entry |
| Sort and filter | folded | the context bar and the context menu reach sort and filter. Excel keeps them at the far end of the Home tab. The filter views join it, one line each, as Google Sheets lists them under its filter |
| Data validation | open, shown over a rule | Google Sheets and Excel open validation from a menu, over the selection. A section that shows an empty form over every cell costs a scroll for a rare edit |
| Conditional formatting | open, shown over a format | the same, and Google Sheets lists one line per rule. The scope switches to the whole sheet |
| Comments | open, shown over a thread | a thread belongs to its cell, as the margin of Google Sheets shows. Comment of the cell menu opens the section empty |
| The "+" row | a row with no head, before Sheet | opens each of the three sections hidden. The cell menu reaches the same three |
| Sheet | folded | name and freeze score 1 and 2. The tab renames the sheet, and Excel and Numbers keep the name on the tab |
| Print | folded | rare; keeps `CHROME-225` |

### 6.3 Toile

| Command | Today | Mockup | F | I | R | A | Score | Placement |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| Fill | Appearance | yes | high | medium | B (full picker) | shapes, notes | 6, minus 1 | Appearance, first |
| Stroke width, colour | Appearance | width, dash | medium | low | B | shapes, arrows | 2 | Appearance |
| Corners, opacity | Appearance | corners alone | low | low | none | shapes | 1 | Appearance, last rows |
| Font, size, colour, style | Text | font, vertical align | medium | medium | none | shapes, notes, text | 4 | Text |
| Edit the text | Text, last row | in the bar | high | medium | K (Enter), B, double click | shapes | 6, minus 3 | Text, last row (`CHROME-340`) |
| Align (6 icons), distribute (2 icons) | further rows of Arrange | absent | medium | medium | M | 2 or more | 4, minus 1 | Align, open, two elements or more |
| Duplicate, delete | Arrange | yes | high | medium | K, B, M | any element | 6, minus 3 | Arrange, folded |
| Bring to front, send to back | Arrange | yes | medium | low | K, B, M | any element | 2, minus 3 | Arrange, folded |
| Group, ungroup | Arrange (2 or more) | yes | medium | medium | K, M | 2 or more | 4, minus 2 | Arrange, folded |
| Lock, unlock | Arrange | yes | low | medium | K, B, M | any element | 2, minus 3 | Arrange, folded |
| Position, size, rotation | Position, first | first | low | low | direct drag | one movable shape | 1 | Position, last, folded |
| Arrow stroke, opacity, delete | Connector | absent | medium | low | B, K | arrow | 2 | Connector, open |
| Arrow heads, curved or straight | absent | absent | medium | medium | none | arrow | 4 | missing: the board stores neither |
| Background, grid, snap | Board | yes | low | low | T (grid, snap) | nothing | 1 | Board, open |
| Frames, select one | Frames | yes | medium | medium | none | nothing | 4 | Frames, open |

| Selection | Section | Fold | Reason |
| :--- | :--- | :--- | :--- |
| shapes | Appearance | open | Lucid puts Fill "at the top", and PowerPoint, Keynote, Freeform and OnlyOffice put it first too |
| shapes | Text | open | font, size, colour, style; ends on Edit the text (`CHROME-340`). Freeform shows Text right after Fill and Stroke |
| 2 or more | Align | open | FigJam and Miro offer the alignment for a multiple selection. Placed after Text, the section moves no section above it |
| shapes | Arrange | folded | every row has a chord and an entry of the bar or of the menu. Keynote keeps the arrangement in a tab of its own |
| one shape | Position | folded | a board moves by hand. Lucid, PowerPoint and OnlyOffice put size and position after the style; Figma alone puts it first |
| arrow | Connector | open | the only section of an arrow. Freeform gives a connector its own inspectors |
| nothing | Board | open | fixed height, so it comes before the list |
| nothing | Frames | open | a list of variable length, last |

### 6.4 Departures from the first version

| Change | Reason |
| :--- | :--- |
| Prose Paragraph: lists and indent steps move up, right after the alignment | LibreOffice lists come right after the alignment, and Word groups the lists with the steps. Lists are high frequency, line spacing low |
| Trame Sheet folds | the first version left it open, against its own rule 1: name and freeze score 1 and 2 |
| Toile Align: drawn as a real section, for two elements or more | the first mockup drew a hint row in every shape panel |
| Every reason now cites a competitor page or a measurement | the first version rested on search excerpts |

The other choices of the first version stand: the evidence of section 4 supports them.

### 6.5 What the proposal changes in the spec rows

The chrome spec and the three feature specs carry these changes since 2026-12-03.

| Row | Change it needs |
| :--- | :--- |
| `CHROME-235` | the fold of each section becomes an account setting, beside `SETTINGS-026`, one per application and section |
| `CHROME-163`, `CHROME-253`, `CHROME-319` | Trame shows one order for both shapes, with Number and Cell open over a lone cell |
| `CHROME-163` | "nothing selected shows the page" needs an amendment for Prose. The caret shows the sections of text and a folded Page. The full Page view comes from a click in the margin or from Page setup... (rulings) |
| `CHROME-315`, `CHROME-316` | the header of a lone cell names the cell and the sheet, since the panel shows its format |
| `CHROME-324` | Merge joins Cell, and Actions leaves |
| `CHROME-208`, `CHROME-209` | a control in a folded section counts as a control the panel shows (section 7) |
| `CHROME-337`, `CHROME-341` | Arrange folds, and Align takes the align and distribute rows |
| `PROSE-UI-273`, `PROSE-UI-276` | Review leaves the panel; Suggestion comes first, only with the caret in a suggestion (ruling) |
| `PROSE-UI-293`, `PROSE-UI-294` | Paragraph style comes first, and the List chip becomes a Lists row after the alignment |

### 6.6 The form of a control: ruling of the owner, 2026-12-03

The owner set one rule for the form of each control of the context panel.

1. **Icon alone,** with a tooltip and an `aria-label`, when the icon is an industry convention and
   its group gives the context. Examples: alignment, lists, indents, decimals, orientation.
2. **Dropdown with a visual preview** when the choices are visual. Examples: borders, dashes,
   arrowheads.
3. **Dropdown in text** when the choices are named concepts with no established icon. Examples:
   number formats, fonts, styles.
4. **Text, with the command's icon before the label when the command has one,** when neighbouring
   actions differ only by a direction or an object. Example: insert a row above or below, a column
   left or right. Rule 4 was amended by the owner the same day; the amendment follows.

A clause for a lone action, ruled by the owner the same day: "A lone action takes an icon alone
when its icon is universal (a trash can for Delete, a padlock for Lock); otherwise it takes text."

The same rule holds on a phone, where no tooltip exists. So rule 1 admits only an icon that reads
without a tooltip.

**Amendment of rule 4 (ruling of the owner, 2026-12-03).** The first text of rule 4 read "Text,
with no decorative icon". The icon of rule 4 is a scanning aid, and not a stand-alone signifier.
The label carries the meaning. So only rule 1, an icon alone, needs a universal convention. A row
of text in a lone action follows the same form: its icon leads the label.

* A leading icon gives the rows a steady left edge, and the eye scans that edge.
* The icon is the one that the context menu and the context bar show for the same command.
* The menus of Sheets, of Office and Fluent, and of Material put an icon before the label.

The first application of rule 4 removed these icons by mistake. The mockup shows them again.

**One button system (ruling of the owner, 2026-12-03).** This ruling replaces the framed list of
an earlier ruling of the same day. That ruling drew the action rows of one section as one framed
list, with a divider between rows and the chord in each row. A text action is now the same
component as an icon button of the panel, with a label.

* The text action has the border, the radius, the background and the height of an icon button.
  It has the same hover, pressed and focus states.
* The text action holds the icon of its command (16 px), then the label.
* The width of each button fits its content. The buttons of a section wrap in a flow,
  left-aligned, with a gap of 6 px in both directions. No frame and no divider joins them.
* The button holds no chord. The chord shows in the tooltip, in the context menu and in the
  palette.
* On a phone, the button is at least 44 px high, so the finger has a touch target.

The ruling covers the same rows as the framed list: Prose Actions and Suggestion, the Trame Rows
and columns and Sort and filter, and the Toile Duplicate, Group and Edit the text. The entries of
the Merge menu keep the menu style, as they are menu items. The Toile frames list does not change.

| Reason | Source |
| :--- | :--- |
| The panel has one button grammar. A text action differs from an icon button by its label only | ruling of the owner |
| Separate buttons read as objects. Rows that touch read as a list | ruling of the owner |
| A chord belongs to a menu and a tooltip, not to an inspector button | the owner's reading of Keynote (section 4.7), Figma (section 4.12) and the PowerPoint Format pane (section 4.3) |
| A width that fits the content reads as a button. A row of the full width reads as a list entry | ruling of the owner |
| A chord means nothing on touch | a touch screen takes taps, not chords, as it shows no tooltip (table below) |

**Fallback.** The labels of Trame Rows and columns have uneven lengths, so their flow has a ragged
right edge. If that edge looks disorderly, the six buttons take a grid of two columns of equal
width. Keynote draws its Forward and Backward buttons that way.

**Rule of the longest locale (ruling of the owner, 2026-12-03).** A row of action chips MUST fit
on one line in the longest shipped locale. When the row does not fit, two changes apply.

1. The object label goes above its chips, in a small caption. It leaves the chip labels.
2. A universal action, for example Delete, takes its icon alone. The tooltip and the `aria-label`
   name the object.

Trame Rows and columns is the first case. It holds two groups, each with its caption above:

| Group | Chips | Tooltips |
| :--- | :--- | :--- |
| Row | Above, Below, trash icon | Insert a row above, Insert a row below, Delete row |
| Column | Left, Right, trash icon | Insert a column to the left, Insert a column to the right, Delete column |

German is the longest locale checked. The caption reads Zeile or Spalte, the chips Oberhalb and
Unterhalb, Links and Rechts. The tooltips of the trash icons read Zeile loeschen and Spalte
loeschen. The mockup draws the German labels with the query `?locale=de`. Measured on
2026-12-03 in Chromium through Playwright, at a device scale factor of 1, with a chip area of
255 px in the panel of 284 px:

| Group | English | German |
| :--- | :--- | :--- |
| Row | 191 px, one line | 231 px, one line |
| Column | 169 px, one line | 188 px, one line |

This rule replaces the fallback above for Rows and columns. The flow of each group stays
left-aligned, with a gap of 6 px.

The reasons below hold for the amendment of rule 4 and for the border of each button.

| Reason | Source |
| :--- | :--- |
| Flat interfaces often use weak signifiers. In an eyetracking test, weak signifiers required more user effort than strong ones | Kate Moran, "Flat UI Elements Attract Less Attention and Cause Uncertainty", NN/g, 2017, <https://www.nngroup.com/articles/flat-ui-less-attention-cause-uncertainty/> |
| A touch screen has no hover, so a background on hover never shows on a phone | the same reason as the tooltip row below: the phone gives no pointer to rest on a control |
| Fluent advises menu item icons for the most used items and for items with a standard icon | Microsoft, "Menus and context menus", <https://learn.microsoft.com/en-us/windows/apps/design/controls/menus> |
| Sheets and Material show an icon before the label of a menu item | the Sheets menus come from the product. The Material host refused (section 8) |

| Reason | Source |
| :--- | :--- |
| Google Docs, Sheets and Word on the web keep toolbars of bare icons | section 4.4 for Docs; the Sheets toolbar and the single-line ribbon of section 4.1 come from the products, not from a fetched page |
| An icon without a label is ambiguous, apart from a few universal icons | Harley, NN/g (section 3.2). Harris saw that most people do not click an unlabeled 16x16 icon (section 3.2) |
| The Keynote and Pages inspectors use text buttons. Keynote names the four stacking buttons Forward, Backward, Front and Back | "Layer, group, and lock objects in Keynote on Mac", <https://support.apple.com/guide/keynote/layer-group-and-lock-objects-tan003ee8980/mac> |
| Figma uses icons for visual properties only. Its panel offers "Property labels" to make each property clearer | the Figma properties panel article of section 4.12 |
| A panel of 284 px cannot hold labels that grow 20 to 30 % in French and German | figure of the owner. Microsoft advises 30 % more space on average, and up to twice (section 3.2) |
| No tooltip exists on touch | the mockup shows the tooltip of an icon on a long press only |

Each control of the three panels, read in the mockup on 2026-12-03. "Lone action" marks a row
that the clause above decides. A first reading of this note gave every lone action text; the
clause gives Delete and Lock their icons back.

| Control | Rule | Reason |
| :--- | :--- | :--- |
| Prose: paragraph style | 3 | named styles with no icon. The four chips become one dropdown |
| Prose: font, size, line spacing | 3 | names and numbers |
| Prose: superscript, subscript | 1 | Word and Docs draw both icons. They replace the "Normal" list of the Size row |
| Prose: bold, italic, underline, strikethrough, inline code | 1 | already icons; the Text group gives the context |
| Prose: text colour, highlight | 2, 1 | the swatches preview the colour; the highlighter is a convention |
| Prose: alignment, lists, indent steps | 1 | examples of the ruling |
| Prose: Accept, Reject | 4: text button with its icon | the two differ only by a direction. The check and the cross lead the labels (amendment) |
| Prose: link, comment, clear formatting (Actions) | lone action: text button with its icon | none of the three icons is universal. The tooltip shows the chord (one button system) |
| Prose and Trame: page orientation | 1 | portrait and landscape, a segmented control (ruling) |
| Prose: page format, default styles | 3 | named sizes and fonts |
| Trame: number format | 1 and 3 | the Sheets pattern: currency, percent, fewer and more decimals, then one dropdown of every format (ruling) |
| Trame: font | 3 | named fonts |
| Trame: bold, italic, underline, strikethrough, text colour | 1 | conventions; the Cell group gives the context |
| Trame: fill | 2, 1 | swatches, and the bucket for the full picker |
| Trame: borders | 1 and 2 | one icon opens a grid of eight: all, inner, outer, clear, top, bottom, left, right. A colour and a style follow. This replaces "2 icons + More" (ruling) |
| Trame: horizontal and vertical alignment | 1 | examples of the ruling |
| Trame: text wrapping | 2 | one icon button opens three choices, overflow, wrap and clip, each with its preview, as in Sheets (ruling). It replaces the icon and text chip |
| Trame: merge | 1 | an icon-only split button: arrows converging into a box. A click merges (ruling) |
| Trame: merge horizontally, merge vertically, unmerge | 4: text with its icon | the menu of the split button: the three differ by a direction |
| Trame: rows and columns | 4: text button with its icon; delete: icon | a Row group and a Column group, each with its caption above its chips. Delete takes the trash alone (rule of the longest locale) |
| Trame: sort A to Z, sort Z to A, filter, clear the filter | 4: text button with its icon | each pair differs only by a direction |
| Trame: freeze, paper, print margins | 3 | numbers and named sizes |
| Toile: fill, stroke colour, board background | 2 | swatches preview the colour |
| Toile: board grid | 2 | dots or lines are visual. The dropdown gains a preview of the grid |
| Toile: snap | 3 | a named state |
| Toile: text font; text colour and style | 3; 2 and 1 | as in Trame |
| Toile: Edit the text | lone action: text button with its icon | no universal icon. The tooltip shows the chord Enter (one button system) |
| Toile: align, distribute | 1 | conventions; the Align group gives the context |
| Toile: bring to front, bring forward, send backward, send to back | 1 | four stacked-layer icons in a segmented control, in that order (ruling). A filled square marks the element |
| Toile: delete, lock | lone action: icon | the trash can and the padlock are universal (ruling). Each has a tooltip and an `aria-label` |
| Toile: duplicate, group | lone action: text button with its icon | no universal icon. Keynote names these buttons in text |
| Number fields: margins, indents, stroke width, corners, opacity, position, rotation | none | a field takes a number, not a choice |
| Toile: frames list | none | entries of a list, not controls. The square marks a frame |

The command registry of the mockup holds one icon per command. So the new Merge icon and the new
stacking icons also show in the context bar and in the context menu.

## 7. THE OPEN QUESTIONS, ANSWERED

1. **A lone cell of Trame.** Answered by the owner: a lone cell shows its formatting. Excel,
   Numbers and OnlyOffice format the active cell as a range (section 4). `TRAME-097` already
   requires the panel to report it. The sheet properties move to the folded Sheet section.

   A Prose caret with no selection is the same case, and `CHROME-163` shows the page for it today.
   Answered by the owner on 2026-12-03: the caret shows Paragraph style, Text, Paragraph and
   Actions, as a selection of text does. Word, Docs and Pages apply the formatting at the caret.
   A second ruling of the same day closes that panel with a Page section, folded. The full Page
   view shows while nothing in the document has focus: after a click in the margin, or through
   Page setup... (section 6.1). The mockup draws the states "Caret, no selection" and "Margin
   click". Its Ambre menu also carries the command Page setup... for this view.
2. **Review in every Prose panel.** Answered by the owner on 2026-12-03 (section 6.1).
3. **May a command leave the panel?** No. The verdict below keeps `CHROME-208` and `CHROME-209`, so
   such a command folds and stays.
4. **One fold setting, or one per application?** One per application and per section, stored in
   one account record. A section name such as Text means other controls in Prose and in Toile.
   `CHROME-195` already keeps the fold of the whole panel per application. Findlater and McGrenere
   found that users prefer a menu they adapt themselves (section 3.1).
5. **A test with five users before the rows change?** No, not before. Five users cannot measure a
   frequency: that needs counts over many sessions, as Harris had. A test can check findability:
   can a user find Merge, Freeze or Bring to front in a folded section? The fold is an account
   setting the user reverses, so the rows can change first. Run the test when the panel lands.

**Verdict on `CHROME-208` and `CHROME-209`: keep, with one amendment.**

* NN/g states that the commands of a context menu must also exist in the visible interface. The
  context bar shows only over a selection, and the context menu needs a right click to exist.
* Ambre has no ribbon and no menu bar (`CHROME-159`, `CHROME-160`). The panel alone lists every
  command of a selection in view. The ribbon played that part for Office 2007: "the one and only
  place to look".
* Harris measured that the visible Paste button got more clicks than any other, though a chord
  and the context menu also reached it. A redundant visible control is used.
* On a phone, one panel carries every formatting command (`CHROME-166`). A command that left the
  panel would be lost on a phone, where right click and chords do not exist.
* The cost is length, and a folded section pays it with one line.
* Amendment: state that a control inside a folded section counts as shown. Today "a control the
  context panel shows" reads as visible, so folding Actions or Arrange would break the rows.

## 8. HOSTS THAT STILL REFUSED

| Host | What happened on 2026-12-03 | Effect on this note |
| :--- | :--- | :--- |
| support.google.com | every request after the first redirected to a check page on www.google.com, a host the environment does not allow | Google claims rest on search excerpts (section 4.4) |
| dl.acm.org | HTTP 403 with a bot check page, twice, 30 s apart | the three ACM papers rest on search excerpts (section 3.1) |
| help.miro.com | HTTP 403 with a bot check page, twice, 30 s apart | Miro claims rest on search excerpts (section 4.14) |
| wiki.documentfoundation.org | a proof-of-work bot check that needs a browser | the LibreOffice Draw panels stay undocumented here (section 4.9) |
| help.zoho.com | every help page of www.zoho.com redirects there, and the host is not allowed | the Zoho sections stay thin (section 4.11) |
| www.w3.org, www.sap.com | the proxy refused the host | the growth of translated labels rests on the Microsoft guideline alone (section 6.6) |
| m3.material.io, m2.material.io | the proxy refused the host | the Material menu pattern rests on the product, not on its guideline (section 6.6) |

This note did not work around a bot check.
