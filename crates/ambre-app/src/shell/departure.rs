// ambre-app/src/shell/departure.rs
// The dialog that asks before the user leaves a document, a space or a
// channel (`SYNC-418`), and the acts of each answer. Every decision lives in
// `departure_form_state`, tested with no browser.

use crate::departure_form_state::{Ask, Msg, Question, State, Subject, Trouble};
use crate::home::HomeState;
use crate::outbox::ShellOutbox;
use crate::trash;
use ambre_bus::{MemberInfo, RestCommand, Role};
use ambre_chrome::commands::{tr, trf};
use ambre_chrome::{ConfirmDialog, For, Show, Toasts};
use ambre_client_core::{ChannelVisibility, SettingChange};
use ambre_core::id::{Document, Id, User};
use ambre_core::{Instant, Validated, Visibility};
use ambre_logic::app::{LogicCommand, UiEvent};
use ambre_murmure::message::LogicCommand as MurmureLogic;
use ambre_murmure::ui::channel_menu::{self, Parting};
use leptos::prelude::*;

/// Where the departures of the page act: the state they stand in, the toasts
/// and the queue to the Logic thread.
#[derive(Clone, Copy)]
pub(crate) struct Departures {
    home: HomeState,
    toasts: Toasts,
    to_logic: StoredValue<ShellOutbox, LocalStorage>,
}

impl Departures {
    pub(crate) fn new(home: HomeState, toasts: Toasts, to_logic: ShellOutbox) -> Self {
        Self {
            home,
            toasts,
            to_logic: StoredValue::new_local(to_logic),
        }
    }

    /// Tell the state what happened, and do what it asks.
    pub(crate) fn tell(self, msg: Msg) {
        let mut next = Some(msg);
        // A command the queue refused gets no answer, so its failure is told
        // at once.
        while let Some(msg) = next.take() {
            let ask = self.home.departure.try_update(|s| s.update(msg)).flatten();
            next = ask.and_then(|ask| self.run(ask));
        }
    }

    /// Hear `ev`. Answers whether the dialog tells it, so that no notice
    /// repeats it.
    pub(crate) fn hear(self, ev: &UiEvent) -> bool {
        let Some(msg) = Msg::of(ev) else {
            return false;
        };
        let told = match msg {
            Msg::Refused { request } => self.home.departure.with_untracked(|s| s.tells(request)),
            _ => false,
        };
        self.tell(msg);
        told
    }

    /// Leave the document `document_id`, whose name in a list is `name`.
    pub(crate) fn leave_document(
        self,
        document_id: Id<Document>,
        name: Option<&Validated<ambre_core::Name>>,
        me: Option<Id<User>>,
    ) {
        let name = name
            .map(|name| name.as_str().trim())
            .filter(|name| !name.is_empty())
            .unwrap_or(tr!("this document"))
            .to_owned();
        self.tell(Msg::LeavePressed {
            subject: Subject::Document(document_id),
            name,
            me,
            request: ambre_bus::next_request(),
        });
    }

    /// Run what a menu of Murmure asked.
    pub(crate) fn part(self, parting: Parting, me: Option<Id<User>>) {
        let request = ambre_bus::next_request();
        match parting {
            Parting::LeaveSpace { space, name } => self.tell(Msg::LeavePressed {
                subject: Subject::Space(space),
                name,
                me,
                request,
            }),
            Parting::LeaveChannel {
                channel,
                space,
                visibility,
                name,
            } => self.tell(Msg::LeavePressed {
                subject: Subject::Channel {
                    channel,
                    space,
                    visibility,
                },
                name,
                me,
                request,
            }),
            Parting::LeaveDirect { channel, name } => self.tell(Msg::LeavePressed {
                subject: Subject::Direct(channel),
                name,
                me,
                request,
            }),
            Parting::DeleteSpace { space, name } => self.trash(space.document_id(), &name),
            Parting::DeleteChannel {
                channel,
                space,
                name,
            } => self.tell(Msg::DeletePressed {
                channel,
                space,
                name,
            }),
        }
    }

    /// Put a document or a space in the trash, as the home does.
    fn trash(self, document_id: Id<Document>, name: &str) {
        let ask = trash::Ask::Delete {
            document_id,
            name: Validated::<ambre_core::Name>::parse(name.to_owned()).ok(),
        };
        self.to_logic.with_value(|outbox| {
            let _ = crate::home::send(self.home.trash, outbox, ask);
        });
    }

    /// Do what the state asks. Answers what the state must learn at once.
    fn run(self, ask: Ask) -> Option<Msg> {
        let (command, refused) = match ask {
            Ask::List { subject, request } => {
                let command = match subject {
                    Subject::Document(document_id) => LogicCommand::Rest {
                        id: request,
                        cmd: RestCommand::ListDocumentMembers { document_id },
                    },
                    Subject::Space(space) => LogicCommand::Rest {
                        id: request,
                        cmd: RestCommand::ListDocumentMembers {
                            document_id: space.document_id(),
                        },
                    },
                    Subject::Channel { channel, .. } | Subject::Direct(channel) => {
                        murmure(channel_menu::list_members(channel, request))
                    }
                };
                (command, Msg::Refused { request })
            }
            Ask::HandOn {
                document_id,
                heir,
                request,
            } => (
                LogicCommand::Rest {
                    id: request,
                    cmd: RestCommand::UpdateDocumentMemberRole {
                        document_id,
                        user_id: heir,
                        role: Role::Owner,
                    },
                },
                Msg::Refused { request },
            ),
            Ask::Leave { subject, request } => {
                let command = match subject {
                    Subject::Document(document_id) => LogicCommand::Rest {
                        id: request,
                        cmd: RestCommand::LeaveDocument { document_id },
                    },
                    Subject::Space(space) => LogicCommand::Rest {
                        id: request,
                        cmd: RestCommand::LeaveDocument {
                            document_id: space.document_id(),
                        },
                    },
                    Subject::Channel { channel, space, .. } => {
                        murmure(channel_menu::leave_channel(space, channel))
                    }
                    Subject::Direct(channel) => {
                        murmure(channel_menu::leave_direct(channel, wall_clock()))
                    }
                };
                (command, Msg::Refused { request })
            }
            Ask::DeleteChannel { channel, space } => (
                murmure(channel_menu::delete_channel(space, channel, wall_clock())),
                Msg::ChannelFailed(channel),
            ),
            Ask::Hide(channel) => {
                let change = SettingChange::ChannelVisibility(channel, ChannelVisibility::Hidden);
                self.to_logic
                    .with_value(|outbox| outbox.send(LogicCommand::ChangeSetting { change }));
                return None;
            }
            Ask::DeleteDocument { document_id, name } => {
                self.trash(document_id, &name);
                return None;
            }
            Ask::TellDeleted { name, meta } => {
                let text = trf!("{channel} is in the trash.", channel = name);
                match meta {
                    Some(meta) => self.to_logic.with_value(|outbox| {
                        let document_id = meta.document_id();
                        crate::home::offer_undo(self.home, self.toasts, outbox, document_id, text);
                    }),
                    None => self.toasts.info(text),
                }
                return None;
            }
        };
        let sent = self
            .to_logic
            .with_value(|outbox| outbox.send(command).accepted());
        (!sent).then_some(refused)
    }
}

/// Now, which the view stamps: the Logic thread reads no clock.
fn wall_clock() -> Instant<ambre_core::Authored> {
    Instant::new(js_sys::Date::now() as u64)
}

/// A command of Murmure as the shell sends it. It carries no document command,
/// so it retypes as any.
fn murmure(command: MurmureLogic) -> LogicCommand {
    command.map(|never| match never {})
}

/// The words of a question: what it says, and the button.
struct Words {
    /// What the act does, then what the user cannot take back.
    first: String,
    last: &'static str,
    /// What the others keep, and the way that loses nothing. Empty but for a
    /// direct message.
    then: String,
    act: String,
}

/// The dialog, over the state of [`HomeState`].
#[component]
pub(crate) fn DepartureDialog(state: RwSignal<State>, tell: Callback<Msg>) -> impl IntoView {
    let shown = Memo::new(move |_| state.with(State::shown));
    let words = move || state.with(words_of);
    let heirs = Memo::new(move |_| match state.with(State::question) {
        Some(Question::NameOwner) => state.with(State::heirs),
        _ => Vec::new(),
    });
    let trouble = move || state.with(|s| s.trouble().map(|t| trouble_words(s, t)));
    let unread = move || state.with(|s| s.trouble() == Some(Trouble::Unread));
    view! {
        <ConfirmDialog
            asked=Signal::derive(move || shown.get().is_some())
            title=Signal::derive(move || state.with(title_of))
            on_cancel=Callback::new(move |()| tell.run(Msg::Cancelled))
        >
            {move || words().map(|w| view! { <p>{w.first}" "<b>{w.last}</b>" "{w.then}</p> })}
            <Show when=move || !heirs.get().is_empty()>
                <div class="ambre-heirs" role="radiogroup" aria-label=tr!("Next owner")>
                    <For each=move || heirs.get() key=|m| m.user_id let:heir>
                        <Heir state=state heir=heir tell=tell />
                    </For>
                </div>
            </Show>
            {move || trouble().map(|words| view! {
                <p class="ambre-share-trouble" role="alert">{words}</p>
            })}
            <div class="ambre-confirm-actions">
                <button
                    r#type="button"
                    class="ambre-btn-secondary"
                    on:click=move |_| tell.run(Msg::Cancelled)
                >
                    {tr!("Cancel")}
                </button>
                <Show when=move || matches!(shown.get(), Some(Subject::Direct(_)))>
                    <button
                        r#type="button"
                        class="ambre-btn-secondary ambre-departure-hide"
                        on:click=move |_| tell.run(Msg::HideChosen)
                    >
                        {tr!("Hide instead")}
                    </button>
                </Show>
                <Show
                    when=unread
                    fallback=move || view! {
                        <button
                            r#type="button"
                            class="ambre-btn-danger ambre-departure-confirm"
                            prop:disabled=move || !state.with(State::confirmable)
                            on:click=move |_| tell.run(Msg::Confirmed { request: ambre_bus::next_request() })
                        >
                            {move || words().map_or_else(|| tr!("Leave").to_owned(), |w| w.act)}
                        </button>
                    }
                >
                    <button
                        r#type="button"
                        class="ambre-btn-secondary ambre-departure-retry"
                        on:click=move |_| tell.run(Msg::Retried { request: ambre_bus::next_request() })
                    >
                        {tr!("Retry")}
                    </button>
                </Show>
            </div>
        </ConfirmDialog>
    }
}

/// One member who can own the place next.
#[component]
fn Heir(state: RwSignal<State>, heir: MemberInfo, tell: Callback<Msg>) -> impl IntoView {
    let user = heir.user_id;
    let picked = move || state.with(|s| s.heir().map(|m| m.user_id) == Some(user));
    let role = match heir.role {
        Role::Owner => tr!("Owner"),
        Role::Editor => tr!("Editor"),
        Role::Viewer | Role::Admin | Role::Member => tr!("Viewer"),
    };
    view! {
        <label class="ambre-heir">
            <input
                r#type="radio"
                name="ambre-heir"
                prop:checked=picked
                on:change=move |_| tell.run(Msg::HeirPicked(user))
            />
            <span class="ambre-heir-name">{heir.display_name.as_str().to_owned()}</span>
            <span class="ambre-heir-role">{role}</span>
        </label>
    }
}

/// The title stands before the members came back, so it asks the plainer
/// question first.
fn title_of(state: &State) -> String {
    let name = state.name();
    if matches!(state.shown(), Some(Subject::Direct(_))) {
        return trf!("Leave the conversation with {name}?", name = name);
    }
    match state.question() {
        Some(Question::NameOwner) => trf!("Who owns {place} after you?", place = name),
        Some(Question::Erase) => trf!("Leave and erase {place}?", place = name),
        Some(Question::Delete) => trf!("Delete {place}?", place = name),
        Some(Question::Leave) | None => trf!("Leave {place}?", place = name),
    }
}

fn words_of(state: &State) -> Option<Words> {
    let subject = state.shown()?;
    Some(match (state.question()?, subject) {
        (Question::NameOwner, subject) => {
            let first = match subject {
                Subject::Space(_) => tr!(
                    "You are its only owner. The person you name manages its members and its channels. You then leave every channel of the space, the private ones too. Your direct messages stay."
                ),
                Subject::Document(_) | Subject::Channel { .. } | Subject::Direct(_) => {
                    tr!("You are its only owner. The person you name manages its members.")
                }
            };
            let heir = state
                .heir()
                .map(|m| m.display_name.as_str().to_owned())
                .unwrap_or_default();
            Words {
                first: first.to_owned(),
                last: "",
                then: String::new(),
                act: trf!("Make {name} owner and leave", name = heir),
            }
        }
        (Question::Erase, Subject::Direct(_)) => Words {
            first: tr!("It goes from all your devices, with its history.").to_owned(),
            last: tr!("Nobody else is in it, so its messages are erased for good."),
            then: tr!("To clear the list and keep the messages, hide it.").to_owned(),
            act: tr!("Leave and erase").to_owned(),
        },
        (Question::Leave, Subject::Direct(_)) => {
            let keeps = match state.only_other() {
                Some(other) => trf!("{name} keeps it.", name = other.display_name.as_str()),
                None => tr!("The others keep it.").to_owned(),
            };
            Words {
                first: tr!("It goes from all your devices, with its history.").to_owned(),
                last: tr!("You cannot get it back, and nobody can write to you there."),
                then: format!(
                    "{keeps} {}",
                    tr!("To clear the list and keep the messages, hide it.")
                ),
                act: tr!("Leave").to_owned(),
            }
        }
        (Question::Erase, _) => Words {
            first: tr!("You are its last member.").to_owned(),
            last: tr!(
                "Leaving erases the channel and its messages for good. No trash keeps it, since nobody would be left to restore it."
            ),
            then: String::new(),
            act: tr!("Leave and erase").to_owned(),
        },
        (Question::Delete, _) => Words {
            first: tr!("You are its only member, so nobody would be left in it.").to_owned(),
            last: tr!("It waits 30 days in your trash, where you can restore it."),
            then: String::new(),
            act: tr!("Delete").to_owned(),
        },
        (Question::Leave, Subject::Space(_)) => Words {
            first: tr!(
                "You leave its channels too, the private ones included, and their keys change. Your direct messages stay."
            )
            .to_owned(),
            last: tr!("Only an owner can invite you back."),
            then: String::new(),
            act: tr!("Leave the space").to_owned(),
        },
        (Question::Leave, Subject::Channel { visibility, .. }) => Words {
            first: tr!("Its key changes, so you read nothing written after you leave.").to_owned(),
            last: match visibility {
                Visibility::Private => tr!("Only a member can invite you back."),
                Visibility::Public => "",
            },
            then: String::new(),
            act: tr!("Leave channel").to_owned(),
        },
        (Question::Leave, Subject::Document(_)) => Words {
            first: tr!("Its key changes, so you read nothing written after you leave.").to_owned(),
            last: tr!("Only an owner can invite you back."),
            then: String::new(),
            act: tr!("Leave document").to_owned(),
        },
    })
}

fn trouble_words(state: &State, trouble: Trouble) -> String {
    match trouble {
        Trouble::Unread => tr!("The members did not load").to_owned(),
        Trouble::NotHandedOn => {
            let name = state
                .heir()
                .map(|m| m.display_name.as_str().to_owned())
                .unwrap_or_default();
            trf!(
                "{name} is not an owner: the server refused it. You are still here.",
                name = name
            )
        }
        Trouble::NotLeft if matches!(state.shown(), Some(Subject::Direct(_))) => {
            tr!("You did not leave the conversation: the server did not answer.").to_owned()
        }
        Trouble::NotLeft => tr!("You are still here: the server refused it.").to_owned(),
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "departure_tests.rs"]
mod tests;
