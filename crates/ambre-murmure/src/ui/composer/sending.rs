//! What the composer sends once a send lands: the flush of the draft, and the
//! mentions it keeps.

use super::{
    BAR_ABOVE, BAR_HEIGHT, BAR_UNDER, Composer, DraftOf, FILES_HEIGHT, FRAME_ABOVE,
    MIN_LINE_HEIGHT, TEXT_RIGHT, TEXT_TOP, TYPING_HEIGHT, body_style, span_of,
};
use crate::message::LogicCommand;
use crate::message::{Attachment, Mention, MessageAt, MessageDraft, MurmureCommand, ReplyEcho};
use crate::ui::markers::{self, DraftEdit};
use crate::ui::read_aloud;
use ambre_bus::{Authored, Instant};
use ambre_canvas::Palette;
use ambre_canvas::theme::SPACE_4;
use ambre_core::Char;
use ambre_core::id::{Channel, Id, Message};
use ambre_core::index::Span;
use ambre_core::{Px, Size, View};
use ambre_draw::FontContext;

/// What the composer hands the view to send, once a paint read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sent {
    /// A new message in the channel (`MURMURE-199`), or a reply to the root
    /// of the thread (`MURMURE-523`). A checked box sends the reply to the
    /// channel as well (`MURMURE-531`).
    Message {
        to: DraftOf,
        draft: MessageDraft,
        /// The files the draft carries, every one uploaded (`MURMURE-132`).
        attachments: Vec<Attachment>,
        also_in_channel: ReplyEcho,
    },
    /// An edit of a message of the member (`MURMURE-203`).
    Edit {
        channel: Id<Channel>,
        at: MessageAt,
        message: Id<Message>,
        draft: MessageDraft,
    },
}

impl Sent {
    /// The draft a new message or reply leaves, `None` for an edit.
    pub fn message_to(&self) -> Option<DraftOf> {
        match self {
            Self::Message { to, .. } => Some(*to),
            _ => None,
        }
    }

    /// The command to the Logic thread, stamped `now` by the view.
    pub fn command(self, now: Instant<Authored>) -> LogicCommand {
        match self {
            Self::Message {
                to,
                draft,
                attachments,
                also_in_channel,
            } => LogicCommand::Channel {
                channel_id: to.channel(),
                command: match to {
                    DraftOf::Channel(_) => MurmureCommand::SendMessage {
                        draft,
                        attachments,
                        now,
                        confirmed: crate::message::Confirmation::Unconfirmed,
                    },
                    DraftOf::Thread(_, root) => MurmureCommand::Reply {
                        root,
                        draft,
                        attachments,
                        also_in_channel,
                        now,
                        confirmed: crate::message::Confirmation::Unconfirmed,
                    },
                },
            },
            Self::Edit {
                channel,
                at,
                message,
                draft,
            } => LogicCommand::Channel {
                channel_id: channel,
                command: MurmureCommand::EditMessage {
                    at,
                    message,
                    draft,
                    now,
                },
            },
        }
    }
}

/// The mentions of the text before `edit` that the edit leaves whole. The
/// edit changed the chars between the common head and the common tail. A
/// mention before the change keeps its range, one after it moves with the
/// tail, and one the change touches goes.
pub(super) fn kept_mentions(edit: DraftEdit<'_>, mentions: &[Mention]) -> Vec<Mention> {
    let markers::Changed {
        head,
        before_end,
        after_end,
    } = markers::change(edit);
    mentions
        .iter()
        .filter_map(|mention| {
            let range = mention.range;
            if range.end <= head {
                Some(mention.clone())
            } else if range.start >= before_end {
                let start = range.start + (after_end - before_end);
                Some(Mention {
                    target: mention.target,
                    range: Span::<Char>::from_len(start, range.len()),
                })
            } else {
                None
            }
        })
        .collect()
}

impl Composer {
    /// Apply the edits since the last paint, and size the band for the
    /// draft `shown` in a region of `size`. Answers what Enter sent. An empty
    /// draft sends nothing (`MURMURE-201`). Only the sent draft leaves, so
    /// another channel or thread keeps its own (`MURMURE-202`, `MURMURE-524`).
    /// An edit sends an edit of its message, and one that changed nothing
    /// just ends (`MURMURE-203`).
    pub fn flush(
        &mut self,
        font_cx: &mut FontContext,
        shown: Option<DraftOf>,
        size: Size<Px<View>>,
        palette: &Palette,
    ) -> Option<Sent> {
        // The text sits inside the frame, in a channel and in a thread.
        let inset = self.field_left() + self.margins.side + TEXT_RIGHT;
        let wrap = (size.width - inset).max(Px::<View>::new(1.0));
        let style = body_style(palette.cell_text);
        let mut sent = None;
        let asked = self.send.take().or_else(|| self.resumed());
        if let Some(asked) = asked
            && let Some(mut editor) = self.drafts.remove(&asked)
        {
            editor.set_style(style.clone());
            editor.flush(
                font_cx,
                wrap,
                ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::ONE,
            );
            // A marker or a chord typed before Enter lands before the draft
            // leaves, never on the draft that comes back.
            self.close_marker(asked, &mut editor, font_cx, wrap);
            // The send ends the last line, so it closes its block marker.
            self.close_with(asked, &mut editor, font_cx, wrap, markers::closed_at_send);
            self.toggle_styles(asked, &editor);
            let text = editor.text();
            self.drafts.insert(asked, editor);
            // The mentions the text left whole leave with it (`MURMURE-552`),
            // and the styles with them (`MURMURE-562`).
            let draft = self.marks.entry(asked).or_default().draft(text.clone());
            if let Some(open) = self.editing.get(&asked) {
                if !text.trim().is_empty() {
                    let styled =
                        draft.styles != crate::logic::style::normalized(&open.original_styles);
                    if text != open.original || styled {
                        sent = Some(Sent::Edit {
                            channel: asked.channel(),
                            at: open.at,
                            message: open.message,
                            draft,
                        });
                    }
                    self.end_edit(asked);
                }
            } else if self.uploads.busy(asked) {
                // A file still uploads: the draft holds until it lands or
                // fails, so no message names a file the relay lacks
                // (`MURMURE-132`). The send leaves then (`MURMURE-930`).
                self.stop_waiting(asked);
                self.waiting.push((asked, text));
                self.said = Some(
                    ambre_commands::tr!("The message leaves once its files are uploaded")
                        .to_owned(),
                );
            } else if !text.trim().is_empty() || !self.uploads.ready(asked).is_empty() {
                self.drafts.remove(&asked);
                // The history leaves with the draft: no undo reaches a
                // message sent (`MURMURE-434`).
                self.histories.remove(&asked);
                self.marks.remove(&asked);
                self.sent.push(asked);
                // The box unchecks once the reply leaves (`MURMURE-531`).
                sent = Some(Sent::Message {
                    to: asked,
                    draft,
                    attachments: self.uploads.take(asked),
                    also_in_channel: if self.also.remove(&asked) {
                        ReplyEcho::AlsoInChannel
                    } else {
                        ReplyEcho::ThreadOnly
                    },
                });
            }
        }
        self.do_after_send();
        let Some(shown) = shown else {
            self.band = Px::<View>::ZERO;
            self.asking = None;
            return sent;
        };
        let tall = match self.drafts.remove(&shown) {
            Some(mut editor) => {
                let before = editor.text();
                editor.set_style(style);
                editor.flush(
                    font_cx,
                    wrap,
                    ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::ONE,
                );
                // A pick lands once the keys before it did.
                self.write_pick(&mut editor, font_cx, wrap);
                // Record the edits that landed, then walk the steps asked
                // after them. A step puts the caret at the end of the draft.
                let history = self.histories.entry(shown).or_default();
                history.record(&editor.text());
                let mut walked = false;
                for step in std::mem::take(&mut history.asked) {
                    if let Some(text) = history.step(step) {
                        editor.set_text(&text);
                        walked = true;
                    }
                }
                if walked {
                    editor.flush(
                        font_cx,
                        wrap,
                        ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::ONE,
                    );
                }
                if let Some(marks) = self.marks.get_mut(&shown) {
                    marks.follow(&editor.text());
                }
                if walked {
                    self.closing = None;
                    self.breaking = None;
                }
                self.close_marker(shown, &mut editor, font_cx, wrap);
                self.toggle_styles(shown, &editor);
                self.ask(shown, &editor);
                // The field draws each style as it is typed (`MURMURE-564`).
                let text = editor.text();
                let spans = self.marks.get_mut(&shown).map_or_else(Vec::new, |marks| {
                    marks.follow(&text);
                    let styles = crate::logic::style::normalized(&marks.styles);
                    styles
                        .iter()
                        .map(|mark| span_of(&text, mark, palette))
                        .collect()
                });
                editor.set_spans(font_cx, spans);
                if let Some((_, say)) = self.saying.take().filter(|(of, _)| *of == shown) {
                    let at = read_aloud::CaretAt {
                        caret: editor.caret(),
                        selection: editor.selection(),
                        drawn: editor.caret_line(),
                    };
                    let edit = DraftEdit {
                        before: &before,
                        after: &text,
                    };
                    self.said = read_aloud::said(say, edit, at);
                }
                let tall = editor.layout_height().unwrap_or(Px::<View>::ZERO);
                self.drafts.insert(shown, editor);
                tall
            }
            None => {
                self.asking = None;
                Px::<View>::ZERO
            }
        };
        let most = (size.height / 2.0 - SPACE_4 * 2.0).max(MIN_LINE_HEIGHT);
        let tall = tall.clamp(MIN_LINE_HEIGHT, most);
        // The frame holds the text, then the row of the controls. Who
        // types reads in that row in a channel. A thread's row holds the
        // box, so who types reads in a strip over its frame. The frame
        // keeps its place whoever types (`MURMURE-517`).
        let above = match shown {
            DraftOf::Channel(_) => FRAME_ABOVE,
            DraftOf::Thread(..) => TYPING_HEIGHT,
        };
        self.band =
            above + TEXT_TOP + tall + BAR_ABOVE + BAR_HEIGHT + BAR_UNDER + self.margins.under;
        if self.has_files(shown) {
            self.band += FILES_HEIGHT;
        }
        self.band += self.held_room(shown);
        sent
    }
}
