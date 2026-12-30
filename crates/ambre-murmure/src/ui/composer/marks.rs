//! The marks of a draft: the mention list and its pick, the mark bar, and
//! the styles it toggles (`MURMURE-194`).

use super::{Composer, DraftOf, Marks, Typing};
use crate::Region;
use crate::message::{Mention, StyleMark, TextStyle};
use crate::ui::markers::{self, MarkBar};
use crate::ui::mention_list::{MentionEntry, MentionList, Offer, offers, query_at};
#[cfg(test)]
use ambre_canvas::TextSpan;
use ambre_canvas::{EditIntent, TextEditor};
use ambre_core::id::{Channel, Id, User};
use ambre_core::index::{IdxVec, Len, Pos, Span};
use ambre_core::{Byte, Char, byte_span_to_chars, byte_to_char, char_len};
use ambre_core::{Px, View};
use ambre_draw::FontContext;

impl Composer {
    /// Pick the entry `index` of the `@` list of the draft `of`: the next
    /// paint writes it over the query (`MURMURE-552`). A pick is a step of
    /// its own in the history.
    pub fn pick(&mut self, of: DraftOf, index: Pos<MentionEntry>) {
        let shows = self
            .asking
            .as_ref()
            .is_some_and(|asking| asking.of == of && asking.offers.get(index).is_some());
        if shows {
            self.picked = Some((of, index));
            self.typed = Typing::Typed;
            self.history(of).apart();
        }
    }

    /// Hand the `@` list the members of its channel, and keep the choice on
    /// the list. `me` is never offered (`MURMURE-551`).
    pub fn offer(
        &mut self,
        members: &[(Id<User>, ambre_core::Validated<ambre_core::DisplayName>)],
        me: Option<Id<User>>,
    ) {
        if let Some(asking) = &mut self.asking {
            asking.offers = IdxVec::<MentionEntry, _>::from(offers(&asking.query, members, me));
            asking.chosen = asking.chosen.within(asking.offers.len());
        }
    }

    /// The channel whose members the open `@` list wants, `None` while no
    /// list is open.
    pub fn asks_members_of(&self) -> Option<Id<Channel>> {
        self.asking.as_ref().map(|asking| asking.of.channel())
    }

    /// What the page draws of the `@` list, from the caret `at` of the last
    /// paint. `None` while no list is open or no entry matches
    /// (`MURMURE-555`).
    pub fn mention_list(
        &self,
        at: ambre_core::Point<Px<View>>,
        region: Region,
    ) -> Option<MentionList> {
        let asking = self.asking.as_ref().filter(|a| !a.offers.is_empty())?;
        Some(MentionList {
            entries: asking.offers.iter().map(Offer::shown).collect(),
            chosen: asking.chosen,
            at,
            region,
        })
    }

    /// Put `style` on the selection of the draft `of` at the next paint, or
    /// take it off. A chord asks for it, or a press on the format bar
    /// (`MURMURE-431`, `MURMURE-432`).
    pub fn toggle(&mut self, of: DraftOf, style: TextStyle) {
        self.typed = Typing::Typed;
        self.editor(of);
        self.toggles.push((of, style));
    }

    /// What the page draws of the format bar of the draft `of`, from the
    /// caret `at` of the last paint. `None` while nothing is selected
    /// (`MURMURE-432`).
    pub fn mark_bar(
        &self,
        of: DraftOf,
        at: ambre_core::Point<Px<View>>,
        region: Region,
    ) -> Option<MarkBar> {
        let editor = self.drafts.get(&of)?;
        let bytes = editor.selection()?;
        let text = editor.text();
        text.get(..bytes.start.to_usize())?;
        text.get(..bytes.end.to_usize())?;
        let range = byte_span_to_chars(&text, bytes);
        let styles = self
            .marks
            .get(&of)
            .map(|m| m.styles.as_slice())
            .unwrap_or_default();
        let controls = markers::MARK_BAR
            .iter()
            .map(|(style, _)| (style.clone(), markers::cover(styles, style, range)))
            .collect();
        Some(MarkBar {
            controls,
            at,
            region,
        })
    }

    /// The mentions the draft `of` carries now, for a test.
    #[cfg(test)]
    pub fn mentions(&mut self, of: DraftOf) -> Vec<Mention> {
        let text = self
            .drafts
            .get(&of)
            .map(TextEditor::text)
            .unwrap_or_default();
        self.marks
            .get_mut(&of)
            .map(|marks| marks.follow(&text).to_vec())
            .unwrap_or_default()
    }

    /// Write the entry picked once the keys before it landed, then do what
    /// the member did since: it follows the name (`MURMURE-1020`).
    pub(super) fn land_pick(
        &mut self,
        font_cx: &mut FontContext,
        wrap: Px<View>,
        style: &ambre_canvas::TextEditorStyle,
    ) {
        let Some((of, _)) = self.picked else {
            return;
        };
        if let Some(mut editor) = self.drafts.remove(&of) {
            editor.set_style(style.clone());
            editor.flush(
                font_cx,
                wrap,
                ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::ONE,
            );
            self.write_pick(&mut editor, font_cx, wrap);
            self.history(of).record(&editor.text());
            self.drafts.insert(of, editor);
        }
        self.picked = None;
        self.do_held_back();
    }

    /// Write the entry picked over its query, with a space after it, and
    /// mark the name (`MURMURE-552`). Runs once the edits before it landed,
    /// so the query is read where it now stands.
    fn write_pick(&mut self, editor: &mut TextEditor, font_cx: &mut FontContext, wrap: Px<View>) {
        let Some((of, index)) = self.picked.take() else {
            return;
        };
        let text = editor.text();
        let Some(asking) = self.asking.take().filter(|asking| asking.of == of) else {
            return;
        };
        let Some(offer) = asking.offers.get(index) else {
            return;
        };
        let Some((at, query)) = editor.caret().and_then(|caret| query_at(&text, caret)) else {
            return;
        };
        let written = offer.written();
        editor.push(EditIntent::Replace {
            start: at,
            end: at + Len::<Byte>::of(1 + query.len()),
            text: format!("{written} "),
        });
        editor.flush(
            font_cx,
            wrap,
            ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::ONE,
        );
        let start = byte_to_char(&text, at);
        let marks = self.marks.entry(of).or_insert_with(|| Marks {
            text: text.clone(),
            ..Marks::default()
        });
        marks.follow(&text);
        marks.follow(&editor.text());
        marks.mentions.push(Mention {
            target: offer.target,
            range: Span::<Char>::from_len(start, char_len(&written)),
        });
        marks.mentions.sort_by_key(|mention| mention.range.start);
    }

    /// Turn the marker the caret of the draft `of` just closed into its
    /// mark, and take its chars out (`MURMURE-197`). A marker typed in code
    /// stays text (`MURMURE-198`). A line break closes the block marker of
    /// the line it ended (`MURMURE-563`). The change is a step of its own,
    /// so an undo gives the markers back.
    pub(super) fn close_marker(
        &mut self,
        of: DraftOf,
        editor: &mut TextEditor,
        font_cx: &mut FontContext,
        wrap: Px<View>,
    ) {
        let closing = self.closing.take() == Some(of);
        let breaking = self.breaking.take() == Some(of);
        if !closing && !breaking {
            return;
        }
        let Some(caret) = editor.caret() else {
            return;
        };
        self.close_with(of, editor, font_cx, wrap, |text, code| {
            let by_break = breaking
                .then(|| markers::closed_by_break(text, caret, code))
                .flatten();
            by_break.or_else(|| {
                closing
                    .then(|| markers::closed(text, caret, code))
                    .flatten()
            })
        });
    }

    /// Turn the marker `found` reads in the draft `of` into its mark, given
    /// the text and the chars code covers, and take its chars out.
    pub(super) fn close_with(
        &mut self,
        of: DraftOf,
        editor: &mut TextEditor,
        font_cx: &mut FontContext,
        wrap: Px<View>,
        found: impl FnOnce(&str, &[Span<Char>]) -> Option<markers::Closed>,
    ) {
        let text = editor.text();
        let marks = self.marks.entry(of).or_insert_with(|| Marks {
            text: text.clone(),
            ..Marks::default()
        });
        marks.follow(&text);
        let code: Vec<_> = marks
            .styles
            .iter()
            .filter(|mark| matches!(mark.style, TextStyle::Code | TextStyle::CodeBlock))
            .map(|mark| mark.range)
            .collect();
        let Some(closed) = found(&text, &code) else {
            return;
        };
        let markers::Unmarked { between, after } = closed.apply(&text);
        let caret = editor.caret();
        editor.push(EditIntent::Replace {
            start: closed.span.start,
            end: closed.span.end,
            text: text[closed.inner.to_usize_range()].to_owned(),
        });
        // Text typed past the marker in the same frame keeps the caret after
        // it: an empty replace puts the caret back.
        if let Some(caret) = caret.filter(|caret| *caret > closed.span.end) {
            let at = caret - closed.span.len().saturating_sub(closed.inner.len());
            editor.push(EditIntent::Replace {
                start: at,
                end: at,
                text: String::new(),
            });
        }
        editor.flush(
            font_cx,
            wrap,
            ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::ONE,
        );
        if editor.text() != after {
            return;
        }
        // The close marker goes, then the open one, so a mention between
        // them stays whole.
        marks.follow(&between);
        marks.follow(&after);
        marks.styles.push(StyleMark {
            range: closed.range(&text),
            style: closed.style,
        });
        marks.styles = crate::logic::style::normalized(&marks.styles);
        let history = self.history(of);
        history.seal();
        history.record(&after);
    }

    /// Put each style a chord asked for in the draft `of` on its selection,
    /// or take it off (`MURMURE-431`). With no selection, a chord changes
    /// nothing.
    pub(super) fn toggle_styles(&mut self, of: DraftOf, editor: &TextEditor) {
        let toggles = std::mem::take(&mut self.toggles);
        let Some(bytes) = editor.selection() else {
            return;
        };
        let text = editor.text();
        let range = byte_span_to_chars(&text, bytes);
        let marks = self.marks.entry(of).or_insert_with(|| Marks {
            text: text.clone(),
            ..Marks::default()
        });
        marks.follow(&text);
        for (_, style) in toggles.into_iter().filter(|(to, _)| *to == of) {
            marks.styles = markers::toggled(&marks.styles, &style, range);
        }
    }

    /// The styles the draft `of` carries now, for a test.
    #[cfg(test)]
    pub fn styles(&self, of: impl Into<DraftOf>) -> Vec<StyleMark> {
        let of = of.into();
        let text = self
            .drafts
            .get(&of)
            .map(TextEditor::text)
            .unwrap_or_default();
        self.marks
            .get(&of)
            .map(|marks| marks.clone().draft(text).styles)
            .unwrap_or_default()
    }

    /// The spans the field of the draft `of` draws now, for a test.
    #[cfg(test)]
    pub fn spans(&self, of: impl Into<DraftOf>) -> Vec<TextSpan> {
        self.drafts
            .get(&of.into())
            .map(|editor| editor.spans().to_vec())
            .unwrap_or_default()
    }
}
