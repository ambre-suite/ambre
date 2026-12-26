//! The trash and the copies, mounted in a page: a press, what leaves for the
//! relay, and what the page shows before any later event.

use super::*;
use crate::home::hear;
use ambre_bus::{DocumentSummary, Request, RestEvent, TrashAct, TrashStay};
use ambre_core::{Octets, Seq};
use ambre_logic::app::UiEvent;

/// A document deleted `days` ago, which counts `stored` bytes.
fn deleted(name: &str, days: u64, stored: u64) -> DocumentSummary {
    let at = js_sys::Date::now() as u64 - days * 86_400_000;
    DocumentSummary {
        document_id: Id::<Document>::mint(),
        doc_type: DocType::Trame,
        name: Some(Validated::<ambre_core::Name>::parse(name).unwrap()),
        role: Role::Owner,
        owner: None,
        updated_at: None,
        member_count: Count::<Members>::ONE,
        expires_at: Some(Instant::new(
            at + ambre_core::trash::TRASH_DELAY.get() * 1_000 - 60_000,
        )),
        trashed: Some(TrashStay {
            at: Instant::new(at),
            stored: Some(Count::<Octets>::new(stored)),
        }),
    }
}

/// The home, its outbox and its toasts, which answer as the launcher does.
struct Relay {
    home: Mounted,
    outbox: ShellOutbox,
    toasts: Toasts,
}

impl Relay {
    async fn new(docs: Vec<DocItem>) -> Self {
        let home = mount(docs, Listing::Arrived);
        tick().await;
        let (tx, _rx) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
            ambre_bus::conduit::ChannelSlots,
        >::of::<64>());
        Self {
            home,
            outbox: ShellOutbox::new(tx),
            toasts: Toasts::new(),
        }
    }

    /// The commands that left, but for the listings.
    fn sent(&self) -> Vec<LogicCommand> {
        let mut sent = self.home.sent();
        sent.retain(|c| {
            !matches!(
                c,
                LogicCommand::Rest {
                    cmd: RestCommand::Trash(TrashAct::List)
                        | RestCommand::ListDocuments
                        | RestCommand::ListDocumentMembers { .. },
                    ..
                }
            )
        });
        sent
    }

    /// The trash opened from the navigation, which lists `documents`.
    async fn open_trash(&self, documents: Vec<DocumentSummary>) {
        let entries = self
            .home
            .root
            .query_selector_all(".ambre-home-side button.ambre-home-nav")
            .unwrap();
        click(&entries.item(2).unwrap().dyn_into().unwrap());
        tick().await;
        let id = self
            .home
            .sent()
            .into_iter()
            .find_map(|c| match c {
                LogicCommand::Rest {
                    id,
                    cmd: RestCommand::Trash(TrashAct::List),
                } => Some(id),
                _ => None,
            })
            .expect("the place asks for its listing");
        self.answer(id, RestEvent::TrashList { documents }).await;
    }

    async fn answer(&self, id: Seq<Request>, evt: RestEvent) {
        self.say(&UiEvent::Rest { id: Some(id), evt }).await;
    }

    async fn say(&self, ev: &UiEvent) {
        hear(self.home.wiring.state, self.toasts, &self.outbox, ev);
        tick().await;
    }
}

fn dialog(home: &Mounted) -> web_sys::HtmlDialogElement {
    one(&home.root, "dialog.ambre-confirm-dialog")
        .dyn_into()
        .unwrap()
}

/// `CHROME-657`, `CHROME-670`: one press sends the delete and takes the row
/// off the list, with no question. Each other row stays.
#[wasm_bindgen_test]
async fn one_press_deletes_and_the_row_leaves_at_once() {
    let owner = Owner::new();
    owner.set();
    let relay = Relay::new(three()).await;
    let home = &relay.home;
    let gone = home.docs.with_untracked(|d| d[1].document_id);
    click(&one(&home.row("Payroll"), ".ambre-home-more"));
    tick().await;
    click(&one(&home.root, ".ambre-home-rowmenu .ambre-home-delete"));
    tick().await;
    assert!(!dialog(home).open(), "a delete to the trash asks nothing");
    let kept = home
        .docs
        .with_untracked(|d| d.iter().filter(|d| d.document_id != gone).count());
    assert_eq!((count(&home.root, ".ambre-home-row"), kept), (2, 2));
    assert!(matches!(
        relay.sent().as_slice(),
        [LogicCommand::Rest { cmd: RestCommand::DeleteDocument { document_id }, .. }]
            if *document_id == gone
    ));
    home.root.remove();
}

/// `CHROME-663`, `CHROME-671`: Duplicate asks for a copy under a name in the
/// language of the user, and the list stays as it is.
#[wasm_bindgen_test]
async fn duplicate_asks_for_a_named_copy_and_keeps_the_page() {
    let owner = Owner::new();
    owner.set();
    let relay = Relay::new(three()).await;
    let home = &relay.home;
    let source = home.docs.with_untracked(|d| d[1].document_id);
    click(&one(&home.row("Payroll"), ".ambre-home-more"));
    tick().await;
    click(&one(
        &home.root,
        ".ambre-home-rowmenu .ambre-home-duplicate",
    ));
    tick().await;
    assert!(matches!(
        relay.sent().as_slice(),
        [LogicCommand::Duplicate { document_id, doc_type: DocType::Trame, name, .. }]
            if *document_id == source && name.as_str() == "Copy of Payroll"
    ));
    assert_eq!(count(&home.root, ".ambre-home-row"), 3);
    home.root.remove();
}

/// `CHROME-656`, `CHROME-658`, `CHROME-659`, `CHROME-660`, `CHROME-667`: the trash lists each document
/// with its kind, its dates and its size, and none is a link. Restore takes
/// the row off with the press.
#[wasm_bindgen_test]
async fn the_trash_lists_its_documents_and_a_restore_takes_the_row_off() {
    let owner = Owner::new();
    owner.set();
    let relay = Relay::new(three()).await;
    let home = &relay.home;
    let old = deleted("Autumn poster", 23, 9_600_000);
    relay
        .open_trash(vec![deleted("Bylaws", 0, 1_200_000), old.clone()])
        .await;
    assert_eq!(
        texts(&home.root, ".ambre-home-main h1, .ambre-home-mcount"),
        ["Trash", "2 documents"]
    );
    assert_eq!(texts(&home.root, ".ambre-home-create"), [""; 0]);
    let row = home.row("Autumn poster");
    assert_eq!(count(&row, "a"), 0, "nothing in the trash opens");
    assert_eq!(texts(&row, ".ambre-trash-left"), ["Erased in 7 days"]);
    assert_eq!(count(&row, ".ambre-trash-soon"), 1);
    assert_eq!(texts(&row, ".ambre-trash-size"), ["10\u{a0}MB"]);
    assert_eq!(texts(&home.row("Bylaws"), ".ambre-trash-on"), ["Today"]);
    click(&one(&row, ".ambre-trash-restore"));
    tick().await;
    assert_eq!(texts(&home.root, ".ambre-home-name"), ["Bylaws"]);
    assert_eq!(texts(&home.root, ".ambre-home-mcount"), ["1 document"]);
    assert!(matches!(
        relay.sent().as_slice(),
        [LogicCommand::Rest { cmd: RestCommand::Trash(TrashAct::Restore(id)), .. }]
            if *id == old.document_id
    ));
    home.root.remove();
}

/// `CHROME-041`, `CHROME-660`, `CHROME-661`: the final erasure of one document
/// names it and waits for a confirmation. So does the emptying of the whole
/// trash, with its count. Cancel sends nothing. Offline, neither starts.
#[wasm_bindgen_test]
async fn the_final_erasure_waits_for_the_confirmation_on_the_name() {
    let owner = Owner::new();
    owner.set();
    let relay = Relay::new(three()).await;
    let home = &relay.home;
    let doc = deleted("Payroll", 1, 2_000_000);
    relay
        .open_trash(vec![doc.clone(), deleted("Bylaws", 2, 1_000_000)])
        .await;
    let ask = || async {
        click(&one(&home.row("Payroll"), ".ambre-home-more"));
        tick().await;
        click(&one(&home.root, ".ambre-home-rowmenu .ambre-home-delete"));
        tick().await;
    };
    ask().await;
    let dialog = dialog(home);
    assert!(dialog.open());
    assert_eq!(texts(&dialog, "h3"), ["Delete \"Payroll\" for ever?"]);
    click(&one(&dialog, ".ambre-btn-secondary"));
    tick().await;
    assert!(!dialog.open() && relay.sent().is_empty(), "Cancel sends");
    ask().await;
    assert!(relay.sent().is_empty(), "sent before the confirmation");
    click(&one(&dialog, ".ambre-btn-danger"));
    tick().await;
    assert!(matches!(
        relay.sent().as_slice(),
        [LogicCommand::Rest { cmd: RestCommand::Trash(TrashAct::Erase(id)), .. }]
            if *id == doc.document_id
    ));
    assert_eq!(texts(&home.root, ".ambre-home-name"), ["Bylaws"]);

    let empty = || one(&home.root, ".ambre-trash-empty");
    home.wiring.state.relay.set(Some(LinkState::Disconnected));
    tick().await;
    assert!(empty().has_attribute("disabled"));
    assert!(one(&home.root, ".ambre-trash-restore").has_attribute("disabled"));
    home.wiring.state.relay.set(Some(LinkState::Connected));
    tick().await;
    click(&empty());
    tick().await;
    assert!(dialog.open() && relay.sent().is_empty());
    assert!(texts(&dialog, "p")[0].contains("1 document (1\u{a0}MB)"));
    click(&one(&dialog, ".ambre-btn-danger"));
    tick().await;
    assert!(matches!(
        relay.sent().as_slice(),
        [LogicCommand::Rest {
            cmd: RestCommand::Trash(TrashAct::Empty),
            ..
        }]
    ));
    assert_eq!(
        texts(&home.root, ".ambre-home-nores h2"),
        ["The trash is empty."]
    );
    home.root.remove();
}

/// `CHROME-656`: on a phone, the trash opens from the Ambre menu. Its header
/// gives the way back in place of that menu, no tab is current, and no button
/// creates. A desktop shows the navigation instead.
#[wasm_bindgen_test]
async fn a_phone_reaches_the_trash_from_the_ambre_menu_and_comes_back() {
    let owner = Owner::new();
    owner.set();
    let phone = Frame::new(390, ambre_canvas::Theme::Light, three()).await;
    click_in(&phone, ".ambre-brand .ambre-header-menu-button");
    tick().await;
    assert_ne!(phone.style(".ambre-menu-trash", "display"), "none");
    click_in(&phone, ".ambre-menu-trash");
    tick().await;
    assert_eq!(phone.style(".ambre-brand", "display"), "none");
    let left =
        |frame: &Frame, selector: &str| frame.inner.query_selector_all(selector).unwrap().length();
    assert_eq!(left(&phone, ".ambre-home-tabbar [aria-current]"), 0);
    assert_eq!(left(&phone, ".ambre-home-fab"), 0);
    let back = phone.rect(".ambre-home-back");
    assert!(back.width() >= 44.0 && back.height() >= 44.0);
    click_in(&phone, ".ambre-home-back");
    tick().await;
    assert_ne!(phone.style(".ambre-brand", "display"), "none");
    assert_eq!(left(&phone, ".ambre-home-tabbar [aria-current]"), 1);

    let desktop = Frame::new(1100, ambre_canvas::Theme::Light, three()).await;
    click_in(&desktop, ".ambre-brand .ambre-header-menu-button");
    tick().await;
    assert_eq!(desktop.style(".ambre-menu-trash", "display"), "none");
}

/// `CHROME-657`, `CHROME-664`: the toast of a delete undoes it, and the toast
/// of a copy opens it in place. `CHROME-684`: a restore, an erasure or an
/// emptying asked elsewhere takes the toast of its document, and that alone.
#[wasm_bindgen_test]
async fn the_toasts_undo_a_delete_and_open_a_copy() {
    let owner = Owner::new();
    owner.set();
    let state = HomeState::new();
    let opened = RwSignal::new(None);
    state
        .opener
        .set_value(Some(Callback::new(move |at| opened.set(Some(at)))));
    let toasts = Toasts::new();
    let root = document().create_element("div").unwrap();
    document().body().unwrap().append_child(&root).unwrap();
    let target: web_sys::HtmlElement = root.clone().dyn_into().unwrap();
    StoredValue::new_local(mount_to(target, move || {
        view! { <ambre_chrome::ToastHost toasts=toasts /> }
    }));
    let (tx, rx) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<64>());
    let outbox = ShellOutbox::new(tx);
    let name = || Validated::<ambre_core::Name>::parse("Budget").unwrap();
    let document_id = Id::<Document>::mint();
    let _ = crate::home::send(
        state.trash,
        &outbox,
        crate::trash::Ask::Delete {
            document_id,
            name: Some(name()),
        },
    );
    let id = |c: &LogicCommand| match c {
        LogicCommand::Rest { id, .. } | LogicCommand::Duplicate { id, .. } => *id,
        _ => panic!("another command"),
    };
    let asked = id(&rx.try_iter().next().unwrap());
    let done = UiEvent::Rest {
        id: Some(asked),
        evt: RestEvent::DocumentDeleted { document_id },
    };
    hear(state, toasts, &outbox, &done);
    tick().await;
    assert_eq!(
        texts(&root, ".ambre-toast-message, .ambre-toast-action"),
        ["\"Budget\" is in the trash.", "Undo"]
    );
    click(&one(&root, ".ambre-toast-action"));
    tick().await;
    assert!(rx.try_iter().any(|c| matches!(
        c,
        LogicCommand::Rest { cmd: RestCommand::Trash(TrashAct::Restore(back)), .. }
            if back == document_id
    )));
    assert_eq!(count(&root, ".ambre-toast"), 0);

    let deleted = || {
        let document_id = Id::<Document>::mint();
        let name = Some(name());
        let ask = crate::trash::Ask::Delete { document_id, name };
        let _ = crate::home::send(state.trash, &outbox, ask);
        let done = UiEvent::Rest {
            id: Some(id(&rx.try_iter().next().unwrap())),
            evt: RestEvent::DocumentDeleted { document_id },
        };
        hear(state, toasts, &outbox, &done);
        let _ = rx.try_iter().count();
        document_id
    };
    let (restored, erased, _emptied) = (deleted(), deleted(), deleted());
    for (act, left) in [
        (TrashAct::List, 3),
        (TrashAct::Restore(restored), 2),
        (TrashAct::Erase(erased), 1),
        (TrashAct::Empty, 0),
    ] {
        let _ = crate::home::send(state.trash, &outbox, crate::trash::Ask::Trash(act));
        tick().await;
        assert_eq!(count(&root, ".ambre-toast"), left, "{act:?}");
    }
    let _ = rx.try_iter().count();

    let _ = crate::home::send(
        state.trash,
        &outbox,
        crate::trash::Ask::Copy {
            source: document_id,
            doc_type: DocType::Toile,
            name: name(),
        },
    );
    let asked = id(&rx.try_iter().next().unwrap());
    let copy = Id::<Document>::mint();
    let done = UiEvent::Duplicated {
        id: asked,
        outcome: Ok(copy),
    };
    hear(state, toasts, &outbox, &done);
    tick().await;
    assert!(rx.try_iter().any(|c| matches!(
        c,
        LogicCommand::Rest {
            cmd: RestCommand::ListDocuments,
            ..
        }
    )));
    click(&one(&root, ".ambre-toast-action"));
    assert_eq!(opened.get_untracked(), Some((DocType::Toile, copy)));
    root.remove();
}
