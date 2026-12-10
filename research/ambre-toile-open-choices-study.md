# AMBRE -- TOILE: THE OPEN CHOICES A SURVEY READS

**Type:** Working note (survey of other boards, design tools and slide editors)
**Date:** 2026-12-10. **Code read:** the branch `ccr-41109845-w17-choices-trame-toile-v1` on that day.
**Sources read:** a row marked "fetched" quotes a page fetched on 2026-12-10. A row marked "excerpt"
quotes a search excerpt, because the network of the session refused the host. The Miro help host
and MDN refused every fetch.

> A working note, and not a specification. It answers the questions that
> `specs/audits/product-choices-2026-12-10.md` section 4.8 files under the
> `A study settles the open product choices of Toile` Story (`ambre-roadmap.md` V1).
> A settled answer lands in the row it names. An open answer goes to the owner.

## 1. METHOD

Each question reads the products its audit row names: Miro and FigJam first, since Toile is a
board, then Figma, PowerPoint, Keynote and the CSS layout model. The study ran no product by hand,
and no usability test or measure.

An answer is **settled** when the products agree, when a standard forces it, or when one
documented behaviour exists and no source contradicts it. An answer is **open** when the products
split, or when no source documents a behaviour.

## 2. THE SETTLED ANSWERS

| Question | Row | Answer | Evidence |
| :--- | :--- | :--- | :--- |
| toile-autolayout-cross-align | `TOILE-FEAT-038`, `TOILE-FEAT-102` | keep: a child keeps its size at the near edge of the cross axis | Figma starts a child at the near edge and sizes it only when the child is set to fill (FG-auto, FG-layout, fetched) |
| toile-autolayout-cross-align | `TOILE-FEAT-103` | a filling child fills the main axis alone | Figma sets fill on each axis apart (FG-auto, fetched). CSS `flex-grow` acts on the main axis alone (excerpt) |
| toile-autolayout-overflow | `TOILE-FEAT-045` | keep: a child too large overflows at its own size | Figma never shrinks a fixed child, and clipping is an option of the frame (FG-auto, fetched). CSS stops shrinking at the content size (excerpt) |
| toile-embed-wheel | `TOILE-UI-329` | keep: a wheel outside the entered embed pans the board | a browser sends a wheel to the element under the pointer, and an embedded Miro board takes it only under the pointer (excerpt) |
| toile-floating-bar-placement | `TOILE-UI-068`, `TOILE-UI-167`, `TOILE-UI-170` | keep: above the top edge, over the union box, hidden while a move runs | Miro floats its bar above the selection and shows none while an object moves (excerpt) |
| toile-frame-copy-members | `TOILE-132` | a copied frame carries its members | Miro copies a frame with its content (excerpt). No product copies an empty frame |
| toile-group-min-members | `TOILE-055` | keep: a group needs two members | FigJam groups "once you have two or more objects selected" (FJ-group, fetched). Keynote asks for two (excerpt) |
| toile-png-export-dialog-order | `TOILE-IO-199` | with a frame selected, the dialog offers the frame first | Figma exports the selection (FG-export, fetched). FigJam and Miro offer a selection or a frame apart from the board (excerpts) |
| toile-rotate-handle | `TOILE-UI-442` | a single shape wears a rotate handle, and `Shift` snaps it to 15 degrees | PowerPoint (excerpt), Figma (FG-move, fetched) and Miro (excerpt) turn a shape on the canvas. PowerPoint and Figma snap to 15 degrees under `Shift`. Figma keeps an angle field beside it |
| toile-snap-anchor | `TOILE-UI-025`, `TOILE-UI-425` | a moved box snaps its nearest edge or its centre; a resized edge keeps the grid | Figma aligns "the centers and outermost points" (FG-move, fetched). Keynote and PowerPoint guide edges and centres (excerpts) |
| toile-web-embed-consent | `TOILE-300` | keep: once, always, never | Chrome asks "Allow this time", "Allow on every visit" or "Don't allow" (excerpt) |

## 3. THE OPEN QUESTIONS

| Question | Row | What the survey found | Recommendation |
| :--- | :--- | :--- | :--- |
| toile-comment-pin-badge | `TOILE-026`, `TOILE-UI-024` | Figma and Miro show the author and an unread mark, and hide a resolved thread (FG-comment, fetched; Miro excerpt) | the author and an unread mark; a count on a cluster |
| toile-context-menu-disabled-rows | `TOILE-UI-441` | the slide editors dim Group; Apple's guidelines hide an unavailable entry (excerpts) | omit it, as every other entry |
| toile-edit-entry-caret | `TOILE-UI-197` | PowerPoint selects the word under a double-click (excerpt) | the caret at the clicked point |
| toile-find-selection | `TOILE-UI-118` | Miro highlights a match; Figma selects one on a click (FG-find, fetched) | outline while stepping; select on `Enter` or a click |
| toile-floating-bar-contents | `TOILE-UI-171` | Miro's bar offers group and lock (excerpt); FigJam documents neither on its bar | add group and ungroup |
| toile-link-dead-target | `TOILE-295`, `TOILE-064` | Miro says the linked item was deleted when a user follows it (excerpt) | a notice on the follow |
| toile-marquee-live | `TOILE-UI-235` | no product documents its feedback | mark live, select on release |
| toile-presence-live-stroke | `TOILE-UI-217` | no product documents it | keep the live stroke |
| toile-reaction-badge-layout | `TOILE-UI-080` | a FigJam stamp is a board object (FJ-stamp, fetched); no counter is documented | keep one screen size |
| toile-reaction-badges-in-presentation | `TOILE-UI-299` | Miro shows reactions in its presentation mode (excerpt) | keep them shown |
| toile-reaction-chip-order | `TOILE-FEAT-058` | Teams orders by popularity (excerpt); Discord by first use (forum) | by first reaction |
| toile-web-embed-consent | `TOILE-304` | each browser revisits a refusal in a list of site settings (excerpts) | the placeholder and a list |
| toile-web-embed-zoom | `TOILE-UI-413`, `TOILE-UI-414` | FigJam plays a preview inline and offers to maximize it (FJ-embed, fetched); no zoom rule is documented | keep the world size, scaled |
| toile-jump-zoom | `TOILE-UI-116`, `TOILE-113` | the survey of 2026-12-10 did not reach it | none: the question goes back to the owner |

## 4. SOURCES

| Key | Source |
| :--- | :--- |
| FG-auto | <https://help.figma.com/hc/en-us/articles/360040451373> |
| FG-layout | <https://help.figma.com/hc/articles/42031586813719> |
| FG-export | <https://help.figma.com/hc/en-us/articles/360040028114> |
| FG-move | <https://help.figma.com/hc/en-us/articles/360039956914> |
| FG-comment | <https://help.figma.com/hc/en-us/articles/360041547593> |
| FG-find | <https://help.figma.com/hc/en-us/articles/9141292269847> |
| FJ-group | <https://help.figma.com/hc/en-us/articles/1500004414962> |
| FJ-stamp | <https://help.figma.com/hc/en-us/articles/1500004290981> |
| FJ-embed | <https://help.figma.com/hc/en-us/articles/4414079911575> |
