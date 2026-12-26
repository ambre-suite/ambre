//! What the Review view of the context panel holds, and what each act of the
//! user does to it (`features/ambre-spec-prose-comments.md section 4`). It
//! reads no signal, so the host tier tests each act.

use std::collections::{HashMap, HashSet};

use ambre_core::id::{Comment, Id, Reply, User};
use ambre_core::{Count, ThreadState};

use crate::message::{AnchorState, CommentReply, CommentThread, ReplyOwner, SuggestionVerdict};
use crate::ui::annotate::{AnnotationIntent, LostReply};

/// The suggested changes of the review (`PROSE-UI-653`).
pub const REVIEW_CHANGES: ambre_core::StaticKey<ambre_core::PanelSections> =
    ambre_core::StaticKey::new("prose.review.changes");
/// The threads of the review (`PROSE-UI-654`).
pub const REVIEW_THREADS: ambre_core::StaticKey<ambre_core::PanelSections> =
    ambre_core::StaticKey::new("prose.review.threads");
/// The line of a finished review (`PROSE-UI-658`).
pub const REVIEW_DONE: ambre_core::StaticKey<ambre_core::PanelSections> =
    ambre_core::StaticKey::new("prose.review.done");

/// What the view counts: threads, changes and people.
pub enum Reviewed {}

impl ambre_core::NarrowCount for Reviewed {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("Reviewed");
}

/// One of the three lists of the view. A thread is in one of them alone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThreadList {
    #[default]
    Open,
    Resolved,
    /// The commented text was deleted, and nobody resolved the thread.
    Lost,
}

impl ThreadList {
    /// The lists, in the order of their tabs.
    pub const ALL: [Self; 3] = [Self::Open, Self::Resolved, Self::Lost];

    /// The list that holds `thread`.
    #[must_use]
    pub fn of(thread: &CommentThread) -> Self {
        match (thread.resolved, thread.orphaned) {
            (ThreadState::Resolved, _) => Self::Resolved,
            (ThreadState::Open, AnchorState::Orphaned) => Self::Lost,
            (ThreadState::Open, AnchorState::Anchored) => Self::Open,
        }
    }
}

/// What a card asks the user to confirm. No undo takes it back
/// (`PROSE-FEAT-296`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Erase {
    Message(Id<Reply>),
    Thread,
}

/// What a card shows beside its thread. One card shows one at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardAct {
    /// The menu of a message.
    Menu(Id<Reply>),
    /// The message as a field, which [`ReviewState::field`] holds.
    Edit(Id<Reply>),
    Ask(Erase),
}

/// A text a user wrote for a thread that left the open list first
/// (`PROSE-UI-232`).
#[derive(Clone, PartialEq, Eq)]
pub struct KeptReply {
    pub why: LostReply,
    pub text: String,
}

/// An act of the user, or what the Logic thread reports.
#[derive(Clone)]
pub enum ReviewMsg {
    /// The view opens, or closes.
    Toggle,
    Show,
    Close,
    Pick(ThreadList),
    /// The thread the user presses: the page scrolls to its words.
    Focus(Id<Comment>),
    Draft(Id<Comment>, String),
    Post(Id<Comment>),
    /// The menu of a message opens, or closes.
    Menu(Id<Comment>, Id<Reply>),
    Edit(Id<Comment>, Id<Reply>),
    EditText(String),
    Save,
    Ask(Id<Comment>, Erase),
    /// The user confirms what the card asks.
    Erase,
    Cancel,
    Resolve(Id<Comment>),
    Reopen(Id<Comment>),
    AcceptAll,
    RejectAll,
    /// The threads changed, in the order of the text.
    Threads(Vec<CommentThread>),
    /// The author of each suggested change.
    Changes(Vec<Id<User>>),
    /// The user read a kept text.
    Dismiss(KeptReply),
}

/// What the view asks of its application.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReviewAsk {
    Send(AnnotationIntent),
    /// Say how a reply was lost, since the closed view does not.
    Tell(LostReply),
}

/// Whether the context panel shows the review.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReviewShown {
    #[default]
    Closed,
    Shown,
}

/// What the view holds.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct ReviewState {
    shown: ReviewShown,
    list: ThreadList,
    threads: Vec<CommentThread>,
    /// The author of each suggested change.
    changes: Vec<Id<User>>,
    /// The thread the user works on.
    current: Option<Id<Comment>>,
    act: Option<(Id<Comment>, CardAct)>,
    /// The text of the message being edited.
    field: String,
    /// The reply being typed in each thread. It outlives the card and the
    /// view (`PROSE-UI-231`).
    drafts: HashMap<Id<Comment>, String>,
    kept: Vec<KeptReply>,
}

impl ReviewState {
    /// Take `msg` in, and answer what the application does now.
    pub fn update(&mut self, msg: ReviewMsg) -> Vec<ReviewAsk> {
        let intent = match msg {
            ReviewMsg::Toggle => {
                return self.update(match self.shown {
                    ReviewShown::Closed => ReviewMsg::Show,
                    ReviewShown::Shown => ReviewMsg::Close,
                });
            }
            ReviewMsg::Show => {
                self.shown = ReviewShown::Shown;
                None
            }
            ReviewMsg::Close => {
                self.shown = ReviewShown::Closed;
                self.act = None;
                self.current = None;
                self.kept.clear();
                None
            }
            ReviewMsg::Pick(list) => {
                self.list = list;
                self.act = None;
                None
            }
            ReviewMsg::Focus(comment_id) => {
                self.current = Some(comment_id);
                Some(AnnotationIntent::Focus { comment_id })
            }
            ReviewMsg::Draft(id, text) => {
                self.current = Some(id);
                if text.is_empty() {
                    self.drafts.remove(&id);
                } else {
                    self.drafts.insert(id, text);
                }
                None
            }
            ReviewMsg::Post(comment_id) => self
                .drafts
                .remove(&comment_id)
                .filter(|text| !text.trim().is_empty())
                .map(|text| AnnotationIntent::Reply { comment_id, text }),
            ReviewMsg::Menu(id, reply) => {
                let open = Some((id, CardAct::Menu(reply)));
                self.act = if self.act == open { None } else { open };
                None
            }
            ReviewMsg::Edit(id, reply) => {
                let text = self
                    .message(id, reply)
                    .filter(|message| message.owner == ReplyOwner::Me)
                    .map(|message| message.text.clone());
                self.act = text.is_some().then_some((id, CardAct::Edit(reply)));
                self.field = text.unwrap_or_default();
                None
            }
            ReviewMsg::EditText(text) => {
                self.field = text;
                None
            }
            ReviewMsg::Save => self.save(),
            ReviewMsg::Ask(id, erase) => {
                self.act = Some((id, CardAct::Ask(erase)));
                None
            }
            ReviewMsg::Erase => match self.act.take() {
                Some((comment_id, CardAct::Ask(Erase::Message(reply_id)))) => {
                    Some(AnnotationIntent::DeleteReply {
                        comment_id,
                        reply_id,
                    })
                }
                Some((comment_id, CardAct::Ask(Erase::Thread))) => {
                    self.drafts.remove(&comment_id);
                    Some(AnnotationIntent::DeleteThread { comment_id })
                }
                _ => None,
            },
            ReviewMsg::Cancel => {
                self.act = None;
                None
            }
            // The user closes the thread: the draft goes with it.
            ReviewMsg::Resolve(comment_id) => {
                self.drafts.remove(&comment_id);
                self.act = None;
                Some(AnnotationIntent::Resolve { comment_id })
            }
            ReviewMsg::Reopen(comment_id) => {
                self.act = None;
                Some(AnnotationIntent::Reopen { comment_id })
            }
            ReviewMsg::AcceptAll => Some(AnnotationIntent::DecideAll(SuggestionVerdict::AcceptAll)),
            ReviewMsg::RejectAll => Some(AnnotationIntent::DecideAll(SuggestionVerdict::RejectAll)),
            ReviewMsg::Threads(threads) => {
                self.threads = threads;
                return self.drop_lost();
            }
            ReviewMsg::Changes(changes) => {
                self.changes = changes;
                None
            }
            ReviewMsg::Dismiss(read) => {
                self.kept.retain(|kept| *kept != read);
                None
            }
        };
        intent.map(ReviewAsk::Send).into_iter().collect()
    }

    /// The edit of the field, when it changes the message.
    fn save(&mut self) -> Option<AnnotationIntent> {
        let (comment_id, CardAct::Edit(reply_id)) = self.act? else {
            return None;
        };
        // An emptied message is a deletion, which the menu asks for.
        if self.field.trim().is_empty() {
            return None;
        }
        self.act = None;
        let text = std::mem::take(&mut self.field);
        let kept = self.message(comment_id, reply_id)?.text == text;
        (!kept).then_some(AnnotationIntent::EditReply {
            comment_id,
            reply_id,
            text,
        })
    }

    /// Set each text aside whose thread takes no reply any more, with how the
    /// thread went (`PROSE-UI-232`). An act on a message that is gone closes.
    fn drop_lost(&mut self) -> Vec<ReviewAsk> {
        let mut lost = Vec::new();
        let mut drafts = std::mem::take(&mut self.drafts);
        drafts.retain(|id, text| {
            let why = match self.thread(*id) {
                None => LostReply::Deleted,
                Some(thread) => match ThreadList::of(thread) {
                    ThreadList::Open => return true,
                    ThreadList::Resolved => LostReply::Resolved,
                    ThreadList::Lost => LostReply::Orphaned,
                },
            };
            lost.push((why, std::mem::take(text)));
            false
        });
        self.drafts = drafts;
        let gone = self.act.is_some_and(|(id, act)| match act {
            CardAct::Menu(reply) | CardAct::Edit(reply) | CardAct::Ask(Erase::Message(reply)) => {
                self.message(id, reply).is_none()
            }
            CardAct::Ask(Erase::Thread) => self.thread(id).is_none(),
        });
        if gone && let Some((_, CardAct::Edit(_))) = self.act.take() {
            lost.push((LostReply::Deleted, std::mem::take(&mut self.field)));
        }
        lost.retain(|(_, text)| !text.trim().is_empty());
        let tell = match self.shown {
            ReviewShown::Shown => Vec::new(),
            ReviewShown::Closed => lost.iter().map(|(why, _)| ReviewAsk::Tell(*why)).collect(),
        };
        self.kept
            .extend(lost.into_iter().map(|(why, text)| KeptReply { why, text }));
        tell
    }

    /// Whether the context panel shows the review.
    #[must_use]
    pub fn shown(&self) -> ReviewShown {
        self.shown
    }

    /// The list the tabs show.
    #[must_use]
    pub fn list(&self) -> ThreadList {
        self.list
    }

    /// Every thread of the document, in the order of the text.
    #[must_use]
    pub fn threads(&self) -> &[CommentThread] {
        &self.threads
    }

    /// The threads of `list`.
    pub fn listed(&self, list: ThreadList) -> impl Iterator<Item = &CommentThread> {
        self.threads
            .iter()
            .filter(move |thread| ThreadList::of(thread) == list)
    }

    /// The number of threads in `list`.
    #[must_use]
    pub fn count(&self, list: ThreadList) -> Count<Reviewed> {
        Count::of(self.listed(list).count())
    }

    /// Thread `id`, whatever its list.
    #[must_use]
    pub fn thread(&self, id: Id<Comment>) -> Option<&CommentThread> {
        self.threads.iter().find(|thread| thread.comment_id == id)
    }

    fn message(&self, id: Id<Comment>, reply: Id<Reply>) -> Option<&CommentReply> {
        self.thread(id)?
            .replies
            .iter()
            .find(|r| r.reply_id == reply)
    }

    /// The number of suggested changes.
    #[must_use]
    pub fn changes(&self) -> Count<Reviewed> {
        Count::of(self.changes.len())
    }

    /// Whether the view still shows these authors and these threads.
    #[must_use]
    pub fn holds(&self, changes: &[Id<User>], threads: &[&CommentThread]) -> bool {
        self.changes == changes && self.threads.iter().eq(threads.iter().copied())
    }

    /// The number of people who commented or suggested a change.
    #[must_use]
    pub fn people(&self) -> Count<Reviewed> {
        let writers = self.threads.iter().flat_map(|thread| &thread.replies);
        let people: HashSet<_> = writers
            .map(|reply| reply.user_id)
            .chain(self.changes.iter().copied())
            .collect();
        Count::of(people.len())
    }

    /// Whether nothing waits for a decision: no change, and no thread that is
    /// not resolved (`PROSE-UI-658`).
    #[must_use]
    pub fn is_decided(&self) -> bool {
        self.changes.is_empty()
            && self.count(ThreadList::Open).is_zero()
            && self.count(ThreadList::Lost).is_zero()
    }

    /// Whether the view has a list to show.
    #[must_use]
    pub fn has_threads(&self) -> bool {
        !self.threads.is_empty() || !self.kept.is_empty()
    }

    /// Whether `id` is the thread the user works on.
    #[must_use]
    pub fn is_current(&self, id: Id<Comment>) -> bool {
        self.current == Some(id)
    }

    /// What the card of `id` shows beside its thread.
    #[must_use]
    pub fn act(&self, id: Id<Comment>) -> Option<CardAct> {
        self.act.and_then(|(at, act)| (at == id).then_some(act))
    }

    /// The text of the message being edited.
    #[must_use]
    pub fn field(&self) -> &str {
        &self.field
    }

    /// The reply being typed in thread `id`.
    #[must_use]
    pub fn draft(&self, id: Id<Comment>) -> &str {
        self.drafts.get(&id).map_or("", String::as_str)
    }

    /// The texts that were not posted, the oldest first.
    #[must_use]
    pub fn kept(&self) -> &[KeptReply] {
        &self.kept
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "review_tests.rs"]
mod tests;
