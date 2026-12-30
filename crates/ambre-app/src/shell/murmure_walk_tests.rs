//! The walk over every control of Murmure, for each state of the user and each
//! place the page shows.

use super::kept::{Again, Stir};
use super::murmure_page::{Page, follows};
use super::walk::{Gap, Styled, Visit, Walked, Width, chords, settle, walk};
use ambre_bus::Role;
use ambre_chrome::commands::ModifierKeys;
use ambre_logic::app::LogicCommand;
use ambre_murmure::MurmurePane;
use ambre_murmure::ui::commands::COMMANDS;
use leptos::prelude::*;
use wasm_bindgen_test::wasm_bindgen_test;

impl Walked for Page {
    async fn settle(&mut self) {
        Page::settle(self).await;
    }

    fn sent(&self) -> usize {
        self.sent.iter().filter(|c| !follows(c)).count()
    }

    fn writes(&self) -> usize {
        let writes = |command: &&LogicCommand| match command {
            LogicCommand::Channel { command, .. } => command.is_mutating(),
            LogicCommand::Space { command, .. } => !matches!(
                command,
                ambre_murmure::message::SpaceCommand::RefreshPresence { .. }
            ),
            _ => false,
        };
        self.sent.iter().filter(writes).count()
    }

    fn canvas(&self) -> String {
        // The id of a message is new at each opening: its rank names it.
        let mut pane = format!("{:?}", self.relay.pane.get_untracked());
        for (rank, id) in self.message_ids().iter().enumerate() {
            pane = pane.replace(&format!("{id:?}"), &format!("message {rank}"));
        }
        format!("{pane} {}", self.drawn())
    }

    async fn stir(&mut self, how: Stir) {
        let channels = self.channels;
        match how {
            Stir::Move => self.show(channels.sales).await,
            Stir::Widen => self.press_key("ArrowUp", ModifierKeys::NONE).await,
            Stir::Member => self.member_writes_in(channels.sales),
            Stir::MemberHere => {
                let shown = self.relay.pane.get_untracked().shown_channel();
                self.member_says(shown.unwrap_or(channels.general), "On my way");
            }
        }
        self.settle().await;
    }
}

/// What the page shows when a walk starts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    /// The list of the channels alone.
    List,
    /// A channel of the space.
    Channel,
    /// A direct message.
    Direct,
    /// The focus rests on a message of the user.
    Message,
    Thread,
    Members,
    Pins,
}

/// Who walks the page, and on what.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    /// The owner of the space.
    Owner,
    /// A member of it who runs nothing in it.
    Member,
    /// The owner, on a phone.
    Phone,
}

impl State {
    const fn width(self) -> Width {
        match self {
            Self::Owner | Self::Member => Width::Desktop,
            Self::Phone => Width::Phone,
        }
    }
}

async fn open(kind: Kind, state: State) -> Page {
    super::walk::forget();
    let role = if state == State::Member {
        Role::Viewer
    } else {
        Role::Owner
    };
    let mut page = Page::open(role, state.width()).await;
    let channel = page.shown_channel();
    match kind {
        Kind::List => page.go_to(MurmurePane::ChannelList).await,
        Kind::Channel => {}
        Kind::Direct => {
            let direct = page.channels.direct;
            page.show(direct).await;
        }
        Kind::Message => page.focus_own_message().await,
        Kind::Thread => {
            let root = page.message_ref(0);
            page.go_to(MurmurePane::Thread { channel, root }).await;
        }
        Kind::Members => page.go_to(MurmurePane::Members { channel }).await,
        Kind::Pins => page.go_to(MurmurePane::Pins { channel }).await,
    }
    let _ = super::page::el(".ambre-input").focus();
    page.settle().await;
    page
}

type Known = Gap<(State, Kind)>;

/// The controls that do nothing and must not. The list only shrinks.
const GAPS: &[Known] = &[];

/// The controls whose press rightly changes nothing: the page already stands
/// where they lead, or a rule says so.
const STANDS: &[Known] = &[
    Gap {
        cause: "the menu key opens the menu of the focused message, and none has the focus",
        at: |(_, kind)| kind != Kind::Message,
        controls: &["chord Menu"],
    },
    Gap {
        cause: "an empty draft sends nothing (`MURMURE-201`)",
        at: |(state, kind)| match kind {
            Kind::List => false,
            Kind::Members | Kind::Pins => state != State::Phone,
            _ => true,
        },
        controls: &["murmure-composer-send \"Send\""],
    },
    Gap {
        cause: "an empty draft sends nothing (`MURMURE-201`), in the thread too",
        at: |(state, kind)| state != State::Phone && kind == Kind::Thread,
        controls: &["murmure-composer-send \"Send\" #1"],
    },
    Gap {
        cause: "a direct message notifies of every message already",
        at: |(_, kind)| kind == Kind::Direct,
        controls: &["INPUT \"Every messageEach new message notifies.\""],
    },
    Gap {
        cause: "the colour the new space already holds",
        at: |(state, kind)| state != State::Phone || kind == Kind::List,
        controls: &["murmure-space-swatch \"Teal\""],
    },
    Gap {
        cause: "the space shown",
        at: |_| true,
        controls: &["ambre-palette-row \"Show space 1\""],
    },
    Gap {
        cause: "the space shown",
        at: |(state, kind)| state == State::Phone && kind == Kind::List,
        controls: &["murmure-space-row \"Acme\""],
    },
    Gap {
        cause: "the channel shown",
        at: |(state, kind)| state != State::Phone && matches!(kind, Kind::Channel | Kind::Message),
        controls: &["murmure-entry \"general\""],
    },
    Gap {
        cause: "the channel shown",
        at: |(_, kind)| matches!(kind, Kind::Channel | Kind::Message),
        controls: &["ambre-palette-row \"general\""],
    },
    Gap {
        cause: "the direct message shown",
        at: |(state, kind)| state != State::Phone && kind == Kind::Direct,
        controls: &["murmure-entry \"Bruno\""],
    },
    Gap {
        cause: "the direct message shown",
        at: |(_, kind)| kind == Kind::Direct,
        controls: &["ambre-palette-row \"Bruno\""],
    },
    Gap {
        cause: "the panel shown",
        at: |(state, kind)| state == State::Phone && kind == Kind::Members,
        controls: &["murmure-channel-act \"Members\""],
    },
    Gap {
        cause: "the panel shown",
        at: |(state, kind)| state == State::Phone && kind == Kind::Pins,
        controls: &["murmure-channel-act \"Pinned messages1\""],
    },
];

/// The places a change builds again by right. The list only shrinks.
const AGAIN: &[Again<(State, Kind)>] = &[];

/// Walk the page of `state` on `kind`.
async fn walk_murmure(state: State, kind: Kind) {
    let width = state.width();
    let _styled = Styled::whole(width).await;
    let visit = Visit {
        width,
        reads: false,
        common: kind == Kind::Channel,
        head: None,
    };
    let report = Box::pin(walk(
        async || Box::pin(open(kind, state)).await,
        &chords(COMMANDS),
        visit,
    ))
    .await;
    settle(
        ("murmure", width),
        &report,
        (state, kind),
        &[GAPS, STANDS],
        AGAIN,
    );
}

/// The writes of another member reach the view, so a walk compares the page
/// after them and not before. A page left alone draws nothing new.
#[wasm_bindgen_test]
async fn the_page_a_walk_holds_draws_the_write_of_a_member() {
    for (state, kind) in [
        (State::Owner, Kind::Channel),
        (State::Owner, Kind::Thread),
        (State::Phone, Kind::Channel),
        (State::Phone, Kind::Thread),
    ] {
        let _styled = Styled::whole(state.width()).await;
        let mut page = Box::pin(open(kind, state)).await;
        let before = page.drawn().to_owned();
        for _ in 0..4 {
            page.settle().await;
            assert_eq!(page.drawn(), before, "{state:?} {kind:?}");
        }
        page.stir(Stir::MemberHere).await;
        assert_ne!(page.drawn(), before, "{state:?} {kind:?}");
    }
}

/// `CHROME-727`: the palette says what each command waits for, and nothing
/// leaves the page.
#[wasm_bindgen_test]
async fn the_palette_says_what_each_command_waits_for() {
    let _styled = Styled::whole(Width::Desktop).await;
    let mut page = Box::pin(open(Kind::List, State::Owner)).await;
    page.press_key("k", ModifierKeys::PRIMARY).await;
    let sent = page.sent.len();
    for (label, why) in [
        ("Reply in thread", "Open the menu of a message first"),
        ("Start a call", "Open a channel first"),
        ("Hang up", "You are in no call"),
        ("Accept the call", "No call rings"),
        ("Show space 2", "You have no space of that number"),
    ] {
        super::page::labelled(".ambre-palette-row", label).click();
        page.settle().await;
        let said = super::page::texts(".ambre-palette-said").join(" ");
        assert_eq!(said, why, "{label}");
    }
    assert_eq!(page.sent.len(), sent, "nothing leaves");
}

/// `MURMURE-602`: a call of a direct message that the browser refuses the
/// microphone waits for no answer, and the header says why.
#[wasm_bindgen_test]
async fn a_refused_microphone_leaves_no_call_that_waits() {
    let _browser = super::walk::Browser::record();
    let _styled = Styled::whole(Width::Desktop).await;
    let mut page = Box::pin(open(Kind::Direct, State::Owner)).await;
    super::page::el(".murmure-call-start").click();
    super::walk::calm(&mut page).await;
    let said = super::page::texts(".murmure-call-refusal").join(" ");
    assert!(said.starts_with("Microphone blocked"), "{said}");
    assert!(super::page::all(".murmure-call-ringing").is_empty());
}

/// Declare the walks of the night, each a test of its own.
macro_rules! walks {
    ($($name:ident: $state:ident, $kind:ident;)+) => { $(
        #[wasm_bindgen_test]
        #[ignore = "a walk of 20 to 120 s, run by `just walk`"]
        async fn $name() {
            Box::pin(super::walk_murmure(super::State::$state, super::Kind::$kind)).await;
        }
    )+ };
}

/// The walks that run each night.
mod each_night {
    use super::wasm_bindgen_test;

    walks! {
        owner_on_the_list: Owner, List;
        owner_in_a_channel: Owner, Channel;
        owner_in_a_direct_message: Owner, Direct;
        owner_on_a_message: Owner, Message;
        owner_in_a_thread: Owner, Thread;
        owner_at_the_members: Owner, Members;
        owner_at_the_pins: Owner, Pins;
        member_in_a_channel: Member, Channel;
        member_on_a_message: Member, Message;
        member_at_the_members: Member, Members;
        phone_on_the_list: Phone, List;
        phone_in_a_channel: Phone, Channel;
        phone_in_a_direct_message: Phone, Direct;
        phone_in_a_thread: Phone, Thread;
        phone_at_the_members: Phone, Members;
        phone_at_the_pins: Phone, Pins;
    }
}
