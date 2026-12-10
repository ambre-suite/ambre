# AMBRE -- TOILE: FIVE BOARD CHOICES A RELEASE FIXES

**Type:** Working note (survey of other boards and slide editors)
**Date:** 2026-12-10. **Code read:** the branch `ccr-41109845-w16-choices-trame-toile` on that day.
**Sources read:** each page below was fetched on 2026-12-10, unless its row says "search excerpt".
The network of the session refused the Miro, Adobe and Inkscape help hosts.

> A working note, and not a specification. It answers the five questions that
> `specs/audits/product-choices-2026-12-10.md` section 4.3 files under the
> `A study settles the product choices of Toile a release fixes` (`ambre-roadmap-journal.md`, shipped under MVP).
> Three answers settle their rows, which cite this note. Two found no common practice, and the
> owner ruled them on 2026-12-10.

## 1. THE ARROW NUDGE ON A SNAPPING BOARD (`TOILE-UI-426`) -- RULED BY THE OWNER

| Product | Arrow | Modifier | Source |
| :--- | :--- | :--- | :--- |
| Figma | 1 unit | `Shift`: 10 units | <https://help.figma.com/hc/en-us/articles/360039956914> |
| Keynote | 1 point | `Shift`: 10 points | <https://support.apple.com/guide/keynote/tanb46504b79/mac> |
| Miro | a step | `Shift`: "move an object further" (search excerpt) | <https://help.miro.com/hc/articles/11997028019858> |
| PowerPoint, Windows | the grid step under snap | `Ctrl`: the fine step, a forum answer of an MVP | <https://learn.microsoft.com/en-us/answers/questions/4924561/moving-objects-in-powerpoint-2016> |

PowerPoint moves an arrow to the grid under snap, as Toile does. Every product that documents
`Shift` makes it the larger step, and Toile makes it the finer one under snap. No product makes the
fine step `Shift`. The owner ruled on 2026-12-10: an arrow reaches the next grid line, `Shift` ten
lines, and `Ctrl` one unit. `Alt` is no chord, since `Alt+Left` goes back in the browser.

## 2. THE STYLE OF A BOOLEAN RESULT (`TOILE-FEAT-034`) -- RULED BY THE OWNER

| Product | Union, intersect, exclude | Subtract | Source |
| :--- | :--- | :--- | :--- |
| Figma | the top layer | the bottom layer | <https://help.figma.com/hc/en-us/articles/360039957534> |
| Illustrator | the frontmost object (search excerpt) | the backmost object | helpx.adobe.com, Pathfinder effects |
| PowerPoint | the primary shape, which third-party guides name the first selected | the same | <https://learn.microsoft.com/en-us/office/vba/api/powerpoint.shaperange.mergeshapes> |
| Inkscape | the bottom object (search excerpt) | the same | inkscape-manuals.readthedocs.io, boolean operations |

The suites split three ways. The owner ruled the rule of Figma on 2026-12-10: the top source keeps
its style, and a subtraction keeps the style of its subject. A Toile subtraction cuts the first
selected shape, so the subject stands where Figma reads the bottom layer.

## 3. ESCAPE IN A GROUP (`TOILE-UI-239`) -- SETTLED

Figma clears the whole selection on `Escape`, and selects the parent on `Shift+Enter`: "To clear
your selection entirely: ... Esc" (<https://help.figma.com/hc/en-us/articles/360040449873>).
PowerPoint, Keynote, Miro and FigJam document no `Escape` in a group.

**Answer: keep one press that leaves the scope and clears the selection.** It is the one documented
behaviour, and a user who wants the parent has a chord of its own.

## 4. WHERE THE SNAP LIVES (`TOILE-UI-427`, `TOILE-UI-434`) -- SETTLED

PowerPoint stores the snap in the file: `snapToGrid` "specifies whether objects should snap to
underlying presentation grid"
(<https://learn.microsoft.com/en-us/dotnet/api/documentformat.openxml.presentation.commonslideviewproperties.snaptogrid>).
A Miro moderator states that showing the grid is a preference of each user (search excerpt,
community.miro.com). No source was found for FigJam, Google Slides or Keynote.

**Answer: keep the snap a register of the board, and the user switch beside it.** The board snap
follows PowerPoint, and the switch of each user follows the grid view of Miro.

## 5. ONE FINGER ON THE EMPTY BOARD (`TOILE-UI-378`) -- SETTLED

| Product | One finger drag | Selection box | Source |
| :--- | :--- | :--- | :--- |
| FigJam, iPad | pans | a long press, then a drag | <https://help.figma.com/hc/en-us/articles/4502073572247> |
| Miro, tablet | pans (search excerpt) | a long tap, then a drag | <https://help.miro.com/hc/articles/360017731633> |
| Freeform, iPad | not stated | a touch and hold, then a drag | <https://support.apple.com/guide/ipad/position-items-on-a-board-ipad0b4f22b0/ipados> |

**Answer: keep the pan.** The two whiteboards that document it pan on one finger, and draw a box
after a long press.
