//! What a member does in a channel, they take back by a control, after the
//! channel is opened again.

use super::*;
use crate::message::{Deletion, MessageDraft};
use crate::ui::commands::{DELETE, REACT};
use crate::ui::paint::{ROW_PAD, TEXT_LEFT};
use crate::{ChannelState, ChannelType, Opening, OpeningChannel, Receipt};

const NOW: Instant<Authored> = Instant::<Authored>::new(1_700_000_000_000);
const THUMB: &str = "\u{1F44D}";

/// One member before the page of a channel, whose engine takes what the page
/// sends.
struct Rig {
    page: Page,
    state: ChannelState,
    me: Id<User>,
}

impl Rig {
    fn new() -> Self {
        let state = ChannelState::create(Id::<Channel>::mint(), ChannelType::Public, None, NOW);
        Self::on(state.expect("create").identify(), Id::<User>::mint())
    }

    fn on(state: ChannelState, me: Id<User>) -> Self {
        let page = page();
        page.me.set(Some(me));
        page.wall.set(Some(NOW));
        let channel = state.channel_id();
        page.pane.set(MurmurePane::Channel { channel, at: None });
        let mut rig = Self { page, state, me };
        rig.show();
        rig
    }

    /// The page and the engine closed, then opened from what the relay holds.
    fn reopened(self) -> Self {
        let meta = self.state.meta_id();
        let active = self.state.active_id().document_id();
        let mut opening = OpeningChannel::new(self.state.channel_id(), meta);
        for id in [meta.document_id(), active] {
            let held = self.state.snapshot(id).expect("held");
            assert_eq!(opening.receive(id, (&held).into()), Receipt::Kept);
            if let Ok(Opening::Open(state)) = opening.ready(id) {
                return Self::on(state.identify(), self.me);
            }
        }
        panic!("the channel opens from its two documents");
    }

    fn messages(&self) -> Vec<MessageView> {
        self.state.messages(self.state.active_id()).expect("held")
    }

    fn show(&mut self) {
        let event = MurmureEvent::Messages {
            segment: self.state.active_id(),
            messages: self.messages(),
        };
        send(&self.page, self.state.channel_id(), event);
        frame_with_fonts(&mut self.page.view);
    }

    fn run(&mut self, command: LogicCommand) {
        let LogicCommand::Channel { command, .. } = command else {
            panic!("a command of the channel: {command:?}");
        };
        let (state, me) = (&mut self.state, self.me);
        match command {
            MurmureCommand::SendMessage { draft, now, .. } => {
                state.send(&draft, me, now).map(|_| ())
            }
            MurmureCommand::React {
                at,
                message,
                emoji,
                now,
            } => state.react(at, message, &emoji, me, now).map(|_| ()),
            MurmureCommand::Unreact { at, message, emoji } => {
                state.unreact(at, message, &emoji, me).map(|_| ())
            }
            MurmureCommand::DeleteMessage { at, message, .. } => {
                state.delete(at, message, me).map(|_| ())
            }
            _ => Ok(()),
        }
        .expect("the engine takes the command");
    }

    /// Runs what the page sent, then shows the page what changed.
    fn settle(&mut self) {
        while let Ok(command) = self.page.commands.try_recv() {
            self.run(command);
        }
        self.show();
    }

    fn write(&mut self, text: &str) {
        assert!(press_composer(&mut self.page));
        assert!(type_text(&mut self.page, text));
        frame_with_fonts(&mut self.page.view);
        let now = Instant::<PageLoad>::new(0.0);
        assert!(key(&mut self.page, Key::Enter, ModifierKeys::NONE, now));
        // The view sends at the frame that follows the key.
        frame_with_fonts(&mut self.page.view);
        self.settle();
    }

    /// The entry `id` of the menu a right-click opens on the first message.
    fn menu(&mut self, id: ambre_core::StaticKey<ambre_core::Commands>) -> MessageAction {
        let y = middle_of(&self.page.view, 0);
        button(&mut self.page, PointerButton::Secondary, y);
        let target = self.page.acted.borrow().last().cloned().flatten();
        let target = target.expect("the message under the pointer");
        message_action(id, &target, Some(self.me)).expect("the menu offers the entry")
    }
}

/// `MURMURE-943`: a message sent from the composer is deleted from its menu,
/// after the channel is opened again.
#[test]
fn a_message_sent_is_deleted_after_the_channel_is_opened_again() {
    let mut rig = Rig::new();
    rig.write("lunch?");
    let mut rig = rig.reopened();
    let [sent] = rig.messages().try_into().expect("one message");
    assert_eq!(
        (sent.text.as_str(), sent.deleted),
        ("lunch?", Deletion::Live)
    );

    let MessageAction::ConfirmDelete(asked) = rig.menu(DELETE) else {
        panic!("the entry asks first");
    };
    rig.run(asked.command(NOW));
    let [gone] = rig.reopened().messages().try_into().expect("one row");
    assert_eq!((gone.text.as_str(), gone.deleted), ("", Deletion::Deleted));
}

/// `MURMURE-943`: a reaction picked from the menu comes off by a press on its
/// chip, after the channel is opened again.
#[test]
fn a_reaction_comes_off_after_the_channel_is_opened_again() {
    let mut rig = Rig::new();
    let draft = MessageDraft {
        text: "lunch?".to_owned(),
        mentions: Vec::new(),
        styles: Vec::new(),
    };
    let ada = Id::<User>::mint();
    rig.state.send(&draft, ada, NOW).expect("send");
    let mut rig = rig.reopened();

    let MessageAction::React(picked) = rig.menu(REACT) else {
        panic!("the entry opens the picker");
    };
    rig.run(picked.command(ambre_bus::Emoji::from(THUMB), NOW));
    let mut rig = rig.reopened();
    assert_eq!(rig.messages()[0].reactions[0].users, [rig.me]);

    let foot = shown(&rig.page.view).rows[0].bounds.bottom.get();
    let chip = (
        f64::from(TEXT_LEFT.get() + 2.0),
        f64::from(foot - ROW_PAD.get() - 2.0),
    );
    mouse(&mut rig.page.view, chip, chip);
    frame_with_fonts(&mut rig.page.view);
    rig.settle();
    assert!(rig.reopened().messages()[0].reactions.is_empty());
}
