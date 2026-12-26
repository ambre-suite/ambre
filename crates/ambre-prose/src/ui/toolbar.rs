//! The format bar's state, published to the chrome
//! (`features/ambre-spec-prose-toolbar.md section 3`).
//!
//! The bar is a DOM element, and this view is what knows where the selection
//! is. It publishes a [`ToolbarState`] and the element renders it. The marks
//! the controls report arrive from the Logic thread with their selection
//! (`PROSE-UI-057`). Nothing here remembers a mark across a selection change
//! (`PROSE-UI-097`).

use ambre_core::index::Span;
use ambre_core::{Commands, Count, StaticKey};
use ambre_core::{Doc, Point, Px, View};

use crate::logic::document::mark::MarkRoot;
use crate::logic::document::rebase;
use crate::logic::layout::run::RunChar;
use crate::message::{ActiveMarks, MarkAction, ProseCommand, StyleCommand, TriState, Words};
use crate::ui::caret::Spot;
use crate::ui::state::ProseUiState;

/// What the format bar shows, rebuilt on every frame from the selection.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ToolbarState {
    /// The top-centre of the selection's first line, on the canvas. `None`
    /// hides the bar (`PROSE-UI-053`).
    pub anchor: Option<Point<Px<View>>>,
    /// What each control reports. `None` until the Logic thread answered for
    /// this very selection.
    pub active: Option<ActiveMarks>,
    /// What the context panel shows: the values of `active`, or those of
    /// the last read while the next one is on its way (`PROSE-UI-409`).
    pub values: Option<crate::message::SelectionValues>,
    /// Whether text is selected, whether or not the bar can be placed or an
    /// Escape dismissed it: the context panel then shows the text.
    pub held: crate::ui::panel::TextSelected,
    /// The picture the alignment controls act on, while one is selected
    /// (`PROSE-UI-494`).
    pub picture: Option<crate::ui::picture_handles::SelectedPicture>,
    /// The table of contents that holds the caret (`PROSE-UI-639`).
    pub contents: Option<crate::ui::panel::ContentsFocus>,
    /// The mode the control of the format copy and the pointer show
    /// (`PROSE-UI-535`).
    pub copying: crate::ui::format_copy::FormatCopy,
}

impl ToolbarState {
    #[must_use]
    pub fn visible(&self) -> bool {
        self.anchor.is_some()
    }
}

/// The field of the format bar a press opened: the address of a link, or
/// the first reply of a comment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarPrompt {
    Link,
    Comment,
}

impl BarPrompt {
    /// The field a command id opens, or `None` for a command that writes at
    /// once.
    #[must_use]
    pub fn of(id: StaticKey<Commands>) -> Option<Self> {
        if id == crate::ui::commands::LINK {
            Some(Self::Link)
        } else if id == crate::ui::commands::COMMENT || id == crate::ui::commands::COMMENT_SELECTION
        {
            Some(Self::Comment)
        } else {
            None
        }
    }
}

/// The state one key of the bar holds in a set of marks.
#[must_use]
pub fn state_of(marks: &ActiveMarks, key: MarkRoot) -> TriState {
    match key {
        MarkRoot::Bold => marks.bold,
        MarkRoot::Italic => marks.italic,
        MarkRoot::Underline => marks.underline,
        MarkRoot::Strike => marks.strikethrough,
        MarkRoot::Code => marks.code,
        MarkRoot::Superscript => marks.superscript,
        MarkRoot::Subscript => marks.subscript,
        _ => TriState::Off,
    }
}

impl ProseUiState {
    /// The bar as it stands: shown over a non-empty selection alone
    /// (`PROSE-UI-053`, `PROSE-UI-100`), unless an Escape dismissed it over
    /// that very selection (`PROSE-UI-164`). It sits at the selection's place
    /// on the canvas as it scrolls and zooms (`PROSE-UI-055`).
    #[must_use]
    pub fn toolbar(&self) -> ToolbarState {
        let Some(selection) = self.selection() else {
            // A caret shows no bar, but the panel reads the marks of the
            // text at the caret.
            let active = self
                .caret_spot()
                .and_then(|spot| {
                    self.marks
                        .as_ref()
                        .filter(|(read, _)| *read == (spot, spot))
                })
                .map(|(_, marks)| marks.clone());
            let values = self.panel_of(active.as_ref());
            return ToolbarState {
                anchor: None,
                values,
                active,
                held: crate::ui::panel::TextSelected::Empty,
                picture: self.selected_picture(),
                contents: self.contents_focus(),
                copying: self.format_copy,
            };
        };
        let active = self
            .marks
            .as_ref()
            .filter(|(read, _)| *read == selection)
            .map(|(_, marks)| marks.clone());
        let anchor = if Some(selection) == self.bar_dismissed {
            None
        } else {
            self.selection_top(selection)
        };
        ToolbarState {
            anchor,
            values: self.panel_of(active.as_ref()),
            active,
            held: crate::ui::panel::TextSelected::Held,
            picture: self.selected_picture(),
            contents: None,
            copying: self.format_copy,
        }
    }

    /// The block of a caret with no selection, in the flow, which the head
    /// of the context panel names (`PROSE-UI-319`). `None` over a selection,
    /// and with nothing in focus (`PROSE-UI-327`).
    #[must_use]
    pub fn caret_paragraph(
        &self,
    ) -> Option<ambre_core::index::Pos<crate::logic::layout::run::Flow>> {
        if self.selection().is_some() {
            return None;
        }
        let cursor = self.cursor.as_ref()?;
        let block = crate::logic::outcome::tree_id(cursor.block_id);
        // A caret in a cell stands at its table's place in the flow
        // (`PROSE-UI-408`).
        self.flow_index(&block).or_else(|| {
            self.shaped
                .tables
                .iter()
                .find(|(_, table)| {
                    table
                        .cells
                        .iter()
                        .any(|cell| cell.blocks.iter().any(|(id, _, _)| *id == block))
                })
                .and_then(|(table, _)| self.flow_index(table))
        })
    }

    /// The words of the selected text, counted as the word count counts
    /// them, which the subtitle of the context panel shows (`CHROME-241`).
    /// `None` with no selection, or for one whose ends the flow of the
    /// layout in force does not hold, such as a table cell.
    #[must_use]
    pub fn selected_words(&self) -> Option<Count<Words>> {
        let ((first, from), (last, to)) = self.selection()?;
        let start = self.flow_index(&crate::logic::outcome::tree_id(first))?;
        let end = self.flow_index(&crate::logic::outcome::tree_id(last))?;
        let words = start
            .through(end)
            .into_iter()
            .filter_map(|at| self.shaped.block(at))
            .map(|layout| {
                let block = crate::logic::outcome::block_id(layout.block_id);
                let text = self.shown_text(block).unwrap_or_default();
                let skip = if block == first { from.to_usize() } else { 0 };
                let chars = text.chars().skip(skip);
                let selected: String = if block == last {
                    chars.take(to.to_usize().saturating_sub(skip)).collect()
                } else {
                    chars.collect()
                };
                crate::logic::document::count::words_in(&selected)
            })
            .fold(Count::<Words>::ZERO, Count::<Words>::plus);
        Some(words)
    }

    /// The read the bar still needs: the selection changed, or the layout
    /// did, since the last one asked. Raising the bar writes nothing and
    /// leaves the selection as it was (`PROSE-UI-099`).
    ///
    /// With nothing in focus, what was read for the last selection is
    /// forgotten, so the next one starts from nothing (`PROSE-UI-097`). The
    /// panel then shows the styles of the document, so they are asked once
    /// for each layout (`PROSE-STYLE-084`).
    pub fn marks_query(&mut self) -> Option<ProseCommand> {
        let Some(selection) = self.marks_spots() else {
            self.marks = None;
            self.marks_asked = None;
            return (self.styles_asked != Some(self.layout_version))
                .then_some(ProseCommand::Style(StyleCommand::ListStyles));
        };
        if self.marks_asked == Some((selection, self.layout_version)) {
            return None;
        }
        // Neither the answer nor the question of another span is this
        // one's: a span left and met again is asked afresh (`PROSE-UI-097`).
        if self
            .marks
            .as_ref()
            .is_some_and(|(read, _)| *read != selection)
        {
            self.marks = None;
        }
        if self
            .marks_asked
            .is_some_and(|(asked, _)| asked != selection)
        {
            self.marks_asked = None;
        }
        let ((a, a_off), (f, f_off)) = selection;
        Some(ProseCommand::ReadMarks {
            anchor: (a, a_off),
            focus: (f, f_off),
        })
    }

    /// The read [`marks_query`](Self::marks_query) answered reached the
    /// channel: it is not asked again for this selection and this layout.
    pub fn marks_sent(&mut self) {
        self.marks_asked = self.marks_spots().map(|s| (s, self.layout_version));
        if self.marks_asked.is_none() {
            self.styles_asked = Some(self.layout_version);
        }
    }

    /// The span whose marks the panel shows: the selection, or the caret
    /// read as an empty span.
    pub(super) fn marks_spots(&self) -> Option<(Spot, Spot)> {
        self.selection()
            .or_else(|| self.caret_spot().map(|spot| (spot, spot)))
    }

    /// The spot of a caret with no selection.
    fn caret_spot(&self) -> Option<Spot> {
        if self.selection().is_some() {
            return None;
        }
        let cursor = self.cursor.as_ref()?;
        Some((cursor.block_id, cursor.offset))
    }

    /// The values the context panel shows (`PROSE-UI-258`, `PROSE-UI-409`).
    #[must_use]
    pub fn panel_values(&self) -> Option<crate::message::SelectionValues> {
        self.toolbar().values
    }

    fn panel_of(&self, active: Option<&ActiveMarks>) -> Option<crate::message::SelectionValues> {
        active
            .map(|marks| marks.values.clone())
            .or_else(|| self.shown_values.clone())
    }

    /// Take the marks the Logic thread read, for the selection it names.
    pub(crate) fn take_marks(&mut self, anchor: Spot, focus: Spot, marks: &ActiveMarks) {
        self.marks = Some(((anchor, focus), marks.clone()));
        self.shown_values = Some(marks.values.clone());
    }

    /// Take the styles of the document, beside the other values the panel
    /// keeps (`PROSE-STYLE-084`).
    pub(crate) fn take_styles(
        &mut self,
        styles: &[crate::message::StyleChoice],
        looks: &[crate::message::StyleLook],
    ) {
        let values = self.shown_values.get_or_insert_default();
        values.styles = styles.to_vec();
        values.looks = looks.to_vec();
    }

    /// The field of the format bar a press of `id` opens: the link or the
    /// comment. `None` for any other id, and with no text selected, since
    /// the field sits under the bar and a thread needs a range
    /// (`PROSE-UI-282`, `PROSE-FEAT-295`).
    #[must_use]
    pub fn prompt(&self, id: StaticKey<Commands>) -> Option<BarPrompt> {
        BarPrompt::of(id).filter(|_| self.toolbar().visible())
    }

    /// Apply or remove one control's formatting over the whole selection
    /// (`PROSE-UI-102`).
    ///
    /// A control reporting on removes the mark. Off and mixed apply it
    /// (`PROSE-UI-103`), and so does a state not read yet. Only a command the
    /// plane declares leaves (`PROSE-UI-098`): one, whatever the number of
    /// blocks, so one undo takes the gesture back (`PROSE-UI-192`). An insert
    /// of the creation bar resolves at the caret, with no selection.
    #[must_use]
    pub fn format(&self, id: StaticKey<Commands>) -> Option<ProseCommand> {
        // A menu row or the palette. The chords take the key's path.
        match id {
            crate::ui::commands::UNDO => return Some(ProseCommand::Undo),
            crate::ui::commands::REDO => return Some(ProseCommand::Redo),
            _ => {}
        }
        if crate::ui::table_write::table_command(id).is_some() {
            // A command of a table writes over the cells it scopes.
            return self.table_edit(id);
        }
        if let Some(command) = self.contents_command(id) {
            return Some(command);
        }
        if let Some(item) = crate::ui::slash::inserted(id) {
            // A command of the creation bar lands after the block the caret
            // sits in, as the slash menu's item does (`CHROME-254`).
            // A header, a footer and a note hold none (`PROSE-UI-610`).
            let block = self.cursor.as_ref()?.block_id;
            return (!self.is_band(block)).then(|| item.resolve(block));
        }
        if let Some(align) = crate::ui::commands::paragraph_align(id) {
            // The selected picture takes the alignment, and the paragraph of
            // the caret beside it stays (`PROSE-UI-494`).
            if let Some(picture) = self.selected_picture() {
                return picture.align_as(align);
            }
            // An alignment needs no range: the caret aligns its own
            // paragraph, as in Google Docs (`CHROME-455`).
            let (anchor, focus) = self.selection_or_caret()?;
            return Some(ProseCommand::SetSelectionParagraph {
                anchor,
                focus,
                style: crate::message::ParagraphStyle {
                    align: Some(align),
                    ..crate::message::ParagraphStyle::default()
                },
            });
        }
        if let Some(level) = crate::ui::commands::heading_level(id) {
            let (anchor, focus) = self.selection_or_caret()?;
            return Some(ProseCommand::ToggleSelectionHeading {
                anchor,
                focus,
                level,
            });
        }
        if id == crate::ui::commands::DROP_CAP {
            return self.drop_cap_toggle();
        }
        let (anchor, focus) = self.selection()?;
        if id == crate::ui::commands::CLEAR_FORMATTING {
            return Some(ProseCommand::ClearSelectionMarks { anchor, focus });
        }
        let key = crate::ui::commands::mark_key(id)?;
        let on = self
            .toolbar()
            .active
            .is_some_and(|m| state_of(&m, key) == TriState::On);
        Some(ProseCommand::FormatSelection {
            anchor,
            focus,
            key: key.key(),
            action: if on {
                MarkAction::Remove
            } else {
                MarkAction::Apply
            },
        })
    }

    /// The two ends of the selection, or the caret twice: what a command of
    /// whole paragraphs writes over.
    fn selection_or_caret(&self) -> Option<(rebase::Place, rebase::Place)> {
        self.selection().or_else(|| {
            let cursor = self.cursor.as_ref()?;
            let spot = (cursor.block_id, cursor.offset);
            Some((spot, spot))
        })
    }

    /// The palette's Drop cap: a dropped letter of three lines over every
    /// paragraph of the selection, or of the caret. It takes the letter off
    /// when the first of them has one (`PROSE-UI-451`).
    fn drop_cap_toggle(&self) -> Option<ProseCommand> {
        use crate::message::{DropCapEdit, DropCapLines, DropCapPlace};
        let (anchor, focus) = self.selection_or_caret()?;
        let on = self
            .run_of(anchor.0)
            .and_then(|run| run.style())
            .is_some_and(|style| style.drop_cap.is_some());
        let edit = if on {
            DropCapEdit {
                place: Some(DropCapPlace::Off),
                ..DropCapEdit::default()
            }
        } else {
            DropCapEdit {
                place: Some(DropCapPlace::Dropped),
                lines: Some(ambre_core::Bounded::<DropCapLines>::of_u8::<3>()),
                ..DropCapEdit::default()
            }
        };
        Some(ProseCommand::SetSelectionDropCap {
            anchor,
            focus,
            edit,
        })
    }

    /// The selected text, when the selection lies in one paragraph. A match
    /// never crosses a paragraph, so a longer selection seeds no search
    /// (`PROSE-UI-594`, `PROSE-FEAT-034`).
    #[must_use]
    pub fn selected_text(&self) -> Option<String> {
        let ((block, start), (last, end)) = self.selection()?;
        if block != last {
            return None;
        }
        let text = self.shown_text(block)?;
        let count = end.len_from(start).to_usize();
        Some(text.chars().skip(start.to_usize()).take(count).collect())
    }

    /// The selection the context panel shows, which a pick copies into its
    /// write (`PROSE-UI-281`).
    ///
    /// A caret inside a word picks the word, as a word processor does: a
    /// colour picked there paints it. A caret elsewhere picks the empty span
    /// at the caret, which a paragraph write still reaches. `None` with
    /// nothing in focus.
    #[must_use]
    pub fn picked_selection(&self) -> Option<crate::ui::panel::PickedSelection> {
        use ambre_core::index::Pos;
        if let Some((anchor, focus)) = self.selection() {
            return Some(crate::ui::panel::PickedSelection { anchor, focus });
        }
        let (block, at) = self.caret_spot()?;
        let caret = crate::ui::panel::PickedSelection {
            anchor: (block, at),
            focus: (block, at),
        };
        let Some(text) = self.shown_text(block) else {
            return Some(caret);
        };
        let chars: Vec<char> = text.chars().collect();
        let in_word = |c: char| c.is_alphanumeric() || matches!(c, '\'' | '\u{2019}' | '-');
        let i = at.to_usize();
        let inside = i > 0
            && chars.get(i - 1).is_some_and(|c| in_word(*c))
            && chars.get(i).is_some_and(|c| in_word(*c));
        if !inside {
            return Some(caret);
        }
        let start = chars
            .get(..i)
            .unwrap_or_default()
            .iter()
            .rposition(|c| !in_word(*c))
            .map_or(0, |p| p + 1);
        let end = chars
            .get(i..)
            .unwrap_or_default()
            .iter()
            .position(|c| !in_word(*c))
            .map_or(chars.len(), |p| i + p);
        Some(crate::ui::panel::PickedSelection {
            anchor: (block, Pos::from_usize(start)),
            focus: (block, Pos::from_usize(end)),
        })
    }

    /// The one command a control of the context panel asks for, over the
    /// selection the write captured at its pick (`PROSE-UI-098`,
    /// `PROSE-UI-281`). Every write over a selection is one command, so one
    /// undo takes it back (`CHROME-173`). A default font needs no selection.
    ///
    /// The view reads none of its own state, so a caret that moved since
    /// the pick changes nothing.
    ///
    /// `None` when the pick held no selection for a write that needs one,
    /// or when the registry has no spelling for the value.
    #[must_use]
    pub fn text_write(&self, write: crate::ui::panel::TextWrite) -> Option<ProseCommand> {
        use crate::ui::panel::{PickedSelection, TextValue};
        let crate::ui::panel::TextWrite { value, selection } = write;
        // The writes that need no selection: a default font, and a style
        // named by its id.
        let value = match value {
            TextValue::DefaultFont(font) => return Some(ProseCommand::SetDefaultFont { font }),
            TextValue::EditStyle { style, edit } => {
                return Some(ProseCommand::Style(StyleCommand::EditStyle { style, edit }));
            }
            TextValue::RenameStyle { style, name } => {
                return Some(ProseCommand::Style(StyleCommand::RenameStyle {
                    style,
                    name,
                }));
            }
            TextValue::DeleteStyle(style) => {
                return Some(ProseCommand::Style(StyleCommand::DeleteStyle { style }));
            }
            TextValue::RestoreStyle(style) => {
                return Some(ProseCommand::Style(StyleCommand::RestoreStyle { style }));
            }
            TextValue::StopReadingStyle => {
                return Some(ProseCommand::Style(StyleCommand::StopReadingStyle));
            }
            TextValue::Picture(picture, align) => return picture.align_as(align),
            TextValue::Contents(block, edit) => return Some(edit.on(block)),
            TextValue::PictureWords(block, edit) => return Some(edit.on(block)),
            TextValue::ReadStyle(style) => {
                return Some(ProseCommand::Style(StyleCommand::ReadStyle { style }));
            }
            TextValue::InStyle(style, value) => {
                let edit = crate::ui::style_list::style_edit_of(*value)?;
                return Some(ProseCommand::Style(StyleCommand::EditStyle { style, edit }));
            }
            other => other,
        };
        let PickedSelection { anchor, focus } = selection?;
        let mark = |root: MarkRoot, raw: Option<String>| {
            let value = match raw {
                Some(raw) => Some(
                    crate::logic::document::mark::validate_value(&root.key(), Some(&raw)).ok()?,
                ),
                None => None,
            };
            Some(ProseCommand::MarkSelection {
                anchor,
                focus,
                key: root.key(),
                value,
            })
        };
        let colour = crate::logic::document::mark::canonical_color;
        match value {
            TextValue::Font(family) => {
                mark(MarkRoot::FontFamily, family.map(|f| f.label().to_owned()))
            }
            TextValue::Size(size) => mark(
                MarkRoot::FontSize,
                size.map(crate::logic::document::mark::canonical_number),
            ),
            TextValue::Colour(rgb) => mark(MarkRoot::Ink, rgb.map(colour)),
            TextValue::Highlight(rgb) => mark(MarkRoot::Highlight, rgb.map(colour)),
            // An empty address takes the link off.
            TextValue::Link(url) => mark(
                MarkRoot::Link,
                url.map(|u| u.as_str().trim().to_owned())
                    .filter(|u| !u.is_empty()),
            ),
            TextValue::Paragraph(style) => Some(ProseCommand::SetSelectionParagraph {
                anchor,
                focus,
                style,
            }),
            TextValue::Kind(kind) => Some(ProseCommand::SetSelectionKind {
                anchor,
                focus,
                kind,
            }),
            TextValue::List(style, marker) => Some(ProseCommand::SetSelectionList {
                anchor,
                focus,
                style,
                marker,
            }),
            TextValue::Named(style) => Some(ProseCommand::SetSelectionStyle {
                anchor,
                focus,
                style,
            }),
            TextValue::Indent(step) => Some(ProseCommand::IndentSelection {
                anchor,
                focus,
                step,
            }),
            TextValue::DropCap(edit) => Some(ProseCommand::SetSelectionDropCap {
                anchor,
                focus,
                edit,
            }),
            TextValue::NewStyle { name, kind } => Some(ProseCommand::Style(
                StyleCommand::CreateStyleFromSelection {
                    anchor,
                    focus,
                    name,
                    kind,
                },
            )),
            TextValue::UpdateStyle => Some(ProseCommand::Style(StyleCommand::UpdateStyleToMatch {
                anchor,
                focus,
            })),
            TextValue::ClearSource(property) => {
                Some(ProseCommand::Style(StyleCommand::ClearSourceProperty {
                    anchor,
                    focus,
                    property,
                }))
            }
            TextValue::CharacterStyle(style) => {
                mark(MarkRoot::CharStyle, style.map(|id| id.as_str().to_owned()))
            }
            TextValue::DefaultFont(..)
            | TextValue::Contents(..)
            | TextValue::PictureWords(..)
            | TextValue::EditStyle { .. }
            | TextValue::RenameStyle { .. }
            | TextValue::DeleteStyle(..)
            | TextValue::RestoreStyle(..)
            | TextValue::StopReadingStyle
            | TextValue::Picture(..)
            | TextValue::InStyle(..)
            | TextValue::ReadStyle(..) => None,
        }
    }

    /// Where a key opens the page menu beside the selection (`CHROME-357`).
    /// The point lies past the right end of the first line it covers, by the
    /// gap of the mockup, at the top of that line. `None` when the layout
    /// holds no line of the selection.
    pub(crate) fn selection_side(&self) -> Option<Point<Px<View>>> {
        let ((start, start_off), (end, end_off)) = self.selection()?;
        let run = self.run_of(start)?;
        let from = self.to_laid(start, start_off);
        let to = if start == end {
            self.to_laid(end, end_off)
        } else {
            run.len().as_end()
        };
        let first = run
            .range_boxes(Span::<RunChar>::new(from, to.max(from)))
            .into_iter()
            .next()?;
        let top = Px::<Doc>::new(first.y0 as f32);
        let corner = Point::new(Px::<Doc>::new(first.x1 as f32), top);
        let at = self.run_to_screen(start, corner)?;
        Some(Point::new(at.x + ambre_commands::shared::MENU_GAP, at.y))
    }

    /// The top-centre of the selection's first line, on the canvas.
    pub(crate) fn selection_top(
        &self,
        ((start, start_off), (end, end_off)): (Spot, Spot),
    ) -> Option<Point<Px<View>>> {
        let run = self.run_of(start)?;
        let from = self.to_laid(start, start_off);
        let to = if start == end {
            self.to_laid(end, end_off)
        } else {
            run.len().as_end()
        };
        let first = run
            .range_boxes(Span::<RunChar>::new(from, to.max(from)))
            .into_iter()
            .next();
        let (x0, x1, y0) = match first {
            Some(part) => (part.x0 as f32, part.x1 as f32, part.y0 as f32),
            // The selection starts at the end of its block: the caret's box.
            None => {
                let caret = run.caret_box_at(from, crate::logic::layout::run::Affinity::Downstream);
                (caret.x0 as f32, caret.x0 as f32, caret.y0 as f32)
            }
        };
        let centre = Point::new(Px::<Doc>::new((x0 + x1) / 2.0), Px::<Doc>::new(y0));
        self.run_to_screen(start, centre)
    }
}
