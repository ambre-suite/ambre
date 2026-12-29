//! The form state of the dialog a departure opens: a document, a space, or a
//! channel of Murmure (`ambre-spec-membership.md`, `CHROME-693`).
//!
//! It reads the members first, because they decide the question. The only owner
//! names who owns the place next, and a user who is alone has nobody to leave
//! it to. The delete of a channel runs here too, since both answer on the same
//! event. The view is `shell::departure`.

use ambre_bus::{Consent, MemberInfo, MemberStanding, Request, RestEvent, Role};
use ambre_core::id::{Channel, Document, Id, Meta, Space, User};
use ambre_core::{Seq, Visibility};
use ambre_logic::app::UiEvent;
use ambre_murmure::ui::channel_menu::Parted;

/// What the user leaves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Subject {
    /// A document of Prose, Trame or Toile.
    Document(Id<Document>),
    /// A space of Murmure, with its channels.
    Space(Id<Space>),
    /// A channel of `space`.
    Channel {
        channel: Id<Channel>,
        space: Id<Space>,
        visibility: Visibility,
    },
    /// A direct message.
    Direct(Id<Channel>),
}

/// What the dialog asks, once the members are read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Question {
    /// Whether to leave. An owner stays, where the place needs one.
    Leave,
    /// Who owns the place next, of [`State::heirs`].
    NameOwner,
    /// Whether to erase a private channel, of which the user is the last
    /// member.
    Erase,
    /// Whether to delete a document or a space the user is alone in.
    Delete,
}

/// What did not happen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Trouble {
    /// The members did not load.
    Unread,
    /// The heir does not own the place, so the user is still in it.
    NotHandedOn,
    /// The user is still in the place.
    NotLeft,
}

/// Where the departure stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Phase {
    /// The members are on their way.
    Reading(Seq<Request>),
    /// The user has not answered yet, or a listing failed.
    #[default]
    Asking,
    /// The heir is on their way to own the place.
    HandingOn(Seq<Request>),
    /// The departure left.
    Leaving(Seq<Request>),
}

/// One departure, from the press to its end.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Departure {
    subject: Subject,
    /// The name of the place, for the words.
    name: String,
    me: Option<Id<User>>,
    phase: Phase,
    /// `None` until the members came back, with the document that lists them.
    held: Option<(Id<Document>, Vec<MemberInfo>)>,
    heir: Option<Id<User>>,
    trouble: Option<Trouble>,
}

/// What the dialog decides from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct State {
    departure: Option<Departure>,
    /// The channels on their way to the trash, with their names.
    deletes: Vec<(Id<Channel>, String)>,
}

/// What happened.
#[derive(Clone, Debug)]
pub(crate) enum Msg {
    /// A control that leaves was pressed.
    LeavePressed {
        subject: Subject,
        name: String,
        me: Option<Id<User>>,
        request: Seq<Request>,
    },
    /// The control that deletes a channel was pressed.
    DeletePressed {
        channel: Id<Channel>,
        space: Id<Space>,
        name: String,
    },
    /// Retry was pressed after a listing that failed.
    Retried { request: Seq<Request> },
    /// The members came back.
    Listed {
        document_id: Id<Document>,
        request: Seq<Request>,
        members: Vec<MemberInfo>,
    },
    /// The next owner was picked.
    HeirPicked(Id<User>),
    /// The question was answered yes.
    Confirmed { request: Seq<Request> },
    /// The question was answered no.
    Cancelled,
    /// Hide the direct message in place of leaving it.
    HideChosen,
    /// The heir owns the place. The departure may leave under `next`.
    HandedOn {
        request: Seq<Request>,
        next: Seq<Request>,
    },
    /// The relay holds the user out of the document or the space.
    DocumentLeft { request: Seq<Request> },
    /// The relay holds the user out of the channel.
    ChannelLeft(Id<Channel>),
    /// The channel is in the trash.
    ChannelDeleted {
        channel: Id<Channel>,
        /// The document a restore names. `None` when this client never read
        /// it.
        meta: Option<Id<Meta>>,
    },
    /// The relay refused what was asked of the channel, or never answered.
    ChannelFailed(Id<Channel>),
    /// A request failed.
    Refused { request: Seq<Request> },
}

impl Msg {
    /// What an event of the Logic thread tells, if anything.
    pub(crate) fn of(ev: &UiEvent) -> Option<Self> {
        Some(match ev {
            UiEvent::ApiError {
                id: Some(request), ..
            } => Self::Refused { request: *request },
            UiEvent::Rest {
                id: Some(request),
                evt,
            } => match evt {
                RestEvent::DocumentMembers {
                    document_id,
                    members,
                } => Self::Listed {
                    document_id: *document_id,
                    request: *request,
                    members: members.clone(),
                },
                RestEvent::MemberRoleUpdated { .. } => Self::HandedOn {
                    request: *request,
                    next: ambre_bus::next_request(),
                },
                RestEvent::DocumentLeft { .. } => Self::DocumentLeft { request: *request },
                _ => return None,
            },
            _ => match Parted::of(ev)? {
                Parted::Gone(channel) => Self::ChannelLeft(channel),
                Parted::Deleted { channel, meta } => Self::ChannelDeleted { channel, meta },
                Parted::Failed(channel) => Self::ChannelFailed(channel),
            },
        })
    }
}

/// What the view must do outside.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Ask {
    /// List the members of `subject`.
    List {
        subject: Subject,
        request: Seq<Request>,
    },
    /// Make `heir` an owner of `document_id`.
    HandOn {
        document_id: Id<Document>,
        heir: Id<User>,
        request: Seq<Request>,
    },
    /// Leave `subject`.
    Leave {
        subject: Subject,
        request: Seq<Request>,
    },
    /// Hide a direct message from the sidebar.
    Hide(Id<Channel>),
    /// Put a document or a space in the trash.
    DeleteDocument {
        document_id: Id<Document>,
        name: String,
    },
    /// Put a channel in the trash.
    DeleteChannel {
        channel: Id<Channel>,
        space: Id<Space>,
    },
    /// Say that the channel is in the trash, and offer the undo when `meta`
    /// names what to restore.
    TellDeleted {
        name: String,
        meta: Option<Id<Meta>>,
    },
}

/// The members `me` can hand a place to. One who never answered the request
/// is no member yet, and one the log removed is none any more.
pub(crate) fn heirs(members: &[MemberInfo], me: Option<Id<User>>) -> Vec<MemberInfo> {
    members
        .iter()
        .filter(|member| {
            Some(member.user_id) != me
                && member.consent == Consent::Accepted
                && member.standing != MemberStanding::Revoked
        })
        .cloned()
        .collect()
}

impl State {
    /// Every decision of the dialog.
    pub(crate) fn update(&mut self, msg: Msg) -> Option<Ask> {
        match msg {
            Msg::LeavePressed {
                subject,
                name,
                me,
                request,
            } => {
                // Any member of the space joins a public channel again, so
                // its departure asks nothing.
                let public = is_public(subject);
                self.departure = Some(Departure {
                    subject,
                    name,
                    me,
                    phase: if public {
                        Phase::Leaving(request)
                    } else {
                        Phase::Reading(request)
                    },
                    held: None,
                    heir: None,
                    trouble: None,
                });
                Some(if public {
                    Ask::Leave { subject, request }
                } else {
                    Ask::List { subject, request }
                })
            }
            Msg::DeletePressed {
                channel,
                space,
                name,
            } => {
                if self.deletes.iter().any(|(id, _)| *id == channel) {
                    return None;
                }
                self.deletes.push((channel, name));
                Some(Ask::DeleteChannel { channel, space })
            }
            Msg::Retried { request } => {
                let departure = self.departure.as_mut()?;
                if departure.trouble != Some(Trouble::Unread) {
                    return None;
                }
                departure.trouble = None;
                departure.phase = Phase::Reading(request);
                Some(Ask::List {
                    subject: departure.subject,
                    request,
                })
            }
            Msg::Listed {
                document_id,
                request,
                members,
            } => {
                let departure = self.awaiting(Phase::Reading(request))?;
                departure.phase = Phase::Asking;
                departure.heir = departure.heirs_of(&members).first().map(|m| m.user_id);
                departure.held = Some((document_id, members));
                None
            }
            Msg::HeirPicked(user) => {
                let departure = self.awaiting(Phase::Asking)?;
                if departure.heirs().iter().any(|m| m.user_id == user) {
                    departure.heir = Some(user);
                }
                None
            }
            Msg::Confirmed { request } => self.confirmed(request),
            Msg::Cancelled => {
                // What left is not taken back: its answer closes the dialog.
                if matches!(
                    self.departure.as_ref()?.phase,
                    Phase::Reading(_) | Phase::Asking
                ) {
                    self.departure = None;
                }
                None
            }
            Msg::HideChosen => {
                let departure = self.departure.as_ref()?;
                let Subject::Direct(channel) = departure.subject else {
                    return None;
                };
                // A leave already on its way is not turned into a hide.
                if !matches!(departure.phase, Phase::Reading(_) | Phase::Asking) {
                    return None;
                }
                self.departure = None;
                Some(Ask::Hide(channel))
            }
            Msg::HandedOn { request, next } => {
                let departure = self.awaiting(Phase::HandingOn(request))?;
                departure.phase = Phase::Leaving(next);
                // The user is no only owner now, whatever becomes of the
                // departure.
                let heir = departure.heir;
                let rows = departure.held.iter_mut().flat_map(|(_, rows)| rows);
                for row in rows.filter(|m| Some(m.user_id) == heir) {
                    row.role = Role::Owner;
                }
                Some(Ask::Leave {
                    subject: departure.subject,
                    request: next,
                })
            }
            Msg::DocumentLeft { request } => {
                self.awaiting(Phase::Leaving(request))?;
                self.departure = None;
                None
            }
            Msg::ChannelLeft(channel) => {
                if self.leaves(channel) {
                    self.departure = None;
                }
                None
            }
            Msg::ChannelDeleted { channel, meta } => {
                let name = self.take_delete(channel)?;
                Some(Ask::TellDeleted { name, meta })
            }
            Msg::ChannelFailed(channel) => {
                // The notices of Murmure say that a channel did not change.
                if self.take_delete(channel).is_none() && self.leaves(channel) {
                    self.not_left();
                }
                None
            }
            Msg::Refused { request } => match self.departure.as_mut()? {
                departure if departure.phase == Phase::Reading(request) => {
                    departure.phase = Phase::Asking;
                    departure.trouble = Some(Trouble::Unread);
                    None
                }
                departure if departure.phase == Phase::HandingOn(request) => {
                    departure.phase = Phase::Asking;
                    departure.trouble = Some(Trouble::NotHandedOn);
                    None
                }
                departure if departure.phase == Phase::Leaving(request) => {
                    self.not_left();
                    None
                }
                _ => None,
            },
        }
    }

    fn confirmed(&mut self, request: Seq<Request>) -> Option<Ask> {
        let question = self.question()?;
        let departure = self.awaiting(Phase::Asking)?;
        let document_id = departure.held.as_ref()?.0;
        let subject = departure.subject;
        departure.trouble = None;
        match question {
            Question::Leave | Question::Erase => {
                departure.phase = Phase::Leaving(request);
                Some(Ask::Leave { subject, request })
            }
            Question::NameOwner => {
                let heir = departure.heir?;
                departure.phase = Phase::HandingOn(request);
                Some(Ask::HandOn {
                    document_id,
                    heir,
                    request,
                })
            }
            Question::Delete => {
                let name = std::mem::take(&mut departure.name);
                self.departure = None;
                Some(Ask::DeleteDocument { document_id, name })
            }
        }
    }

    /// The departure failed. The dialog says so, where one stands.
    fn not_left(&mut self) {
        let Some(departure) = self.departure.as_mut() else {
            return;
        };
        if is_public(departure.subject) {
            self.departure = None;
        } else {
            departure.phase = Phase::Asking;
            departure.trouble = Some(Trouble::NotLeft);
        }
    }

    /// The departure, when it stands at `phase`.
    fn awaiting(&mut self, phase: Phase) -> Option<&mut Departure> {
        self.departure.as_mut().filter(|d| d.phase == phase)
    }

    /// Whether the departure from `channel` waits for its answer.
    fn leaves(&self, channel: Id<Channel>) -> bool {
        self.departure.as_ref().is_some_and(|d| {
            matches!(d.subject, Subject::Channel { channel: held, .. } | Subject::Direct(held) if held == channel)
                && matches!(d.phase, Phase::Leaving(_))
        })
    }

    fn take_delete(&mut self, channel: Id<Channel>) -> Option<String> {
        let at = self.deletes.iter().position(|(id, _)| *id == channel)?;
        Some(self.deletes.swap_remove(at).1)
    }

    /// What the dialog shows, `None` while none stands.
    pub(crate) fn shown(&self) -> Option<Subject> {
        let subject = self.departure.as_ref()?.subject;
        (!is_public(subject)).then_some(subject)
    }

    /// The question the members call for, `None` before they came back.
    pub(crate) fn question(&self) -> Option<Question> {
        let departure = self.departure.as_ref()?;
        let (_, rows) = departure.held.as_ref()?;
        let me = departure.me?;
        let alone = rows.iter().all(|m| m.user_id == me);
        let mine = rows.iter().find(|m| m.user_id == me).map(|m| m.role);
        // A row nobody can hand the place to asks nothing more: the relay
        // refuses the departure, and the dialog says so.
        let heirs = departure.heirs();
        let last = !heirs.is_empty() && heirs.iter().all(|m| m.role != Role::Owner);
        Some(match departure.subject {
            Subject::Channel { .. } | Subject::Direct(_) if alone => Question::Erase,
            Subject::Document(_) | Subject::Space(_) if alone => Question::Delete,
            _ if mine == Some(Role::Owner) && last => Question::NameOwner,
            _ => Question::Leave,
        })
    }

    /// The members who can own the place next: the editors first, then by
    /// name.
    pub(crate) fn heirs(&self) -> Vec<MemberInfo> {
        self.departure
            .as_ref()
            .map(Departure::heirs)
            .unwrap_or_default()
    }

    /// The one other member, when there is one alone.
    pub(crate) fn only_other(&self) -> Option<&MemberInfo> {
        let departure = self.departure.as_ref()?;
        let (_, rows) = departure.held.as_ref()?;
        let mut others = rows.iter().filter(|m| Some(m.user_id) != departure.me);
        let first = others.next()?;
        others.next().is_none().then_some(first)
    }

    pub(crate) fn heir(&self) -> Option<&MemberInfo> {
        let departure = self.departure.as_ref()?;
        let (_, rows) = departure.held.as_ref()?;
        rows.iter().find(|m| Some(m.user_id) == departure.heir)
    }

    pub(crate) fn name(&self) -> &str {
        self.departure.as_ref().map_or("", |d| &d.name)
    }

    pub(crate) fn trouble(&self) -> Option<Trouble> {
        self.departure.as_ref()?.trouble
    }

    /// Whether the user can answer yes now.
    pub(crate) fn confirmable(&self) -> bool {
        let asking = self
            .departure
            .as_ref()
            .is_some_and(|d| d.phase == Phase::Asking);
        asking
            && match self.question() {
                None => false,
                Some(Question::NameOwner) => self.heir().is_some(),
                Some(Question::Leave | Question::Erase | Question::Delete) => true,
            }
    }

    /// Whether the dialog tells the failure of `request` itself, so that no
    /// notice repeats it.
    pub(crate) fn tells(&self, request: Seq<Request>) -> bool {
        self.departure.as_ref().is_some_and(|d| {
            [
                Phase::Reading(request),
                Phase::HandingOn(request),
                Phase::Leaving(request),
            ]
            .contains(&d.phase)
        })
    }
}

impl Departure {
    fn heirs(&self) -> Vec<MemberInfo> {
        self.held
            .as_ref()
            .map(|(_, rows)| self.heirs_of(rows))
            .unwrap_or_default()
    }

    fn heirs_of(&self, rows: &[MemberInfo]) -> Vec<MemberInfo> {
        let mut heirs = heirs(rows, self.me);
        heirs.sort_by_key(|m| (m.role.as_u8(), m.display_name.as_str().to_lowercase()));
        heirs
    }
}

/// Whether `subject` is a channel every member of its space can join.
fn is_public(subject: Subject) -> bool {
    matches!(
        subject,
        Subject::Channel {
            visibility: Visibility::Public,
            ..
        }
    )
}

#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "departure_form_state_tests.rs"]
mod tests;
