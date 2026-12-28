//! The form state of the dialog that shares a document and names the people of
//! a space (`ambre-spec-membership.md`, `CHROME-693`).
//!
//! It lists the members, invites one with a role, changes a role and removes a
//! member. A row shows the role asked until the answer, then the role the log
//! holds: a refusal leaves no wrong role on the screen. The view is
//! `shell::people`.

use ambre_bus::{Consent, Email, MemberInfo, Request, RestEvent, Role};
use ambre_core::id::{Document, Id, Space, User};
use ambre_core::{ApiFailure, RefusalCode, Seq};
use ambre_logic::app::UiEvent;

/// What the dialog is open on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    /// A document of Prose, Trame or Toile.
    Document(Id<Document>),
    /// A space of Murmure.
    Space(Id<Space>),
}

impl Place {
    /// The document whose log holds the members.
    pub(crate) fn document_id(self) -> Id<Document> {
        match self {
            Self::Document(document_id) => document_id,
            Self::Space(space) => space.document_id(),
        }
    }
}

/// Where the list of the members stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Listing {
    /// Asked, with no answer yet.
    #[default]
    Waiting,
    /// The rows are those of the last answer.
    Held,
    /// The last request failed, so no row shows.
    Failed,
}

/// A departure the user must confirm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Departure {
    /// This member is removed.
    Remove(Id<User>),
    /// The user leaves the document.
    Leave,
}

/// What did not happen, told in the dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Trouble {
    /// The member keeps the role they had.
    RoleRefused(Id<User>),
    /// The member is still there.
    RemovalRefused(Id<User>),
    /// No account answers to the address typed.
    NoAccount,
    /// The key of the invitee did not come.
    InviteFailed(ApiFailure),
}

/// What the user may do on one row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RowRight {
    /// Read it.
    Read,
    /// Change the role and remove the member.
    Manage,
    /// Change their own role: another owner stays.
    ChangeOwnRole,
    /// Nothing: a place keeps one owner, and the user is the only one.
    OnlyOwner,
    /// Leave the document.
    Leave,
}

/// How an address with no `@` reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BareName {
    /// The name of a development account.
    DevAccount,
    /// An address like any other, which the relay refuses.
    Address,
}

/// A change of a member that waits for its answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Change {
    Role(Id<User>, Role),
    Removal(Id<User>),
}

/// What the dialog decides from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct State {
    /// `None` while the dialog is closed.
    place: Option<Place>,
    me: Option<Id<User>>,
    listing: Listing,
    /// The latest listing asked or heard. An older one is ignored.
    latest: Option<Seq<Request>>,
    rows: Vec<MemberInfo>,
    changes: Vec<(Seq<Request>, Change)>,
    departure: Option<Departure>,
    trouble: Option<Trouble>,
    /// The address typed.
    address: String,
    /// The role the list of the invite shows.
    grant: Role,
    /// The role of the last invite sent. A key confirmed later grants it,
    /// whatever the list shows by then.
    granted: Role,
    /// The request for the key of the invitee.
    key: Option<Seq<Request>>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            place: None,
            me: None,
            listing: Listing::default(),
            latest: None,
            rows: Vec::new(),
            changes: Vec::new(),
            departure: None,
            trouble: None,
            address: String::new(),
            grant: Role::Editor,
            granted: Role::Editor,
            key: None,
        }
    }
}

/// What happened to the dialog.
#[derive(Clone, Debug)]
pub(crate) enum Msg {
    /// The dialog opened on `place`, for the user `me`.
    Opened {
        place: Place,
        me: Option<Id<User>>,
        request: Seq<Request>,
    },
    /// The dialog closed.
    Closed,
    /// Retry was pressed under a failed list.
    Retried { request: Seq<Request> },
    /// The members of `document_id` came back.
    Listed {
        document_id: Id<Document>,
        request: Option<Seq<Request>>,
        members: Vec<MemberInfo>,
    },
    /// A request succeeded.
    Done { request: Seq<Request> },
    /// A request failed.
    Refused {
        request: Seq<Request>,
        failure: ApiFailure,
    },
    /// An invite into `document_id` left for its invitee.
    Invited { document_id: Id<Document> },
    /// The address changed.
    Typed(String),
    /// A role was picked for the invitee.
    GrantPicked(Role),
    /// The invite was submitted.
    InvitePressed {
        bare: BareName,
        request: Seq<Request>,
    },
    /// A role was picked on the row of `user`.
    RolePicked {
        user: Id<User>,
        role: Role,
        request: Seq<Request>,
    },
    /// The removal of `user` was pressed on their row.
    RemovePressed(Id<User>),
    /// Leave was pressed on the user's own row.
    LeavePressed,
    /// The departure was confirmed.
    Confirmed { request: Seq<Request> },
    /// The departure was cancelled.
    Cancelled,
}

impl Msg {
    /// What an event of the Logic thread tells the dialog, if anything.
    pub(crate) fn of(ev: &UiEvent) -> Option<Self> {
        Some(match ev {
            UiEvent::ApiError {
                id: Some(request),
                failure,
                ..
            } => Self::Refused {
                request: *request,
                failure: *failure,
            },
            UiEvent::Rest { id, evt } => match evt {
                RestEvent::DocumentMembers {
                    document_id,
                    members,
                } => Self::Listed {
                    document_id: *document_id,
                    request: *id,
                    members: members.clone(),
                },
                RestEvent::InviteSent { document_id, .. } => Self::Invited {
                    document_id: *document_id,
                },
                RestEvent::InviteeKey { .. }
                | RestEvent::MemberRoleUpdated { .. }
                | RestEvent::RevocationComplete { .. } => Self::Done { request: (*id)? },
                _ => return None,
            },
            _ => return None,
        })
    }
}

/// What the view sends for the dialog, under `request`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Ask {
    /// List the members.
    List {
        document_id: Id<Document>,
        request: Seq<Request>,
    },
    /// Fetch the key of an invitee, which the user then confirms.
    FetchKey {
        document_id: Id<Document>,
        email: Email,
        request: Seq<Request>,
    },
    /// Change the role of a member.
    ChangeRole {
        document_id: Id<Document>,
        user: Id<User>,
        role: Role,
        request: Seq<Request>,
    },
    /// Remove a member, which changes the key.
    Remove {
        document_id: Id<Document>,
        user: Id<User>,
        request: Seq<Request>,
    },
    /// Leave the document.
    Leave {
        document_id: Id<Document>,
        request: Seq<Request>,
    },
}

impl State {
    /// Every decision of the dialog.
    pub(crate) fn update(&mut self, msg: Msg) -> Option<Ask> {
        match msg {
            Msg::Opened { place, me, request } => {
                *self = Self {
                    place: Some(place),
                    me,
                    latest: Some(request),
                    granted: self.granted,
                    ..Self::default()
                };
                return self.list(request);
            }
            // An invite may still wait for the user to confirm a key, in a
            // dialog of its own, so its role outlives this one.
            Msg::Closed => {
                *self = Self {
                    granted: self.granted,
                    ..Self::default()
                };
            }
            Msg::Retried { request } => return self.list(request),
            Msg::Listed {
                document_id,
                request,
                members,
            } => {
                let here = self.place.map(Place::document_id) == Some(document_id);
                let late = request.is_some() && request < self.latest;
                if here && !late {
                    self.latest = request.or(self.latest);
                    self.listing = Listing::Held;
                    self.rows = members;
                }
            }
            Msg::Done { request } => self.done(request),
            Msg::Refused { request, failure } => self.refused(request, failure),
            Msg::Invited { document_id } => {
                if self.place.map(Place::document_id) == Some(document_id) {
                    self.address.clear();
                    self.trouble = None;
                }
            }
            Msg::Typed(address) => {
                self.address = address;
                self.trouble = None;
            }
            Msg::GrantPicked(role) => {
                if self.grants().contains(&role) {
                    self.grant = role;
                }
            }
            Msg::InvitePressed { bare, request } => return self.invite(bare, request),
            Msg::RolePicked {
                user,
                role,
                request,
            } => {
                let document_id = self.place?.document_id();
                let may = matches!(
                    self.right_on(user),
                    RowRight::Manage | RowRight::ChangeOwnRole
                );
                if !may || self.role_of(user)? == role || self.waits_for(user) {
                    return None;
                }
                self.trouble = None;
                self.changes.push((request, Change::Role(user, role)));
                return Some(Ask::ChangeRole {
                    document_id,
                    user,
                    role,
                    request,
                });
            }
            Msg::RemovePressed(user) => {
                if self.right_on(user) == RowRight::Manage && !self.waits_for(user) {
                    self.departure = Some(Departure::Remove(user));
                }
            }
            Msg::LeavePressed => {
                if self
                    .me
                    .is_some_and(|me| self.right_on(me) == RowRight::Leave)
                {
                    self.departure = Some(Departure::Leave);
                }
            }
            Msg::Confirmed { request } => {
                let document_id = self.place?.document_id();
                self.trouble = None;
                // The rows may have changed under the question.
                match self.departure.take()? {
                    Departure::Leave if self.right_on(self.me?) == RowRight::Leave => {
                        return Some(Ask::Leave {
                            document_id,
                            request,
                        });
                    }
                    Departure::Remove(user) if self.right_on(user) == RowRight::Manage => {
                        self.changes.push((request, Change::Removal(user)));
                        return Some(Ask::Remove {
                            document_id,
                            user,
                            request,
                        });
                    }
                    Departure::Leave | Departure::Remove(_) => {}
                }
            }
            Msg::Cancelled => self.departure = None,
        }
        None
    }

    fn list(&mut self, request: Seq<Request>) -> Option<Ask> {
        let document_id = self.place?.document_id();
        self.listing = Listing::Waiting;
        self.latest = Some(request);
        Some(Ask::List {
            document_id,
            request,
        })
    }

    fn invite(&mut self, bare: BareName, request: Seq<Request>) -> Option<Ask> {
        let document_id = self.place?.document_id();
        let typed = self.address.trim();
        if typed.is_empty() || self.key.is_some() || self.grants().is_empty() {
            return None;
        }
        let email = if bare == BareName::DevAccount && !typed.contains('@') {
            Email::new(format!("{typed}@dev.local"))
        } else {
            Email::from(typed)
        };
        self.trouble = None;
        self.key = Some(request);
        self.granted = self.grant;
        Some(Ask::FetchKey {
            document_id,
            email,
            request,
        })
    }

    fn done(&mut self, request: Seq<Request>) {
        if self.key == Some(request) {
            self.key = None;
        }
        // The row shows the answer at once. The listing that follows says the
        // same, or corrects it.
        if let Some(at) = self.changes.iter().position(|(id, _)| *id == request) {
            match self.changes.remove(at).1 {
                Change::Role(user, role) => {
                    if let Some(row) = self.rows.iter_mut().find(|m| m.user_id == user) {
                        row.role = role;
                    }
                }
                Change::Removal(user) => self.rows.retain(|m| m.user_id != user),
            }
        }
    }

    fn refused(&mut self, request: Seq<Request>, failure: ApiFailure) {
        if self.key == Some(request) {
            self.key = None;
            self.trouble = Some(match failure {
                ApiFailure::Relay {
                    code: Some(RefusalCode::NotFound),
                    ..
                } => Trouble::NoAccount,
                failure => Trouble::InviteFailed(failure),
            });
        } else if let Some(at) = self.changes.iter().position(|(id, _)| *id == request) {
            self.trouble = Some(match self.changes.remove(at).1 {
                Change::Role(user, _) => Trouble::RoleRefused(user),
                Change::Removal(user) => Trouble::RemovalRefused(user),
            });
        } else if self.latest == Some(request) && self.listing == Listing::Waiting {
            self.listing = Listing::Failed;
            self.rows.clear();
        }
    }

    /// Whether the dialog tells the failure of `request` itself, so that no
    /// notice repeats it.
    pub(crate) fn tells(&self, request: Seq<Request>) -> bool {
        self.key == Some(request)
            || self.changes.iter().any(|(id, _)| *id == request)
            || (self.latest == Some(request) && self.listing == Listing::Waiting)
    }

    pub(crate) fn place(&self) -> Option<Place> {
        self.place
    }

    pub(crate) fn listing(&self) -> Listing {
        self.listing
    }

    pub(crate) fn rows(&self) -> &[MemberInfo] {
        &self.rows
    }

    pub(crate) fn row(&self, user: Id<User>) -> Option<&MemberInfo> {
        self.rows.iter().find(|m| m.user_id == user)
    }

    pub(crate) fn departure(&self) -> Option<Departure> {
        self.departure
    }

    pub(crate) fn trouble(&self) -> Option<Trouble> {
        self.trouble
    }

    pub(crate) fn address(&self) -> &str {
        &self.address
    }

    pub(crate) fn grant(&self) -> Role {
        self.grant
    }

    /// The role the last invite sent grants.
    pub(crate) fn granted(&self) -> Role {
        self.granted
    }

    /// Whether the key of an invitee is on its way.
    pub(crate) fn inviting(&self) -> bool {
        self.key.is_some()
    }

    /// The role the row of `user` shows: the one asked while its answer is
    /// awaited, else the one the log holds.
    pub(crate) fn role_of(&self, user: Id<User>) -> Option<Role> {
        self.changes
            .iter()
            .find_map(|(_, change)| match change {
                Change::Role(of, role) if *of == user => Some(*role),
                _ => None,
            })
            .or_else(|| self.row(user).map(|m| m.role))
    }

    /// Whether a change of `user` waits for its answer.
    pub(crate) fn waits_for(&self, user: Id<User>) -> bool {
        self.changes.iter().any(|(_, change)| match change {
            Change::Role(of, _) | Change::Removal(of) => *of == user,
        })
    }

    fn my_role(&self) -> Option<Role> {
        self.row(self.me?).map(|m| m.role)
    }

    /// What the user may do on the row of `user`. The relay refuses the rest.
    pub(crate) fn right_on(&self, user: Id<User>) -> RowRight {
        let mine = self.me == Some(user);
        match (self.my_role(), mine) {
            (Some(Role::Owner), false) => RowRight::Manage,
            (Some(Role::Owner), true) => {
                let others = self.rows.iter().any(|m| {
                    m.user_id != user && m.role == Role::Owner && m.consent == Consent::Accepted
                });
                if others {
                    RowRight::ChangeOwnRole
                } else {
                    RowRight::OnlyOwner
                }
            }
            // A space is left from its own menu, with its channels.
            (Some(_), true) if matches!(self.place, Some(Place::Document(_))) => RowRight::Leave,
            _ => RowRight::Read,
        }
    }

    /// The roles an invite of this user can grant, none for one who invites
    /// nobody. An owner of a space is named from the list, never invited.
    pub(crate) fn grants(&self) -> &'static [Role] {
        match (self.place, self.my_role()) {
            (Some(Place::Space(_)), Some(Role::Owner))
            | (Some(Place::Document(_)), Some(Role::Editor)) => &[Role::Editor, Role::Viewer],
            (Some(Place::Document(_)), Some(Role::Owner)) => {
                &[Role::Editor, Role::Viewer, Role::Owner]
            }
            _ => &[],
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[path = "people_form_state_tests.rs"]
mod tests;
