//! The command entry points: a typed command in, an outcome out, and the
//! match that routes each command to its handler
//! (`features/ambre-spec-prose-engine.md`).

use super::state::ProseState;
use super::{bands, catchup, conversion, suggestions};
use crate::logic::outcome::{ProseOutcome, tree_id};
use crate::message::HeldMarks;
use crate::message::ProseImport;
use crate::message::{
    FindCommand, ProseCommand, ProseEvent, ProseRefusal, SpellingCommand, StyleCommand,
    TableBorders,
};
use ambre_bus::interop::InteropRequest;
use ambre_core::{HistoryStep, StepDirection};

impl ProseState {
    // -- command dispatch --------------------------------------------------

    /// The one entry point a mutation reaches the document through
    /// (`PROSE-FEAT-005`).
    ///
    /// Every arm answers with a value; none of them sends (`PROSE-024`). A
    /// command that wrote nothing exports no delta (`PROSE-047`), because the
    /// export reads the version vector and finds it unchanged.
    pub fn handle_command(&mut self, command: ProseCommand) -> ProseOutcome {
        // The handlers refuse by reason alone. The command that drew the
        // refusal is known here and nowhere deeper, so the name is written in
        // on the way out (`PROSE-105`).
        let refused = command.name();
        self.catchup.predicting = catchup::Prediction::drawn_by(&command);
        let mut outcome = self.dispatch(command).named(refused);
        self.catchup.predicting = catchup::Prediction::None;
        self.report_style(&mut outcome);
        self.report_history(&mut outcome);
        outcome
    }

    /// Tell the chrome what the history holds, after a command that wrote
    /// (`UNDO-006`). A command that wrote nothing exports no delta, and so
    /// sends no refresh (`UNDO-009`).
    pub(super) fn report_history(&self, outcome: &mut ProseOutcome) {
        if outcome.update.is_some() {
            outcome.display.push(ProseEvent::UndoState {
                undo: self.history.can_undo(),
                redo: self.history.can_redo(),
            });
        }
    }

    /// Tell the open edit view of a style what a write left of it
    /// (`PROSE-STYLE-083`). Its own edits already answered the values.
    pub(super) fn report_style(&mut self, outcome: &mut ProseOutcome) {
        if outcome.update.is_none() {
            return;
        }
        match (super::styles::shown_in(outcome), self.shown_style.as_mut()) {
            (Some(now), Some(shown)) if now.style == shown.style => *shown = now,
            _ => outcome.display.extend(self.reread_shown_style()),
        }
    }

    /// [`handle_command`](Self::handle_command) for a command the view sent
    /// (`features/ambre-spec-prose-text-editing.md section 3`).
    ///
    /// The view's positions lag behind the changes it had not seen when it
    /// sent the command, so the command is caught up with them first. What
    /// the document did differently from what the view drew is told back.
    pub fn handle_view_command(&mut self, command: ProseCommand) -> ProseOutcome {
        let refused = command.name();
        let command = match self.catch_up(command) {
            Ok(command) => command,
            Err(outcome) => return outcome,
        };
        let mut outcome = self.dispatch(command).named(refused);
        self.settle(&mut outcome);
        self.report_style(&mut outcome);
        self.report_history(&mut outcome);
        outcome
    }

    /// Answer a write of the view that the role gate took: nothing is
    /// written, and the view takes back what it drew (`BUS-051`).
    pub fn refuse_view_command(&mut self, command: ProseCommand) -> ProseOutcome {
        let mut outcome = match self.catch_up(command) {
            Ok(_) => ProseOutcome::nothing(),
            Err(outcome) => outcome,
        };
        self.settle(&mut outcome);
        outcome
    }

    /// Dispatch `command`, after the running conversion landed when the
    /// command writes the document (`PROSE-IO-100`). A command that writes
    /// nothing is served between two slices (`PROSE-IO-101`).
    fn dispatch(&mut self, command: ProseCommand) -> ProseOutcome {
        let landed = if command.is_mutating() {
            self.land_conversion()
        } else {
            None
        };
        let outcome = self.dispatch_command(command);
        self.carry_landed(landed, outcome)
    }

    fn dispatch_command(&mut self, command: ProseCommand) -> ProseOutcome {
        if self.edit_mode == crate::message::EditMode::Suggesting {
            // The person typed text, and it stays text: they asked for no
            // command, so there is none to refuse (`PROSE-FEAT-456`).
            if matches!(command, ProseCommand::StartTypedList { .. }) {
                return ProseOutcome::nothing();
            }
            if !suggestions::passes_while_suggesting(&command) {
                return ProseOutcome::refused(ProseRefusal::NotWhileSuggesting);
            }
            match command {
                ProseCommand::InsertText {
                    block_id,
                    pos,
                    text,
                } => {
                    let held = HeldMarks::default();
                    return self.suggest_insert(&tree_id(block_id), pos, &text, held);
                }
                ProseCommand::InsertHeld {
                    block_id,
                    pos,
                    text,
                    held,
                } => return self.suggest_insert(&tree_id(block_id), pos, &text, held),
                ProseCommand::DeleteText { block_id, range } => {
                    let block = tree_id(block_id);
                    return self.suggest_delete((block, range.start), (block, range.end));
                }
                ProseCommand::DeleteRange { anchor, focus } => {
                    return self.suggest_delete(
                        (tree_id(anchor.0), anchor.1),
                        (tree_id(focus.0), focus.1),
                    );
                }
                // A paragraph mark is no text a suggestion can cover.
                ProseCommand::JoinBlock { .. } => return ProseOutcome::nothing(),
                _ => {}
            }
        }
        match command {
            // Answered by `catch_up` before dispatch.
            ProseCommand::Sync { .. } => ProseOutcome::nothing(),
            ProseCommand::ShowPages { first, last } => self.show_pages(first, last),
            ProseCommand::ShowBlock { block_id } => self.show_block(&tree_id(block_id)),
            ProseCommand::FlowWidth { width, anchor } => self.set_flow_width(width, anchor),
            ProseCommand::InsertText {
                block_id,
                pos,
                text,
            } => self.insert_text(&tree_id(block_id), pos, &text, HeldMarks::default()),
            ProseCommand::InsertHeld {
                block_id,
                pos,
                text,
                held,
            } => self.insert_text(&tree_id(block_id), pos, &text, held),
            ProseCommand::DeleteText { block_id, range } => {
                self.delete_text(&tree_id(block_id), range)
            }
            ProseCommand::DeleteRange { anchor, focus } => {
                self.delete_range((tree_id(anchor.0), anchor.1), (tree_id(focus.0), focus.1))
            }
            ProseCommand::JoinBlock {
                block_id,
                pos,
                side,
            } => self.join_block(tree_id(block_id), pos, side),
            ProseCommand::Typeset(typeset) => self.typeset(&typeset),
            ProseCommand::SplitBlock { block_id, pos } => self.split_block(&tree_id(block_id), pos),
            ProseCommand::InsertBlock {
                parent_id,
                after_id,
                init,
                style_id,
            } => self.insert_block(
                parent_id.map(tree_id),
                after_id.map(tree_id),
                &init,
                style_id.as_ref(),
            ),
            ProseCommand::DeleteBlock { block_id } => self.delete_block(&tree_id(block_id)),
            ProseCommand::MoveBlock {
                block_id,
                new_parent,
                after_id,
            } => self.move_block(
                &tree_id(block_id),
                new_parent.map(tree_id),
                after_id.map(tree_id),
            ),
            ProseCommand::SetHeadingLevel { block_id, level } => {
                self.set_heading_level(&tree_id(block_id), level)
            }
            ProseCommand::SetListStyle { block_id, style } => {
                self.set_list_style(&tree_id(block_id), style)
            }
            ProseCommand::StartTypedList { block_id, marker } => {
                self.start_typed_list(&tree_id(block_id), marker)
            }
            ProseCommand::IndentList { block_id } => self.indent_list(&tree_id(block_id)),
            ProseCommand::UnindentList { block_id } => self.unindent_list(&tree_id(block_id)),
            ProseCommand::SetCodeLang { block_id, lang } => {
                self.set_code_lang(&tree_id(block_id), lang.as_ref())
            }
            ProseCommand::SetParagraphStyle { block_id, style } => {
                self.set_paragraph_style(&tree_id(block_id), &style)
            }
            ProseCommand::SetTabStop { block_id, from, to } => {
                self.set_tab_stop(&tree_id(block_id), from, to)
            }
            ProseCommand::InsertTable {
                parent_id,
                after_id,
                rows,
                cols,
            } => self.insert_table(parent_id.map(tree_id), after_id.map(tree_id), rows, cols),
            ProseCommand::ResizeTableCol {
                table_id,
                col_index,
                width,
            } => self.resize_table_col(&tree_id(table_id), col_index, width),
            ProseCommand::MergeTableCells {
                table_id,
                start,
                end,
                mode,
            } => self.merge_table_cells(&tree_id(table_id), start, end, mode),
            ProseCommand::UnmergeTableCell { cell_id } => {
                self.unmerge_table_cell(&tree_id(cell_id))
            }
            ProseCommand::FormatTableCells {
                table_id,
                start,
                end,
                format,
            } => self.format_table_cells(&tree_id(table_id), start, end, format),
            ProseCommand::InsertTableLines {
                table_id,
                start,
                end,
                side,
            } => self.insert_table_lines(&tree_id(table_id), start, end, side),
            ProseCommand::DeleteTableLines {
                table_id,
                start,
                end,
                axis,
            } => self.delete_table_lines(&tree_id(table_id), start, end, axis),
            ProseCommand::PickTable {
                after_id,
                rows,
                cols,
            } => self.pick_table(&tree_id(after_id), rows, cols),
            ProseCommand::DeleteTable { table_id } => self.delete_table(&tree_id(table_id)),
            ProseCommand::ClearTableCells {
                table_id,
                start,
                end,
            } => self.clear_table_cells(&tree_id(table_id), start, end),
            ProseCommand::SizeTableCols {
                table_id,
                first,
                last,
                size,
            } => self.size_table_cols(&tree_id(table_id), first, last, size),
            ProseCommand::ResizeTableRows {
                table_id,
                first,
                last,
                height,
            } => self.resize_table_rows(&tree_id(table_id), first, last, height),
            ProseCommand::SetTableWidth { table_id, width } => {
                self.set_table_width(&tree_id(table_id), width)
            }
            ProseCommand::SetTablePlace { table_id, place } => {
                self.set_table_place(&tree_id(table_id), place)
            }
            ProseCommand::RepeatHeaderRows { table_id, through } => {
                self.repeat_header_rows(&tree_id(table_id), through)
            }
            ProseCommand::DrawTableBorders(TableBorders {
                table_id,
                start,
                end,
                preset,
                pen,
            }) => self.draw_table_borders(&tree_id(table_id), start, end, preset, pen),
            ProseCommand::StepTableCell { cell_id, direction } => {
                self.step_table_cell(&tree_id(cell_id), direction)
            }
            ProseCommand::InsertToc {
                parent_id,
                after_id,
                max_level,
                numbered,
            } => self.insert_toc(
                parent_id.map(tree_id),
                after_id.map(tree_id),
                max_level,
                numbered,
            ),
            ProseCommand::UpdateTocConfig {
                block_id,
                max_level,
                numbered,
            } => self.update_toc_config(&tree_id(block_id), max_level, numbered),
            ProseCommand::InsertImageFile {
                parent_id,
                after_id,
                data,
                alt,
            } => self.insert_image_file(parent_id.map(tree_id), after_id.map(tree_id), &data, alt),
            ProseCommand::InsertPictures { place, files } => self.insert_pictures(place, files),
            ProseCommand::ResizeImage {
                block_id,
                size,
                lock_aspect,
            } => self.resize_image(&tree_id(block_id), size, lock_aspect),
            ProseCommand::SetImageAlign { block_id, align } => {
                self.set_image_align(&tree_id(block_id), align)
            }
            ProseCommand::SetImageWrap { block_id, wrap } => {
                self.set_image_wrap(&tree_id(block_id), wrap)
            }
            ProseCommand::SetImageDistance { block_id, distance } => {
                self.set_image_distance(&tree_id(block_id), distance)
            }
            ProseCommand::SetEveryPage { edit } => self.set_every_page(edit),
            ProseCommand::InsertBreak {
                block_id,
                pos,
                kind,
            } => self.insert_break(&tree_id(block_id), pos, kind),
            ProseCommand::SetSection { block_id, edit } => {
                self.set_section(&tree_id(block_id), edit)
            }
            ProseCommand::SetImageAlt { block_id, alt } => {
                self.set_image_alt(&tree_id(block_id), &alt)
            }
            ProseCommand::SetImageCaption { block_id, caption } => {
                self.set_image_caption(&tree_id(block_id), &caption)
            }
            ProseCommand::RetryImageLoad { block_id } => self.retry_image_load(&tree_id(block_id)),
            ProseCommand::CountWords => self.count_words(),
            ProseCommand::CountSelection { selection } => {
                self.selection_counted(selection, selection)
            }
            ProseCommand::ReadMarks { anchor, focus } => self.read_marks(anchor, focus),
            ProseCommand::Style(StyleCommand::ListStyles) => self.list_styles(),
            ProseCommand::ReadBlockKind { block_id } => {
                ProseOutcome::display_only(vec![ProseEvent::BlockKind {
                    block_id,
                    seat: self.seat_of(&block_id),
                }])
            }
            ProseCommand::CopyRange {
                ticket,
                anchor,
                focus,
            } => self.copy_range(ticket, anchor, focus),
            ProseCommand::CopyPicture(ticket, block) => self.copy_picture(ticket, block),
            ProseCommand::Paste {
                at,
                over,
                text,
                html,
                payload,
                held,
            } => {
                // The HTML half waits on the markup module, which the Logic
                // dispatcher loads first (`handle_conversion`). A caller that
                // reaches this arm with no blocks read pastes the text.
                let _ = html;
                let read = self
                    .converted
                    .take()
                    .and_then(conversion::ConvertedInput::html)
                    .unwrap_or_default();
                let at = (tree_id(at.0), at.1);
                let over = over.map(|end| (tree_id(end.0), end.1));
                self.paste(at, over, (&text, held), read, payload.as_ref())
            }
            ProseCommand::ToggleSelectionMark { anchor, focus, key } => {
                self.toggle_selection_mark(anchor, focus, &key)
            }
            ProseCommand::SetHeaderEnabled { shown } => {
                self.set_side_enabled(bands::Side::Header, shown)
            }
            ProseCommand::SetFooterEnabled { shown } => {
                self.set_side_enabled(bands::Side::Footer, shown)
            }
            ProseCommand::SetDifferentFirstPage { first_page } => {
                self.set_different_first_page(first_page)
            }
            ProseCommand::InsertHeaderField {
                part,
                field,
                target,
                pos,
            } => self.insert_field((bands::Side::Header, part), field, target, pos),
            ProseCommand::InsertFooterField {
                part,
                field,
                target,
                pos,
            } => self.insert_field((bands::Side::Footer, part), field, target, pos),
            ProseCommand::SetBandAlign { block_id, align } => {
                self.set_band_align(&tree_id(block_id), align)
            }
            ProseCommand::InsertPageNumber { part, target } => {
                self.insert_page_number(part, target)
            }
            ProseCommand::SetDocumentName { name } => {
                // The next layout draws it, for the name is part of what a
                // layout is computed from.
                self.document_name = name;
                ProseOutcome::nothing()
            }
            ProseCommand::StampModified { now } => self.stamp_modified(now),
            ProseCommand::SetDocumentLocale { locale } => self.set_document_locale(&locale),
            ProseCommand::SeedDocumentLocale { locale } => self.seed_document_locale(&locale),
            ProseCommand::SetPageFormat { format } => self.set_page_format(format),
            ProseCommand::ClearSelectionMarks { anchor, focus } => {
                self.clear_selection_marks(anchor, focus)
            }
            ProseCommand::MarkSelection {
                anchor,
                focus,
                key,
                value,
            } => self.mark_selection(anchor, focus, &key, value.as_ref()),
            ProseCommand::SetSelectionParagraph {
                anchor,
                focus,
                style,
            } => self.set_selection_paragraph(anchor, focus, &style),
            ProseCommand::SetSelectionDropCap {
                anchor,
                focus,
                edit,
            } => self.set_selection_drop_cap(anchor, focus, &edit),
            ProseCommand::SetSelectionCase {
                anchor,
                focus,
                step,
            } => self.set_selection_case(anchor, focus, step),
            ProseCommand::SetSelectionKind {
                anchor,
                focus,
                kind,
            } => self.set_selection_kind(anchor, focus, kind),
            ProseCommand::ToggleSelectionHeading {
                anchor,
                focus,
                level,
            } => self.toggle_selection_heading(anchor, focus, level),
            ProseCommand::SetSelectionList {
                anchor,
                focus,
                edit,
            } => self.set_selection_list(anchor, focus, edit),
            ProseCommand::SetSelectionStyle {
                anchor,
                focus,
                style,
            } => self.set_selection_style(anchor, focus, &style),
            ProseCommand::Style(StyleCommand::CreateStyleFromSelection {
                anchor,
                focus,
                name,
                kind,
            }) => self.create_style_from_selection(anchor, focus, &name, kind),
            ProseCommand::Style(StyleCommand::EditStyle { style, edit }) => {
                let outcome = self.edit_style(&style, &edit);
                self.with_style_values(outcome, &style)
            }
            ProseCommand::CopyFormat {
                anchor,
                focus,
                step,
            } => self.copy_format(anchor, focus, step),
            ProseCommand::Style(StyleCommand::UpdateStyleToMatch { anchor, focus }) => {
                self.update_style_to_match(anchor, focus)
            }
            ProseCommand::Style(StyleCommand::RenameStyle { style, name }) => {
                let outcome = self.rename_style(&style, &name);
                self.with_style_values(outcome, &style)
            }
            ProseCommand::Style(StyleCommand::ReadStyle { style }) => {
                let out = self.read_style(&style);
                self.shown_style = super::styles::shown_in(&out);
                out
            }
            ProseCommand::Style(StyleCommand::StopReadingStyle) => {
                self.shown_style = None;
                ProseOutcome::nothing()
            }
            ProseCommand::Style(StyleCommand::ClearSourceProperty {
                anchor,
                focus,
                properties,
            }) => self.clear_source_properties(anchor, focus, &properties),
            ProseCommand::Style(StyleCommand::DeleteStyle { style }) => {
                // The edit view of a style closes as it deletes it.
                if self.shown_style.as_ref().is_some_and(|s| s.style == style) {
                    self.shown_style = None;
                }
                self.delete_style(&style)
            }
            ProseCommand::Style(StyleCommand::RestoreStyle { style }) => self.restore_style(&style),
            ProseCommand::IndentSelection {
                anchor,
                focus,
                step,
            } => self.indent_selection(anchor, focus, step),
            ProseCommand::MoveSelection {
                anchor,
                focus,
                step,
            } => self.move_selection(anchor, focus, step),
            ProseCommand::DeleteBlocks { anchor, focus } => self.delete_blocks(anchor, focus),
            ProseCommand::SetDefaultFont { font } => self.set_default_font(font),
            ProseCommand::SeedNewDocument => self.seed_new_document(),
            ProseCommand::Find(FindCommand::FindStart { query }) => self.find_start(query),
            ProseCommand::Find(FindCommand::FindNext) => self.find_step(StepDirection::Forward),
            ProseCommand::Find(FindCommand::FindPrev) => self.find_step(StepDirection::Backward),
            ProseCommand::Find(FindCommand::FindClose) => self.find_close(),
            ProseCommand::Find(FindCommand::ReplaceOne { replacement }) => {
                self.replace_one(&replacement)
            }
            ProseCommand::Find(FindCommand::ReplaceAll { replacement }) => {
                self.replace_all(&replacement)
            }
            ProseCommand::Spelling(SpellingCommand::SuggestSpelling { block_id, range }) => {
                self.suggest_spelling((block_id, range), (block_id, range))
            }
            ProseCommand::Spelling(SpellingCommand::CorrectSpelling {
                block_id,
                range,
                replacement,
            }) => self.correct_spelling(block_id, range, &replacement),
            ProseCommand::Spelling(SpellingCommand::IgnoreSpelling { block_id, range }) => {
                self.ignore_spelling(block_id, range)
            }
            // The Logic dispatcher writes the word into the reader's
            // settings before the document sees the command, so the document
            // itself does nothing (`PROSE-FEAT-108`).
            ProseCommand::Spelling(SpellingCommand::AddToDictionary { .. }) => {
                ProseOutcome::nothing()
            }
            ProseCommand::InsertFootnote {
                block_id,
                pos,
                note_text,
            } => self.insert_footnote(&tree_id(block_id), pos, &note_text),
            ProseCommand::DeleteFootnote { footnote_id } => self.delete_footnote(&footnote_id),
            ProseCommand::AddComment {
                block_id,
                range,
                text,
                now,
            } => self.add_comment(&tree_id(block_id), range, &text, now),
            ProseCommand::ReplyToComment {
                comment_id,
                text,
                now,
            } => self.reply_to_comment(&comment_id, &text, now),
            ProseCommand::ResolveComment { comment_id } => {
                self.set_thread_state(&comment_id, ambre_core::ThreadState::Resolved)
            }
            ProseCommand::ReopenComment { comment_id } => {
                self.set_thread_state(&comment_id, ambre_core::ThreadState::Open)
            }
            ProseCommand::DeleteComment { comment_id } => self.delete_comment(&comment_id),
            ProseCommand::DeleteReply {
                comment_id,
                reply_id,
            } => self.delete_reply(&comment_id, &reply_id),
            ProseCommand::EditCommentReply {
                comment_id,
                reply_id,
                new_text,
                now,
            } => self.edit_reply(&comment_id, &reply_id, &new_text, now),
            ProseCommand::InsertCrossRef {
                block_id,
                pos,
                target,
                kind,
            } => self.insert_cross_ref(&tree_id(block_id), pos, target, &kind),
            ProseCommand::ListRefTargets => self.list_ref_targets(),
            ProseCommand::FollowCrossRef { block_id, pos } => {
                self.follow_cross_ref(&tree_id(block_id), pos)
            }
            ProseCommand::EnableTrackChanges { mode } => self.enable_track_changes(mode),
            ProseCommand::Suggestion(verdict) => self.decide_suggestions(verdict),
            ProseCommand::UpdateCursor { pos, told } => self.update_cursor(&pos, told),
            ProseCommand::Undo => self.apply_history(HistoryStep::Undo),
            ProseCommand::Redo => self.apply_history(HistoryStep::Redo),
            // The native header needs the identity the registry holds. So the
            // Logic dispatcher serves that export before the document is
            // reached (`PROSE-IO-028`). A text format is the document's own.
            ProseCommand::Interop(InteropRequest::Export(format)) => self.export_document(format),
            // The reader runs in the module of its family, which the Logic
            // dispatcher loads first (`handle_conversion`). A caller that
            // reaches this arm with nothing read is answered by name.
            ProseCommand::Interop(InteropRequest::Import(ProseImport { format, now, .. })) => {
                let read = self
                    .converted
                    .take()
                    .and_then(conversion::ConvertedInput::document)
                    .unwrap_or_else(|| {
                        tracing::warn!(
                            "Prose: the {} converter is not loaded",
                            conversion::family_of(format)
                        );
                        Err(crate::message::InteropError::Stopped(
                            ambre_core::StopCause::ConverterUnavailable,
                        ))
                    });
                self.import_document(format, read, now)
            }
        }
    }
}
