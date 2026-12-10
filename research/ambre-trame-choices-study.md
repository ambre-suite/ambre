# AMBRE -- TRAME: THREE EDITING CHOICES A RELEASE FIXES

**Type:** Working note (survey of other spreadsheets)
**Date:** 2026-12-10. **Code read:** the branch `ccr-41109845-w16-choices-trame-toile` on that day.
**Sources read:** the Microsoft pages were fetched on 2026-12-10. The Google, LibreOffice and OASIS
rows quote a search excerpt, because the network of the session refused those hosts. Each such row
says so.

> A working note, and not a specification. It answers the three questions that
> `specs/audits/product-choices-2026-12-10.md` section 4.2 files under the
> `A study settles the product choices of Trame a release fixes` (`ambre-roadmap-journal.md`, shipped under MVP).
> The rows it settles cite it.

## 1. METHOD

Each question reads Excel, Google Sheets and LibreOffice Calc. Excel and the OpenDocument format are
the two formats Trame reads and writes, so a behaviour that changes a value across a round trip
weighs more than a habit. The study ran no spreadsheet by hand.

| Key | Source |
| :--- | :--- |
| MS-prec | <https://support.microsoft.com/en-us/office/calculation-operators-and-precedence-in-excel-48be406d-4975-4d31-b2b8-7af9e0e2878a> |
| MS-keys | <https://support.microsoft.com/en-us/office/keyboard-shortcuts-in-excel-1798d9d5-842a-42b8-9c99-9b7213f0040f> |
| MS-status | <https://support.microsoft.com/en-us/office/excel-status-bar-options-6055ecd9-e20f-4a7a-a611-4481bd488c55> |
| LO-ops | <https://help.libreoffice.org/latest/en-US/text/scalc/01/04060199.html> |
| LO-keys | <https://help.libreoffice.org/latest/en-US/text/scalc/04/01020000.html> |
| ODF-formula | <https://docs.oasis-open.org/office/OpenDocument/v1.3/OpenDocument-v1.3-part4-formula.html> |
| GS-keys | <https://support.google.com/docs/answer/181110> |

## 2. THE POWER OPERATOR (`TRAME-037`)

| Product | `=2^3^2` | Source |
| :--- | :--- | :--- |
| Excel | 64, left grouping: "Excel evaluates the operators from left to right" | MS-prec |
| LibreOffice Calc | 64: "^ is left-associative" (search excerpt) | LO-ops |
| OpenFormula | left grouping, in the operator table (search excerpt) | ODF-formula |
| Google Sheets | 512, right grouping, by a secondary source alone | none from Google |

**Answer: group to the left.** Excel, Calc and the OpenFormula standard agree. An xlsx or an
OpenDocument file stores the text of a formula, and the reader evaluates it again. A right grouping
gives another value to the same text on each side of a round trip. Excel and OpenFormula also bind
a prefix minus tighter than `^`, so `=-2^2` reads 4, as Trame already reads it.

## 3. THE NEWLINE IN A CELL (`TRAME-UI-157`)

| Product | Newline | `Ctrl+Enter` | Source |
| :--- | :--- | :--- | :--- |
| Excel, Windows and web | `Alt+Enter` | fills the selection | MS-keys |
| Excel, Mac | `Option+Return` or `Ctrl+Option+Return` | fills the selection | MS-keys |
| LibreOffice Calc | `Ctrl+Enter` (search excerpt) | is the newline; `Alt+Enter` fills | LO-keys |
| Google Sheets | no official row | fills the range | GS-keys |

**Answer: keep `Alt+Enter` alone.** A browser reports the Mac `Option` key as `Alt`, so the one chord
is Excel's on every system. `Ctrl+Enter` keeps Excel's fill of the selection (`TRAME-UI-053`). Calc
swaps the two chords, so Trame cannot follow both.

## 4. AN ARROW IN AN OPEN CELL (`TRAME-UI-159`)

| Product | After a typed entry | After `F2` or a double-click | Source |
| :--- | :--- | :--- | :--- |
| Excel | Enter mode: an arrow commits and moves | Edit mode: an arrow moves the caret; `F2` toggles | MS-status, MS-keys |
| LibreOffice Calc | an arrow commits and moves (search excerpt) | `F2` switches to Edit mode (search excerpt) | LO-keys |
| Google Sheets | reported the same as Excel; no official page | reported the same; no official page | none from Google |

Excel names the two modes in its status bar: Enter mode "appears when you select a cell and start
typing", and Edit mode "when you double-click a cell, or when you press F2" (MS-status).

**Answer: take Excel's two modes.** A session opened by a typed character starts in Enter mode, and
an arrow commits and moves. A session opened by `F2`, a double-click or the formula bar starts in
Edit mode, and an arrow moves the caret. `F2` inside a session toggles the mode. A typed formula
starts in Edit mode, because Excel's arrow there enters a reference, and Trame does not build that
yet.
