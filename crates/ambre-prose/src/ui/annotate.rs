//! Where the annotations sit on the canvas, for the chrome that stands beside
//! them (`features/ambre-spec-prose-comments.md section 4`,
//! `features/ambre-spec-prose-track-changes.md section 4`).
//!
//! The comment panel and the accept or reject popover are DOM chrome. They
//! read the canvas positions from here and never from the paint pass.

use ambre_core::index::{Pos, Span};
use std::collections::HashMap;

use ambre_core::id::{Comment, Id, Suggestion};
use ambre_core::{Commands, Doc, Point, Px, StaticKey, View};

use crate::logic::layout::run::RunChar;
use crate::logic::outcome::tree_id;
use crate::message::DocChar;
use crate::message::{BlockId, CommentThread, LinkSpan, Page, ProseCommand, SuggestionKind};
use crate::ui::answered_span;
use crate::ui::column::DocPos;
use crate::ui::hit::{Fragment, fragment};
use crate::ui::state::ProseUiState;
use ambre_core::{Authored, Instant};

/// A rectangle on the canvas, in pixels of the view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenRect {
    pub x0: Px<View>,
    pub y0: Px<View>,
    pub x1: Px<View>,
    pub y1: Px<View>,
}

impl ScreenRect {
    fn contains(&self, at: Point<Px<View>>) -> bool {
        at.x >= self.x0 && at.x < self.x1 && at.y >= self.y0 && at.y < self.y1
    }
}

/// The suggestion under the pointer, and the piece of it the pointer is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HoveredSuggestion {
    pub suggestion_id: Id<Suggestion>,
    pub kind: SuggestionKind,
    pub rect: ScreenRect,
}

/// The corrections the spelling group of the page menu offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Offered {
    /// Asked of the Logic thread, not answered yet.
    Waiting,
    /// Answered, best first, at most five. An empty list offers none.
    Ready(Vec<ambre_core::Validated<ambre_convert::spelling::SpellWord>>),
}

/// The misspelled word the page menu acts on: the one under a secondary
/// press, under the caret, or the one `F7` reached (`PROSE-UI-449`,
/// `PROSE-UI-452`, `PROSE-UI-453`). It holds until the menu closes or a
/// pick ends it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpellingMenu {
    pub block_id: BlockId,
    pub range: Span<DocChar>,
    pub suggestions: Offered,
}

/// Which way `F7` looks for the next misspelled word (`PROSE-UI-453`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpellingStep {
    /// After the caret: `F7`.
    Next,
    /// Before the caret: `Shift+F7`.
    Previous,
}

/// The chip a tap on a cross reference or a contents entry shows. Its one
/// action, Go, follows the target as a press with the platform's modifier
/// does (`PROSE-UI-364`, `PROSE-UI-365`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GoChip {
    /// The piece of the reference or of the entry the tap landed on.
    pub rect: ScreenRect,
}

/// The Go chip on screen and the target its action follows.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct GoTo {
    target: InternalTarget,
    chip: GoChip,
}

/// Where a comment thread's anchor starts, for the panel to line it up with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThreadAnchor {
    pub comment_id: Id<Comment>,
    /// The anchor's top on the canvas.
    pub y: Px<View>,
}

/// The least room a thread takes in the panel, so two anchors on one line
/// stack rather than overlap.
pub const THREAD_ROOM: Px<View> = Px::<View>::new(64.0);

/// One thread as the panel shows it: the thread, and the height it sits at.
#[derive(Clone, Debug, PartialEq)]
pub struct PanelThread {
    pub thread: CommentThread,
    /// The card's top, level with the canvas.
    pub y: Px<View>,
}

/// What the comment panel or the suggestion popover asks the view to do. A
/// reply's text is the user's, so `Debug` prints its length alone.
#[derive(Clone, PartialEq, Eq)]
pub enum AnnotationIntent {
    /// Bring a thread's anchor into view.
    Focus {
        comment_id: Id<Comment>,
    },
    Reply {
        comment_id: Id<Comment>,
        text: String,
    },
    Resolve {
        comment_id: Id<Comment>,
    },
    Accept {
        suggestion_id: Id<Suggestion>,
    },
    Reject {
        suggestion_id: Id<Suggestion>,
    },
    /// A row of the spelling group of the page menu, for the word the menu
    /// names (`PROSE-UI-451`).
    Spelling(crate::ui::commands::SpellingPick),
    /// Follow the target of the Go chip a tap showed (`PROSE-UI-364`,
    /// `PROSE-UI-365`).
    Go,
    /// Turn suggestion mode on when it is off, and off when it is on
    /// (`PROSE-UI-274`). The view knows the mode, so the chrome names none.
    ToggleSuggesting,
    /// Open a thread over the selection, its first reply `text`.
    Comment {
        text: String,
    },
}

impl std::fmt::Debug for AnnotationIntent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Focus { comment_id } => f
                .debug_struct("Focus")
                .field("comment_id", comment_id)
                .finish(),
            Self::Reply { comment_id, text } => f
                .debug_struct("Reply")
                .field("comment_id", comment_id)
                .field("text", &ambre_core::Redacted::new(text))
                .finish(),
            Self::Resolve { comment_id } => f
                .debug_struct("Resolve")
                .field("comment_id", comment_id)
                .finish(),
            Self::Accept { suggestion_id } => f
                .debug_struct("Accept")
                .field("suggestion_id", suggestion_id)
                .finish(),
            Self::Reject { suggestion_id } => f
                .debug_struct("Reject")
                .field("suggestion_id", suggestion_id)
                .finish(),
            Self::Spelling(pick) => f.debug_tuple("Spelling").field(pick).finish(),
            Self::Go => f.write_str("Go"),
            Self::ToggleSuggesting => f.write_str("ToggleSuggesting"),
            Self::Comment { text } => f
                .debug_struct("Comment")
                .field("text", &ambre_core::RedactedChars::of(text))
                .finish(),
        }
    }
}

/// How a peer took a thread out of the panel while its reply field held a
/// draft (`PROSE-UI-232`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LostReply {
    /// The thread itself was deleted.
    Deleted,
    /// The thread was resolved.
    Resolved,
    /// The text the thread was anchored to was deleted.
    Orphaned,
}

impl LostReply {
    /// What the user is told when the draft held text.
    #[must_use]
    pub fn notice(self) -> &'static str {
        match self {
            Self::Deleted => {
                ambre_commands::tr!(
                    "A collaborator deleted the thread you were replying to. Your reply was not posted.",
                    "Un collaborateur a supprim\u{e9} le fil auquel vous r\u{e9}pondiez. Votre r\u{e9}ponse n'a pas \u{e9}t\u{e9} publi\u{e9}e."
                )
            }
            Self::Resolved => {
                ambre_commands::tr!(
                    "A collaborator resolved the thread you were replying to. Your reply was not posted.",
                    "Un collaborateur a r\u{e9}solu le fil auquel vous r\u{e9}pondiez. Votre r\u{e9}ponse n'a pas \u{e9}t\u{e9} publi\u{e9}e."
                )
            }
            Self::Orphaned => {
                ambre_commands::tr!(
                    "A collaborator deleted the text of the thread you were replying to. Your reply was not posted.",
                    "Un collaborateur a supprim\u{e9} le texte du fil auquel vous r\u{e9}pondiez. Votre r\u{e9}ponse n'a pas \u{e9}t\u{e9} publi\u{e9}e."
                )
            }
        }
    }
}

/// Push each height down until it keeps `room` from the one above it. The
/// heights come in anchor order, so the first thread never moves.
#[must_use]
pub fn stack(heights: &[Px<View>], room: Px<View>) -> Vec<Px<View>> {
    let mut out = Vec::with_capacity(heights.len());
    let mut floor = Px::<View>::new(f32::NEG_INFINITY);
    for &y in heights {
        let placed = y.max(floor);
        out.push(placed);
        floor = placed + room;
    }
    out
}

/// The intent a review command hands the view. The suggestion-mode command
/// hands its toggle wherever the caret is (`PROSE-UI-274`). An accept or a
/// reject names the suggestion at the caret, and hands none with no
/// suggestion there. Another command hands none.
#[must_use]
pub fn review_intent(
    id: StaticKey<Commands>,
    at_caret: Option<HoveredSuggestion>,
) -> Option<AnnotationIntent> {
    if id == crate::ui::commands::SUGGEST_CHANGES {
        return Some(AnnotationIntent::ToggleSuggesting);
    }
    let suggestion_id = at_caret?.suggestion_id;
    match id {
        crate::ui::commands::ACCEPT_SUGGESTION => Some(AnnotationIntent::Accept { suggestion_id }),
        crate::ui::commands::REJECT_SUGGESTION => Some(AnnotationIntent::Reject { suggestion_id }),
        _ => None,
    }
}

impl ProseUiState {
    /// The page and fragment of `block` that show `run_y`, a height in its
    /// run, and the top of that fragment in the page.
    pub(crate) fn fragment_at(
        &self,
        block: BlockId,
        run_y: Px<Doc>,
    ) -> Option<(Pos<Page>, Fragment)> {
        let index = self.flow_index(&tree_id(block))?;
        let layout = self.shaped.block(index)?;
        let tops = self.shaped.blocks.get(&layout.block_id)?.data().line_tops();
        layout
            .page_span()
            .into_iter()
            .filter_map(|page| Some((page, fragment(layout, page, &tops)?)))
            .take_while(|(_, piece)| piece.run_top <= run_y)
            .last()
    }

    /// A point of a block's run, moved onto the canvas.
    pub(crate) fn to_screen(
        &self,
        block: BlockId,
        page: Pos<Page>,
        piece: Fragment,
        at: Point<Px<Doc>>,
    ) -> Point<Px<View>> {
        let layout = &self.shaped.layout;
        let indent = self
            .flow_index(&tree_id(block))
            .and_then(|index| self.shaped.block(index))
            .and_then(|b| self.shaped.blocks.get(&b.block_id))
            .map_or(Px::<Doc>::ZERO, |run| run.data().indent());
        let scale = self.viewport.scale();
        let page_x = layout.margin_left + indent + at.x;
        let page_y = layout.body_top() + piece.top + (at.y - piece.run_top);
        Point::new(
            self.column.left(&self.viewport) + Px::<View>::new(page_x.get() * scale),
            Px::<View>::new(
                (self.column.page_top_y(page) + page_y - self.viewport.scroll_y).get() * scale,
            ),
        )
    }

    /// The piece of the text `span` of `block`'s laid run drawn under a canvas
    /// point on `page`, if the point is on it. Only the text answers: the
    /// rest of its line does not.
    fn span_under(
        &self,
        block: BlockId,
        span: Span<RunChar>,
        page: Pos<Page>,
        at: Point<Px<View>>,
    ) -> Option<ScreenRect> {
        let index = self.flow_index(&tree_id(block))?;
        let layout = self.shaped.block(index)?;
        let run = self.shaped.blocks.get(&layout.block_id)?.data();
        let piece = fragment(layout, page, &run.line_tops())?;
        let bottom = piece.run_top + piece.height;
        run.range_boxes(span).into_iter().find_map(|part| {
            let (y0, y1) = (
                Px::<Doc>::new(part.y0 as f32),
                Px::<Doc>::new(part.y1 as f32),
            );
            if y1 <= piece.run_top || y0 >= bottom {
                return None;
            }
            let rect = self.part_rect(block, page, piece, part);
            rect.contains(at).then_some(rect)
        })
    }

    /// One box of a laid run, moved onto the canvas from the fragment of
    /// `page` that shows it.
    fn part_rect(
        &self,
        block: BlockId,
        page: Pos<Page>,
        piece: Fragment,
        part: ambre_draw::BoundingBox,
    ) -> ScreenRect {
        let corner =
            |x: f64, y: f64| Point::new(Px::<Doc>::new(x as f32), Px::<Doc>::new(y as f32));
        let top_left = self.to_screen(block, page, piece, corner(part.x0, part.y0));
        let bottom_right = self.to_screen(block, page, piece, corner(part.x1, part.y1));
        ScreenRect {
            x0: top_left.x,
            y0: top_left.y,
            x1: bottom_right.x,
            y1: bottom_right.y,
        }
    }

    /// The suggestion that holds the character after the caret, and the box
    /// of that character on the canvas (`PROSE-UI-272`). A caret at the end of
    /// a suggestion names none, so typing a suggestion raises no popover.
    #[must_use]
    pub fn suggestion_at_caret(&self) -> Option<HoveredSuggestion> {
        let caret = self.cursor?;
        let next = caret.offset + ambre_core::index::Len::<DocChar>::new(1);
        self.suggestions.iter().find_map(|suggestion| {
            suggestion
                .spans
                .iter()
                .find(|span| {
                    span.block_id == caret.block_id
                        && span.start <= caret.offset
                        && caret.offset < span.end
                })
                .and_then(|_| {
                    let index = self.flow_index(&tree_id(caret.block_id))?;
                    let layout = self.shaped.block(index)?;
                    let run = self.shaped.blocks.get(&layout.block_id)?.data();
                    let part = *run.range_boxes(answered_span(caret.offset, next)).first()?;
                    let (page, piece) =
                        self.fragment_at(caret.block_id, Px::<Doc>::new(part.y0 as f32))?;
                    Some(HoveredSuggestion {
                        suggestion_id: suggestion.suggestion_id,
                        kind: suggestion.kind,
                        rect: self.part_rect(caret.block_id, page, piece, part),
                    })
                })
        })
    }

    /// The suggestion the accept and reject popover sits on. The one under
    /// the pointer comes first, else the one at the caret. So a key or a tap
    /// reaches it with no hover (`PROSE-UI-148`, `PROSE-UI-272`).
    #[must_use]
    pub fn popover_suggestion(&self) -> Option<HoveredSuggestion> {
        self.hovered.or_else(|| self.suggestion_at_caret())
    }

    /// The page under a canvas point, if any.
    pub(crate) fn page_under(&self, at: Point<Px<View>>) -> Option<Pos<Page>> {
        match self.column.screen_to_doc(&self.viewport, at) {
            DocPos::OnPage { page, .. } => Some(page),
            _ => None,
        }
    }

    /// The suggestion drawn under a canvas point, if any (`PROSE-UI-148`).
    #[must_use]
    pub fn suggestion_at(&self, at: Point<Px<View>>) -> Option<HoveredSuggestion> {
        let page = self.page_under(at)?;
        self.suggestions.iter().find_map(|suggestion| {
            suggestion.spans.iter().find_map(|span| {
                let rect =
                    self.span_under(span.block_id, answered_span(span.start, span.end), page, at)?;
                Some(HoveredSuggestion {
                    suggestion_id: suggestion.suggestion_id,
                    kind: suggestion.kind,
                    rect,
                })
            })
        })
    }

    /// The misspelled word drawn under a canvas point, if any, and the piece
    /// of it the point is on (`PROSE-UI-248`).
    #[must_use]
    pub fn misspelling_at(
        &self,
        at: Point<Px<View>>,
    ) -> Option<(BlockId, Span<DocChar>, ScreenRect)> {
        let page = self.page_under(at)?;
        self.misspelled.iter().find_map(|(block, ranges)| {
            ranges.iter().find_map(|range| {
                let rect =
                    self.span_under(*block, answered_span(range.start, range.end), page, at)?;
                Some((*block, *range, rect))
            })
        })
    }

    /// A primary press places the caret alone: it opens nothing and asks
    /// for no suggestion, and it ends the word a menu named
    /// (`PROSE-UI-248`).
    pub fn primary_press_spelling(&mut self) {
        self.spelling = None;
    }

    /// A secondary press at a canvas point. On a misspelled word it names
    /// that word for the page menu. The answer is the command that asks for
    /// its suggestions. Anywhere else the menu names no word
    /// (`PROSE-UI-449`).
    pub fn secondary_press_spelling(&mut self, at: Point<Px<View>>) -> Option<ProseCommand> {
        let Some((block_id, range, _)) = self.misspelling_at(at) else {
            self.spelling = None;
            return None;
        };
        Some(self.name_misspelling(block_id, range))
    }

    /// The menu names the word at `range` of `block_id`, its suggestions
    /// waiting, and the command that asks for them.
    fn name_misspelling(&mut self, block_id: BlockId, range: Span<DocChar>) -> ProseCommand {
        self.spelling = Some(SpellingMenu {
            block_id,
            range,
            suggestions: Offered::Waiting,
        });
        ProseCommand::SuggestSpelling { block_id, range }
    }

    /// The misspelled word the caret sits in. A caret alone sits in it inside
    /// or at one of its ends, and a selection when it holds the word whole and
    /// nothing else.
    #[must_use]
    pub fn misspelling_at_caret(&self) -> Option<(BlockId, Span<DocChar>)> {
        let cursor = self.cursor.as_ref()?;
        let ranges = self.misspelled.get(&cursor.block_id)?;
        let range = ranges
            .iter()
            .find(|range| range.start <= cursor.offset && cursor.offset <= range.end)?;
        match cursor.anchor {
            None => Some((cursor.block_id, *range)),
            Some((block, anchor))
                if block == cursor.block_id
                    && anchor.min(cursor.offset) == range.start
                    && anchor.max(cursor.offset) == range.end =>
            {
                Some((cursor.block_id, *range))
            }
            Some(_) => None,
        }
    }

    /// The menu key with the caret in a misspelled word names that word for
    /// the page menu. The answer is the command that asks for its
    /// suggestions. Elsewhere the menu names no word (`PROSE-UI-452`).
    pub fn spelling_at_caret(&mut self) -> Option<ProseCommand> {
        let Some((block_id, range)) = self.misspelling_at_caret() else {
            self.spelling = None;
            return None;
        };
        Some(self.name_misspelling(block_id, range))
    }

    /// `F7` and `Shift+F7`: select the next or the previous misspelled word
    /// of the layout in force, and open the page menu beside it. The answer
    /// is the command that asks for its suggestions. With none that way,
    /// nothing moves (`PROSE-UI-453`).
    pub fn step_misspelling(&mut self, step: SpellingStep) -> Option<ProseCommand> {
        let here = self.cursor.as_ref().and_then(|cursor| {
            let flow = self.flow_index(&tree_id(cursor.block_id))?;
            let other = cursor
                .anchor
                .filter(|(block, _)| *block == cursor.block_id)
                .map_or(cursor.offset, |(_, anchor)| anchor);
            Some((flow, cursor.offset.min(other), cursor.offset.max(other)))
        });
        let mut found: Vec<_> = self
            .misspelled
            .iter()
            .filter_map(|(block, ranges)| {
                let flow = self.flow_index(&tree_id(*block))?;
                Some(ranges.iter().map(move |range| (flow, *block, *range)))
            })
            .flatten()
            .collect();
        found.sort_by_key(|(flow, _, range)| (*flow, range.start));
        let (_, block_id, range) = match (step, here) {
            (SpellingStep::Next, Some((flow, _, end))) => found
                .into_iter()
                .find(|(at, _, range)| (*at, range.start) >= (flow, end)),
            (SpellingStep::Previous, Some((flow, start, _))) => found
                .into_iter()
                .rev()
                .find(|(at, _, range)| (*at, range.start) < (flow, start)),
            (SpellingStep::Next, None) => found.into_iter().next(),
            (SpellingStep::Previous, None) => found.into_iter().last(),
        }?;
        self.cursor = Some(crate::message::CursorPosition {
            block_id,
            offset: range.end,
            anchor: Some((block_id, range.start)),
        });
        self.x_goal = None;
        self.reveal_caret();
        self.menu_at = Some(self.keyboard_menu_anchor());
        Some(self.name_misspelling(block_id, range))
    }

    /// The link drawn under a canvas point, if any: over its marked text
    /// alone (`PROSE-UI-153`).
    #[must_use]
    pub fn link_at(&self, at: Point<Px<View>>) -> Option<&LinkSpan> {
        let page = self.page_under(at)?;
        self.links.iter().find(|link| {
            self.span_under(link.block_id, answered_span(link.start, link.end), page, at)
                .is_some()
        })
    }

    /// The cross reference or the table-of-contents entry drawn under a
    /// canvas point, if any (`PROSE-UI-085`, `PROSE-UI-082`).
    pub(crate) fn internal_target_at(&self, at: Point<Px<View>>) -> Option<InternalTarget> {
        let (block, offset) = self.hit(at)?;
        if let Some((_, toc)) = self.tocs.iter().find(|(id, _)| *id == block) {
            // The block draws its entries one to a line, in order.
            let crate::ui::hit::HitOffset::Laid(offset) = offset else {
                return None;
            };
            let index = crate::logic::document::toc::lines(toc)
                .chars()
                .take(offset.to_usize())
                .filter(|c| *c == '\n')
                .count();
            return toc.entries.get(index).cloned().map(InternalTarget::Entry);
        }
        // A reference is one character to the caret: a press on its value
        // resolves to one of its two edges (`PROSE-UI-084`).
        let at = self.doc_of_hit(block, offset).to_usize();
        self.cross_refs
            .iter()
            .find(|r| {
                r.block_id == block && (at == r.offset.to_usize() || at == r.offset.to_usize() + 1)
            })
            .map(|r| InternalTarget::Reference(block, r.offset))
    }

    /// A tap at a canvas point: on a cross reference or a contents entry it
    /// shows the Go chip there. Anywhere else it shows none (`PROSE-UI-364`,
    /// `PROSE-UI-365`).
    pub(crate) fn tap_go_chip(&mut self, at: Point<Px<View>>) {
        self.go_to = self.internal_target_at(at).map(|target| {
            // A tap on the edge of a reference lands beside its glyph: the
            // chip then sits at the tap.
            let rect = self.target_rect(&target, at).unwrap_or(ScreenRect {
                x0: at.x,
                y0: at.y,
                x1: at.x,
                y1: at.y,
            });
            GoTo {
                target,
                chip: GoChip { rect },
            }
        });
    }

    /// The Go chip a tap showed, for the chrome to draw, until its action,
    /// another input or a scroll closes it.
    #[must_use]
    pub fn go_chip(&self) -> Option<GoChip> {
        self.go_to.as_ref().map(|go| go.chip)
    }

    /// The piece of a reference or of a contents entry drawn under a canvas
    /// point, if the point is on it.
    fn target_rect(&self, target: &InternalTarget, at: Point<Px<View>>) -> Option<ScreenRect> {
        let page = self.page_under(at)?;
        match target {
            InternalTarget::Reference(block, pos) => {
                let next = *pos + ambre_core::index::Len::<DocChar>::new(1);
                self.span_under(*block, answered_span(*pos, next), page, at)
            }
            InternalTarget::Entry(entry) => {
                let (block, toc) = self
                    .tocs
                    .iter()
                    .find(|(_, toc)| toc.entries.contains(entry))?;
                // The block draws its entries one to a line, in order: the
                // entry is the line of its index.
                let index = toc.entries.iter().position(|e| e == entry)?;
                let lines = crate::logic::document::toc::lines(toc);
                let mut starts = lines.split('\n').scan(0, |start, line| {
                    let len = line.chars().count();
                    let span = *start..*start + len;
                    *start += len + 1;
                    Some(span)
                });
                let line = starts.nth(index)?;
                self.span_under(*block, Span::<RunChar>::from_usize_range(line), page, at)
            }
        }
    }

    /// Track the pointer: the suggestion under it becomes the hovered one.
    /// Answers whether that changed.
    pub fn hover(&mut self, at: Point<Px<View>>) -> bool {
        let now = self.suggestion_at(at);
        let changed = now != self.hovered;
        self.hovered = now;
        changed
    }

    /// The threads the panel lists, each at its anchor's height and stacked
    /// so none hides another (`PROSE-UI-050`). Top to bottom.
    #[must_use]
    pub fn panel_threads(&self) -> Vec<PanelThread> {
        let mut anchors = self.thread_anchors();
        anchors.sort_by(|a, b| a.y.get().total_cmp(&b.y.get()));
        let heights: Vec<Px<View>> = anchors.iter().map(|anchor| anchor.y).collect();
        anchors
            .iter()
            .zip(stack(&heights, THREAD_ROOM))
            .filter_map(|(anchor, y)| {
                let thread = self
                    .comments
                    .iter()
                    .find(|thread| thread.comment_id == anchor.comment_id)?;
                Some(PanelThread {
                    thread: thread.clone(),
                    y,
                })
            })
            .collect()
    }

    /// The reply drafts whose thread left the panel, each with how it left
    /// when the draft held text, so a notice is owed (`PROSE-UI-232`). A draft whose thread is still open
    /// stays, wherever the thread moved (`PROSE-UI-231`).
    #[must_use]
    pub fn lost_drafts(
        &self,
        drafts: &HashMap<Id<Comment>, String>,
    ) -> Vec<(Id<Comment>, Option<LostReply>)> {
        drafts
            .iter()
            .filter_map(|(id, text)| {
                let why = match self.comments.iter().find(|t| t.comment_id == *id) {
                    None => LostReply::Deleted,
                    Some(thread) if thread.resolved == ambre_core::ThreadState::Resolved => {
                        LostReply::Resolved
                    }
                    Some(thread) if thread.orphaned == crate::message::AnchorState::Orphaned => {
                        LostReply::Orphaned
                    }
                    Some(_) => return None,
                };
                Some((*id, (!text.trim().is_empty()).then_some(why)))
            })
            .collect()
    }

    /// Act on what the chrome asked. Answers the command to send, if any; a
    /// focus moves the view and sends nothing.
    pub fn take_intent(
        &mut self,
        intent: AnnotationIntent,
        now: Instant<Authored>,
    ) -> Option<ProseCommand> {
        Some(match intent {
            AnnotationIntent::Focus { comment_id } => {
                let thread = self.comments.iter().find(|t| t.comment_id == comment_id)?;
                let block = thread.anchor_block?;
                self.reveal_block(block);
                return None;
            }
            AnnotationIntent::Reply { comment_id, text } => {
                if text.trim().is_empty() {
                    return None;
                }
                ProseCommand::ReplyToComment {
                    comment_id,
                    text,
                    now,
                }
            }
            AnnotationIntent::Resolve { comment_id } => ProseCommand::ResolveComment { comment_id },
            // A thread anchors in one block: over a selection of several,
            // it takes the part in the first (`PROSE-UI-262`).
            AnnotationIntent::Comment { text } => {
                if text.trim().is_empty() {
                    return None;
                }
                let ((block_id, start), (last, end)) = self.selection()?;
                let end = if last == block_id {
                    end
                } else {
                    self.block_len(block_id).as_end()
                };
                ProseCommand::AddComment {
                    block_id,
                    range: Span::<DocChar>::new(start, end),
                    text,
                    now,
                }
            }
            AnnotationIntent::Accept { suggestion_id } => {
                self.hovered = None;
                ProseCommand::AcceptSuggestion { suggestion_id }
            }
            AnnotationIntent::Reject { suggestion_id } => {
                self.hovered = None;
                ProseCommand::RejectSuggestion { suggestion_id }
            }
            AnnotationIntent::Spelling(pick) => {
                let SpellingMenu {
                    block_id,
                    range,
                    suggestions,
                } = self.spelling.take()?;
                match pick {
                    crate::ui::commands::SpellingPick::Suggestion(at) => {
                        let Offered::Ready(found) = suggestions else {
                            return None;
                        };
                        ProseCommand::CorrectSpelling {
                            block_id,
                            range,
                            replacement: found.get(at.to_index()?)?.clone(),
                        }
                    }
                    crate::ui::commands::SpellingPick::IgnoreAll => {
                        ProseCommand::IgnoreSpelling { block_id, range }
                    }
                    crate::ui::commands::SpellingPick::AddToDictionary => {
                        ProseCommand::AddToDictionary { block_id, range }
                    }
                }
            }
            // Following writes nothing: a reference asks the Logic thread
            // where its target is, and an entry moves the view alone
            // (`PROSE-UI-086`, `PROSE-UI-083`).
            AnnotationIntent::Go => match self.go_to.take()?.target {
                InternalTarget::Reference(block_id, pos) => {
                    ProseCommand::FollowCrossRef { block_id, pos }
                }
                InternalTarget::Entry(entry) => {
                    self.follow_toc_entry(&entry);
                    return None;
                }
            },
            // The mode the Logic thread last reported decides the toggle.
            // Two presses before its answer ask for one mode twice, so the
            // mode never flips back unseen.
            AnnotationIntent::ToggleSuggesting => ProseCommand::EnableTrackChanges {
                mode: self.edit_mode.toggled(),
            },
        })
    }

    /// Where each open, anchored thread starts on the canvas, in the order
    /// the Logic thread listed them. A thread whose block is not laid out
    /// is left out.
    #[must_use]
    pub fn thread_anchors(&self) -> Vec<ThreadAnchor> {
        self.comments
            .iter()
            .filter(|thread| {
                thread.orphaned == crate::message::AnchorState::Anchored
                    && thread.resolved == ambre_core::ThreadState::Open
            })
            .filter_map(|thread| {
                let block = thread.anchor_block?;
                let index = self.flow_index(&tree_id(block))?;
                let layout = self.shaped.block(index)?;
                let caret = self
                    .shaped
                    .blocks
                    .get(&layout.block_id)?
                    .data()
                    .caret_box(thread.anchor_start.as_axis::<RunChar>());
                let top = Px::<Doc>::new(caret.y0 as f32);
                let (page, piece) = self.fragment_at(block, top)?;
                let at = self.to_screen(block, page, piece, Point::new(Px::<Doc>::ZERO, top));
                Some(ThreadAnchor {
                    comment_id: thread.comment_id,
                    y: at.y,
                })
            })
            .collect()
    }
}

/// A place inside the document that a press with the platform's modifier
/// follows (`PROSE-UI-085`, `PROSE-UI-082`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum InternalTarget {
    /// A cross reference: its block and its offset.
    Reference(BlockId, ambre_core::index::Pos<crate::message::DocChar>),
    /// An entry of a table of contents.
    Entry(crate::message::TocEntry),
}

/// The unit tests of the `annotate` module.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "annotate_tests.rs"]
mod tests;
