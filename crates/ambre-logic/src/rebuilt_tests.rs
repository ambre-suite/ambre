//! A Prose page and its view, across the rebuild the session identity runs
//! (`AUTHOR-027`). Each message between the two is delivered by hand.

use super::*;
use crate::app::{AppCommand, AppEvent};
use ambre_bus::DocType;
use ambre_core::index::Pos;
use ambre_prose::logic::ProseState;
use ambre_prose::message::{DocChar, ProseCommand, ProseEvent};
use ambre_prose::ui::input::ProseInput;
use ambre_prose::ui::state::{ProseUiState, SendResult};

/// The local copy of a page that holds "one kept". An earlier session typed
/// "one " in front of "kept", so the first is a delta on a snapshot.
struct Copy {
    snapshot: ambre_core::Payload<ambre_core::SnapshotBytes>,
    deltas: Vec<ambre_core::Payload<ambre_core::DeltaBytes>>,
}

/// A copy as the store holds it.
type Rows = (
    Option<ambre_core::Payload<ambre_core::SnapshotBytes>>,
    Vec<ambre_core::Payload<ambre_core::DeltaBytes>>,
);

fn copy() -> Copy {
    let mut author = ProseState::new().expect("a page");
    let block = author.root_blocks()[0];
    let mut typed = |text: &str| {
        let outcome = author.handle_command(ProseCommand::InsertText {
            block_id: block,
            pos: Pos::<DocChar>::ZERO,
            text: text.to_owned(),
        });
        (
            outcome.update.expect("a letter writes a delta"),
            author.export_snapshot(),
        )
    };
    let (_, snapshot) = typed("kept");
    let (delta, _) = typed("one ");
    Copy {
        snapshot,
        deltas: vec![delta],
    }
}

/// A page that opens from its local copy, and the view that shows it.
struct Opening {
    state: LogicState,
    ui: Receiver<UiEvent>,
    view: ProseUiState,
    /// What the view sent and the Logic thread has not taken.
    sent: Vec<ProseCommand>,
    document_id: Id<Document>,
    _sync: Receiver<SyncCommand>,
    persist: Receiver<(Id<Document>, PersistWrite)>,
}

impl Opening {
    fn new() -> Self {
        let mut page = Self::unread();
        page.restore();
        page.state.answer_pass();
        page
    }

    /// The local copy lands.
    fn restore(&mut self) {
        let Copy { snapshot, deltas } = copy();
        self.land((Some(snapshot), deltas), ambre_bus::CopyRead::AtBoot);
    }

    fn land(&mut self, (snapshot, deltas): Rows, read: ambre_bus::CopyRead) {
        self.state
            .handle_logic_command(LogicCommand::RestoreLocalSnapshot {
                document_id: self.document_id,
                doc_type: DocType::Prose,
                snapshot,
                deltas,
                sessions: Vec::new(),
                read,
            });
    }

    /// The page asked for, before its local copy is read.
    fn unread() -> Self {
        let (to_ui, ui) = test_link();
        let (to_sync, sync) = test_link();
        let (to_persist, persist) = test_link();
        let mut state = LogicState::new(to_ui, to_sync, to_persist);
        let document_id = Id::<Document>::mint();
        state.handle_logic_command(LogicCommand::OpenDocument {
            document_id,
            doc_type: DocType::Prose,
        });
        state.answer_pass();
        Self {
            state,
            ui,
            view: ProseUiState::default(),
            sent: Vec::new(),
            document_id,
            _sync: sync,
            persist,
        }
    }

    /// One frame of the view: it takes what the Logic thread told it.
    fn frame(&mut self) {
        for event in self.ui.try_iter() {
            if let UiEvent::Viewport {
                event: AppEvent::Prose(event),
                ..
            } = event
            {
                self.view.apply_event(&event);
            }
        }
        let sent = &mut self.sent;
        let _ = self.view.replay(&mut |command| {
            sent.push(command);
            SendResult::Sent
        });
    }

    /// One pass of the Logic thread: it takes what the view sent.
    fn pass(&mut self) {
        for command in std::mem::take(&mut self.sent) {
            self.state.handle_logic_command(LogicCommand::App {
                document_id: self.document_id,
                command: AppCommand::Prose(command),
            });
        }
        self.state.answer_pass();
    }

    /// The identity lands, and the document is ready.
    fn identified(&mut self) {
        self.state.grant_identity(self.document_id);
        self.state.answer_pass();
        self.state.handle_logic_event(LogicEvent::DocumentReady {
            document_id: self.document_id,
            role: ambre_core::Role::Owner,
        });
        self.state.answer_pass();
    }

    fn letter(&mut self, letter: char) {
        let sent = &mut self.sent;
        let _ = self
            .view
            .handle_input(&ProseInput::Text(letter.to_string()), &mut |command| {
                sent.push(command);
                SendResult::Sent
            });
    }

    /// The text of the page, as the document holds it.
    fn text(&self) -> String {
        let DocState::Prose(prose) = &self.state.docs[&self.document_id].state else {
            panic!("a page is open");
        };
        prose
            .root_blocks()
            .iter()
            .flat_map(|block| prose.resolved_runs(block))
            .map(|(run, _)| run.to_string())
            .collect()
    }
}

/// `AUTHOR-053`: the first letters land at the start of the page, in order,
/// wherever the rebuild falls between two frames of the view.
#[test]
fn a_page_rebuilt_under_its_identity_takes_the_first_letters_in_order() {
    // How many frames and passes ran before the identity, and how many
    // letters the view types before the Logic thread takes them.
    for steps in 0..4 {
        for held in 1..=4 {
            let mut page = Opening::new();
            for step in 0..steps {
                if step % 2 == 0 {
                    page.frame();
                } else {
                    page.pass();
                }
            }
            page.identified();
            page.frame();
            page.view.start_caret();
            for (at, letter) in "two ".chars().enumerate() {
                page.letter(letter);
                if (at + 1) % held == 0 {
                    page.pass();
                    page.frame();
                }
            }
            page.pass();
            page.frame();
            let case = format!("{steps} steps, {held} letters at once");
            assert_eq!(page.text(), "two one kept", "{case}");
            let caret = page.view.cursor.expect("a caret");
            assert_eq!(caret.offset, Pos::<DocChar>::new(4), "{case}");
        }
    }
}

/// `AUTHOR-053`: letters typed over the copy shown before the identity land
/// where they were typed. The Logic thread may not have heard yet what the
/// view applied.
#[test]
fn letters_typed_before_the_identity_land_where_they_were_typed() {
    for passes in 0..2 {
        let mut page = Opening::new();
        page.frame();
        page.view.start_caret();
        for letter in "two ".chars() {
            page.letter(letter);
            if passes == 1 {
                page.pass();
                page.frame();
            }
        }
        page.pass();
        page.identified();
        page.frame();
        page.letter('!');
        page.pass();
        assert_eq!(page.text(), "two !one kept", "{passes}");
    }
}

/// `AUTHOR-053`: the view takes the first layout of the rebuilt page, and
/// each one after it.
#[test]
fn a_view_takes_each_layout_of_a_rebuilt_page() {
    let mut page = Opening::new();
    page.frame();
    page.pass();
    let shown = page.view.layout_version;
    page.identified();
    let layouts: Vec<_> = page
        .ui
        .try_iter()
        .filter_map(|event| match event {
            UiEvent::Viewport {
                event: AppEvent::Prose(ProseEvent::LayoutShaped { layout }),
                ..
            } => layout.shared::<ambre_prose::logic::layout::run::ShapedLayout>(),
            _ => None,
        })
        .collect();
    assert!(!layouts.is_empty(), "the rebuilt page is laid out");
    assert!(layouts.iter().all(|layout| layout.version > shown));
}

/// `RESID-052`: the copy read at boot may land after the page closed, or while
/// the reopen reads the newer one. The page keeps what the close saved, and
/// what the older copy alone holds.
#[test]
fn a_late_boot_copy_takes_nothing_from_a_page_that_closed() {
    use ambre_bus::CopyRead;
    for reopened_first in [false, true] {
        let Copy { snapshot, deltas } = copy();
        let mut offline = ProseState::new().expect("a page");
        offline.import_snapshot(&snapshot).expect("the copy opens");
        let block = offline.root_blocks()[0];
        let unsent = offline.handle_command(ProseCommand::InsertText {
            block_id: block,
            pos: Pos::<DocChar>::new(4),
            text: "!".to_owned(),
        });
        let boot = (
            Some(snapshot.clone()),
            vec![unsent.update.expect("a delta")],
        );

        let mut page = Opening::unread();
        page.identified();
        page.land((Some(snapshot), deltas), CopyRead::AtBoot);
        assert_eq!(page.text(), "one kept");
        let document_id = page.document_id;
        page.state
            .handle_logic_command(LogicCommand::CloseDocument { document_id });
        if !reopened_first {
            page.land(boot.clone(), CopyRead::AtBoot);
            assert!(
                !page.state.docs.contains_key(&document_id),
                "it stays closed"
            );
        }
        page.state.handle_logic_command(LogicCommand::OpenDocument {
            document_id,
            doc_type: DocType::Prose,
        });
        if reopened_first {
            page.land(boot, CopyRead::AtBoot);
        }
        // The store: a snapshot takes the place of the rows before it.
        let mut stored = (None, Vec::new());
        for (_, write) in page.persist.try_iter() {
            match write {
                PersistWrite::Snapshot(bytes) => stored = (Some(bytes), Vec::new()),
                PersistWrite::Delta(bytes) => stored.1.push(bytes),
                _ => {}
            }
        }
        page.land(stored, CopyRead::ToReopen);
        assert_eq!(page.text(), "one kept!", "reopened first: {reopened_first}");
        page.identified();
        assert_eq!(page.text(), "one kept!", "rebuilt: {reopened_first}");
    }
}
