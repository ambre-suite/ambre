//! The link and the reactions of the selection on each surface of the board,
//! and the correction of a comment (`toile-links`, `toile-reactions`,
//! `toile-comments`).
#![cfg(target_arch = "wasm32")]
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test asserts by panicking (ARCH-028 holds outside the tests)"
)]

use ambre_chrome::CommandHandler;
use ambre_commands::Reach;
use ambre_core::id::{Id, Thread, User};
use ambre_core::index::{Len, Pos};
use ambre_core::{Authored, Commands, Count, Instant, Px, StaticKey};
use ambre_toile::chrome::{
    BoardFind, CommentIntent, CommentsPanel, SelectionToolbar, ToileDialogs, ToileHandler,
    ToilePanelSignals, context_entries_for, quick_entries, quick_reactions, toile_panel,
};
use ambre_toile::message::{
    CommentAnchor, CommentMessage, CommentThread, ElementKind, LinkTarget, OwnReactions, TextDelta,
    WrittenBy,
};
use ambre_toile::ui::PanelState;
use ambre_toile::ui::floatbar::FloatBar;
use ambre_toile::ui::marks::Marks;
use ambre_toile::ui::menu::{
    ClickSite, CtxScope, GroupHeld, LockMix, REACT_CHECK, REACT_HEART, REACT_PARTY, REACT_THUMBSUP,
    VOTE,
};
use ambre_toile::ui::menu_bar::{LINK_CLEAR, LINK_SET};
use ambre_toile::ui::panel::{self, Lone};
use ambre_toile::ui::style::{StyleModel, Styled};
use leptos::mount::mount_to;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

const EMOJI: [StaticKey<Commands>; 4] = [REACT_THUMBSUP, REACT_HEART, REACT_CHECK, REACT_PARTY];

fn mounted<V: IntoView + 'static>(view: impl FnOnce() -> V + 'static) -> web_sys::Element {
    let document = web_sys::window().unwrap().document().unwrap();
    let root = document.create_element("div").unwrap();
    document.body().unwrap().append_child(&root).unwrap();
    let target: web_sys::HtmlElement = root.clone().dyn_into().unwrap();
    StoredValue::new_local(mount_to(target, view));
    root
}

fn first(root: &web_sys::Element, selector: &str) -> Option<web_sys::HtmlElement> {
    root.query_selector(selector)
        .unwrap()
        .map(|found| found.dyn_into().unwrap())
}

/// The button that reaches `reach` under `root`.
fn reached(root: &web_sys::Element, reach: Reach) -> Option<web_sys::HtmlElement> {
    let found = first(root, &format!("[data-reach=\"{}\"]", reach.marker()))?;
    let button = found.query_selector("button").unwrap();
    Some(button.map_or(found, |button| button.dyn_into().unwrap()))
}

fn pressed(root: &web_sys::Element, reach: Reach) -> Option<String> {
    reached(root, reach)?.get_attribute("aria-pressed")
}

/// The marks of an element that leads to a page, which the user loves.
fn marks() -> Marks {
    let url = ambre_core::LinkUrl::new("https://example.com/plan".to_owned());
    Marks {
        link: Some(LinkTarget::Url(url)),
        own: OwnReactions {
            emoji: Some(ambre_bus::Emoji::from_static("\u{2764}\u{FE0F}")),
            vote: Default::default(),
        },
        votable: Default::default(),
    }
}

/// One note in lock state `locks`, with `marks`.
fn note(locks: LockMix, marks: Marks) -> StyleModel {
    StyleModel {
        chart: None,
        base: ambre_toile::message::ElementStyle::default(),
        mixed: Default::default(),
        on: Styled::Elements(Vec::new()),
        placement: None,
        lone: Some(Lone {
            kind: ElementKind::Sticky,
            text: String::new(),
        }),
        kinds: vec![ElementKind::Sticky],
        drawn_size: None,
        text: None,
        wire: None,
        marks,
        locks,
        layout: None,
        combines: Default::default(),
    }
}

fn bar(locks: LockMix) -> RwSignal<Option<FloatBar>> {
    RwSignal::new(Some(FloatBar {
        at: ambre_core::Point::new(Px::new(40.0), Px::new(20.0)),
        count: Count::new(1),
        groups: GroupHeld::NoGroup,
        locks,
        fill: None,
        mixed: Default::default(),
        lead: None,
    }))
}

/// `TOILE-UI-563`, `TOILE-UI-567`, `TOILE-UI-571`: the bar over a note opens the four emoji
/// under one button, the one the user has pressed. A press runs its command
/// and closes the list. The link entry reads pressed and runs its command.
#[wasm_bindgen_test]
async fn the_bar_opens_the_emoji_and_the_link() {
    Owner::new().set();
    let fired = RwSignal::new(None::<StaticKey<Commands>>);
    let root = mounted(move || {
        view! {
            <SelectionToolbar
                bar=bar(LockMix::Unlocked)
                model=RwSignal::new(Some(note(LockMix::Unlocked, marks())))
                on_command=Callback::new(move |id| fired.set(Some(id)))
                edits=RwSignal::new(Vec::new())
                cover=RwSignal::default()
            />
        }
    });
    leptos::task::tick().await;
    let heart = Reach::Command(REACT_HEART);
    assert!(reached(&root, heart).is_none(), "the list starts closed");
    let react = Reach::Property(panel::REACT);
    assert_eq!(pressed(&root, react).as_deref(), Some("true"));
    reached(&root, react).unwrap().click();
    leptos::task::tick().await;
    let states = EMOJI.map(|id| pressed(&root, Reach::Command(id)).unwrap());
    assert_eq!(states, ["false", "true", "false", "false"]);
    reached(&root, Reach::Command(REACT_PARTY)).unwrap().click();
    leptos::task::tick().await;
    assert_eq!(fired.get_untracked(), Some(REACT_PARTY));
    assert!(reached(&root, heart).is_none(), "the press closes the list");

    let link = Reach::Command(LINK_SET);
    assert_eq!(pressed(&root, link).as_deref(), Some("true"));
    reached(&root, link).unwrap().click();
    assert_eq!(fired.get_untracked(), Some(LINK_SET));
    root.remove();
}

/// `TOILE-UI-564`: the bar over a locked note opens no text and takes no link.
/// It still offers the emoji.
#[wasm_bindgen_test]
async fn the_bar_of_a_locked_note_opens_neither_its_text_nor_its_link() {
    use ambre_toile::ui::menu::{EDIT_TEXT, UNLOCK};
    Owner::new().set();
    let model = RwSignal::new(Some(note(LockMix::Locked, Marks::default())));
    let root = mounted(move || {
        view! {
            <SelectionToolbar
                bar=bar(LockMix::Locked)
                model=model
                on_command=Callback::new(|_| {})
                edits=RwSignal::new(Vec::new())
                cover=RwSignal::default()
            />
        }
    });
    leptos::task::tick().await;
    let shows = |root: &web_sys::Element, reach| reached(root, reach).is_some();
    for id in [EDIT_TEXT, LINK_SET] {
        assert!(!shows(&root, Reach::Command(id)), "{id:?}");
    }
    assert!(shows(&root, Reach::Command(UNLOCK)));
    assert!(shows(&root, Reach::Property(panel::REACT)));
    model.set(Some(note(LockMix::Unlocked, Marks::default())));
    leptos::task::tick().await;
    for id in [EDIT_TEXT, LINK_SET] {
        assert!(shows(&root, Reach::Command(id)), "{id:?}");
    }
    root.remove();
}

/// `TOILE-UI-563`, `TOILE-UI-567`, `TOILE-UI-571`: the menu of a linked note offers to edit its
/// link, and shows the four emoji in one row. The keys reach each emoji.
#[wasm_bindgen_test]
async fn the_menu_edits_the_link_and_lists_the_emoji_in_one_row() {
    Owner::new().set();
    let fired = RwSignal::new(None::<StaticKey<Commands>>);
    let pos = RwSignal::new(Some(ambre_core::Point::new(Px::new(10.0), Px::new(10.0))));
    let scope = CtxScope {
        site: ClickSite::Selection,
        count: Count::new(1),
        locks: LockMix::Unlocked,
        marks: marks(),
        ..CtxScope::default()
    };
    let root = mounted(move || {
        view! {
            <ambre_chrome::ContextMenu
                pos=pos
                entries=RwSignal::new(context_entries_for(&scope, ambre_chrome::Writing::Allowed))
                on_command=Callback::new(move |id| fired.set(Some(id)))
            />
        }
    });
    leptos::task::tick().await;
    assert!(root.text_content().unwrap().contains("Edit link..."));
    let row = first(&root, ".ambre-ctx-row").expect("the row of the emoji");
    let faces = row
        .query_selector_all("[role=\"menuitemcheckbox\"]")
        .unwrap();
    let faces: Vec<web_sys::HtmlElement> = (0..faces.length())
        .map(|i| faces.item(i).unwrap().dyn_into().unwrap())
        .collect();
    let states: Vec<_> = faces
        .iter()
        .map(|face| face.get_attribute("aria-checked").unwrap())
        .collect();
    assert_eq!(states, ["false", "true", "false", "false"]);
    let last = faces.last().unwrap();
    assert_eq!(
        last.get_attribute("aria-label").as_deref(),
        Some("React: celebrate")
    );

    // The arrow leaves the last emoji for the row after it, and comes back.
    let menu = first(&root, "[role=\"menu\"]").unwrap();
    let press = |key: &str| {
        let init = web_sys::KeyboardEventInit::new();
        init.set_key(key);
        init.set_bubbles(true);
        init.set_cancelable(true);
        let event = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init);
        menu.dispatch_event(&event.unwrap()).unwrap();
    };
    let focused = || {
        web_sys::window()
            .unwrap()
            .document()
            .unwrap()
            .active_element()
    };
    last.focus().unwrap();
    last.dispatch_event(&web_sys::MouseEvent::new("mousemove").unwrap())
        .unwrap();
    leptos::task::tick().await;
    press("ArrowUp");
    leptos::task::tick().await;
    press("ArrowDown");
    leptos::task::tick().await;
    assert!(focused().is_some_and(|el| el.is_same_node(Some(last))));
    press("Enter");
    assert_eq!(fired.get_untracked(), Some(REACT_PARTY));
    root.remove();
}

/// `TOILE-UI-563`, `TOILE-UI-567`, `TOILE-UI-571`: the quick sheet of a phone shows the four emoji above its
/// entries, and none over a selection that takes none.
#[wasm_bindgen_test]
async fn the_quick_sheet_shows_the_emoji_above_its_entries() {
    Owner::new().set();
    let fired = RwSignal::new(None::<StaticKey<Commands>>);
    let model = RwSignal::new(Some(note(LockMix::Unlocked, marks())));
    let on_command = Callback::new(move |id| fired.set(Some(id)));
    let root = mounted(move || {
        view! {
            <ambre_chrome::QuickSheet
                focus=Signal::stored(ambre_chrome::Selection::Held)
                panel=RwSignal::new(ambre_chrome::PhoneSheet::Closed)
                content=ambre_chrome::PanelContent {
                    title: Signal::stored(String::new()),
                    subtitle: Signal::stored(String::new()),
                    sections: Signal::stored(Vec::new()),
                    aside: None,
                }
                entries=quick_entries(bar(LockMix::Unlocked), model)
                on_command=on_command
                head=Some(quick_reactions(model, on_command))
            />
        }
    });
    leptos::task::tick().await;
    let heart = Reach::Command(REACT_HEART);
    assert_eq!(pressed(&root, heart).as_deref(), Some("true"));
    assert!(reached(&root, Reach::Property(panel::REACT)).is_none());
    assert!(reached(&root, Reach::Command(LINK_SET)).is_some());
    reached(&root, heart).unwrap().click();
    assert_eq!(fired.get_untracked(), Some(REACT_HEART));
    let arrows = StyleModel {
        on: Styled::Arrows(Vec::new()),
        lone: None,
        ..note(LockMix::Empty, Marks::default())
    };
    model.set(Some(arrows));
    leptos::task::tick().await;
    assert!(reached(&root, heart).is_none(), "an arrow takes no emoji");
    root.remove();
}

/// `TOILE-UI-581`: the bar, the panel and the quick sheet offer the vote over a
/// note, pressed once the user has voted. A press runs its command, and a shape
/// offers none.
#[wasm_bindgen_test]
async fn a_note_offers_the_vote_on_each_surface() {
    use ambre_toile::message::{OwnReactions, ShapeKind, Voted};
    use ambre_toile::ui::marks::Votable;
    Owner::new().set();
    let voted = |vote| Marks {
        link: None,
        own: OwnReactions { emoji: None, vote },
        votable: Votable::Yes,
    };
    let model = RwSignal::new(Some(note(LockMix::Unlocked, voted(Voted::No))));
    let fired = RwSignal::new(None::<StaticKey<Commands>>);
    let on_command = Callback::new(move |id| fired.set(Some(id)));
    let toolbar = mounted(move || {
        view! {
            <SelectionToolbar
                bar=bar(LockMix::Unlocked)
                model=model
                on_command=on_command
                edits=RwSignal::new(Vec::new())
                cover=RwSignal::default()
            />
        }
    });
    let sheet = mounted(move || view! { {quick_reactions(model, on_command).run()} });
    let surfaces = [toolbar, sheet, panel_of(model, fired)];
    leptos::task::tick().await;
    let vote = Reach::Command(VOTE);
    for root in &surfaces {
        assert_eq!(pressed(root, vote).as_deref(), Some("false"));
        fired.set(None);
        reached(root, vote).unwrap().click();
        assert_eq!(fired.get_untracked(), Some(VOTE));
    }
    model.set(Some(note(LockMix::Unlocked, voted(Voted::Yes))));
    leptos::task::tick().await;
    for root in &surfaces {
        assert_eq!(pressed(root, vote).as_deref(), Some("true"));
    }
    let shape = StyleModel {
        lone: Some(Lone {
            kind: ElementKind::Shape(ShapeKind::Rect),
            text: String::new(),
        }),
        ..note(LockMix::Unlocked, Marks::default())
    };
    model.set(Some(shape));
    leptos::task::tick().await;
    for root in &surfaces {
        assert!(reached(root, vote).is_none(), "a shape takes no vote");
        root.remove();
    }
}

/// The sections of the panel over `model`, mounted one after the other.
fn panel_of(
    model: RwSignal<Option<StyleModel>>,
    fired: RwSignal<Option<StaticKey<Commands>>>,
) -> web_sys::Element {
    use ambre_chrome::{ContextPanel, DockSide, Fold, PanelPrefs, PanelWidth};
    let deck = ambre_toile::chrome::DeckSignals {
        panel: RwSignal::new(PanelState::Closed),
        view: RwSignal::default(),
        intent: RwSignal::new(None),
        show_bar: RwSignal::default(),
        show_intent: RwSignal::new(None),
        motion: RwSignal::default(),
        presenter_view: RwSignal::new(PanelState::Closed),
        notes: RwSignal::new(None),
        pictures: RwSignal::default(),
    };
    mounted(move || {
        let content = toile_panel(ToilePanelSignals {
            theme: RwSignal::new(ambre_canvas::Theme::Light),
            model,
            scope: RwSignal::default(),
            on_command: Callback::new(move |id| fired.set(Some(id))),
            edits: RwSignal::new(Vec::new()),
            board: RwSignal::default(),
            deck,
            stats: RwSignal::new(None),
        });
        view! {
            <ContextPanel
                prefs=PanelPrefs::new(DockSide::Right, PanelWidth::DEFAULT, Fold::Open)
                title=content.title
                subtitle=content.subtitle
                sections=content.sections
                cover=RwSignal::default()
            />
        }
    })
}

/// `TOILE-UI-563`, `TOILE-UI-564`, `TOILE-UI-567`, `TOILE-UI-571`: the panel shows where the
/// link leads, and offers to edit or remove it. A note with no link offers to
/// set one. A locked note shows its link alone. The emoji stand in a section
/// of their own.
#[wasm_bindgen_test]
async fn the_panel_shows_the_link_and_the_emoji() {
    Owner::new().set();
    let model = RwSignal::new(Some(note(LockMix::Unlocked, marks())));
    let fired = RwSignal::new(None);
    let root = panel_of(model, fired);
    leptos::task::tick().await;
    let section = |key: &str| first(&root, &format!("[data-section=\"{key}\"]")).unwrap();
    let words = || section(panel::LINK.as_str()).text_content().unwrap();
    let (set, clear) = (Reach::Command(LINK_SET), Reach::Command(LINK_CLEAR));
    assert!(words().contains("https://example.com/plan"), "{}", words());
    assert!(words().contains("Edit link..."));
    reached(&root, clear).unwrap().click();
    assert_eq!(fired.get_untracked(), Some(LINK_CLEAR));
    reached(&root, set).unwrap().click();
    assert_eq!(fired.get_untracked(), Some(LINK_SET));
    let emoji = section(panel::REACTIONS.as_str());
    let states = EMOJI.map(|id| pressed(&emoji, Reach::Command(id)).unwrap());
    assert_eq!(states, ["false", "true", "false", "false"]);
    reached(&emoji, Reach::Command(REACT_CHECK))
        .unwrap()
        .click();
    assert_eq!(fired.get_untracked(), Some(REACT_CHECK));

    model.set(Some(note(LockMix::Unlocked, Marks::default())));
    leptos::task::tick().await;
    assert!(words().contains("Link..."), "{}", words());
    assert!(reached(&root, clear).is_none(), "no link to remove");

    model.set(Some(note(LockMix::Locked, marks())));
    leptos::task::tick().await;
    assert!(words().contains("https://example.com/plan"));
    assert!(reached(&root, set).is_none() && reached(&root, clear).is_none());
    root.remove();
}

/// `TOILE-UI-568`: the link dialog opens on the address the element has, and
/// empty over an element that has none.
#[wasm_bindgen_test]
fn the_link_dialog_opens_on_the_address_of_the_element() {
    Owner::new().set();
    let dialogs = ToileDialogs::new();
    let scope = RwSignal::new(CtxScope {
        marks: marks(),
        ..CtxScope::default()
    });
    let handler = ToileHandler {
        find: BoardFind::new(),
        tool: RwSignal::default(),
        menu_cmd: RwSignal::new(None),
        dropped: RwSignal::new(None),
        toasts: ambre_chrome::Toasts::new(),
        dialogs,
        scope,
        live_start: RwSignal::new(ambre_toile::message::Broadcast::Broadcasting),
    };
    let _ = handler.on_command(LINK_SET);
    assert_eq!(
        dialogs.link_open.get_untracked(),
        ambre_chrome::Openness::Open
    );
    assert_eq!(
        dialogs.link_text.get_untracked(),
        "https://example.com/plan"
    );
    scope.set(CtxScope::default());
    let _ = handler.on_command(LINK_SET);
    assert_eq!(dialogs.link_text.get_untracked(), "");
}

// -- The correction of a comment ---------------------------------------------

fn said(by: WrittenBy, ts: u64, body: &str) -> CommentMessage {
    CommentMessage {
        author: Id::<User>::mint(),
        by,
        ts: Instant::<Authored>::new(ts),
        edited: None,
        body: body.to_owned(),
    }
}

fn thread(messages: Vec<CommentMessage>) -> CommentThread {
    CommentThread {
        id: Id::<Thread>::from_text("t".to_owned()),
        anchor: CommentAnchor::Point(kurbo::Point::new(10.0, 20.0)),
        resolved: ambre_core::ThreadState::Open,
        messages,
    }
}

/// Type `text` in the field of `root`, then press `key`.
fn type_then(root: &web_sys::Element, text: &str, key: &str) {
    let field: web_sys::HtmlTextAreaElement = first(root, ".ambre-comments-field")
        .expect("the field")
        .dyn_into()
        .unwrap();
    field.set_value(text);
    field
        .dispatch_event(&web_sys::Event::new("input").unwrap())
        .unwrap();
    let init = web_sys::KeyboardEventInit::new();
    init.set_key(key);
    init.set_bubbles(true);
    init.set_cancelable(true);
    let event = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init);
    field.dispatch_event(&event.unwrap()).unwrap();
}

/// `TOILE-UI-579`: a thread that opens in the open panel keeps the controls the
/// user is pressing.
#[wasm_bindgen_test]
async fn a_thread_that_opens_keeps_the_controls_of_the_panel() {
    Owner::new().set();
    let state = RwSignal::new(PanelState::Open);
    let open = RwSignal::new(Some(thread(vec![said(WrittenBy::Me, 1, "Hello")])));
    let root = mounted(move || {
        view! {
            <CommentsPanel
                state=state
                list=RwSignal::new(Vec::new())
                open=open
                on_intent=Callback::new(|_| ())
            />
        }
    });
    leptos::task::tick().await;
    let edit = first(&root, ".ambre-comments-edit").unwrap();
    state.set(PanelState::Open);
    open.set(open.get_untracked());
    leptos::task::tick().await;
    assert!(edit.is_connected(), "the button is built again");
    edit.click();
    leptos::task::tick().await;
    assert!(first(&root, ".ambre-comments-field").is_some());
    root.remove();
}

/// `TOILE-UI-565`, `TOILE-UI-566`, `TOILE-UI-569`, `TOILE-UI-570`: the user corrects their own
/// message alone. Enter sends the change, wherever a reply moved the message
/// meanwhile. The reply keeps the field and what it holds. Escape gives up,
/// and a corrected message says so.
#[wasm_bindgen_test]
async fn a_user_corrects_their_own_comment() {
    Owner::new().set();
    let (theirs, mine) = (
        said(WrittenBy::Another, 1, "Hello"),
        said(WrittenBy::Me, 2, "Ship monday"),
    );
    let open = RwSignal::new(Some(thread(vec![theirs.clone(), mine.clone()])));
    let fired = RwSignal::new(None::<CommentIntent>);
    let root = mounted(move || {
        view! {
            <CommentsPanel
                state=RwSignal::new(PanelState::Open)
                list=RwSignal::new(Vec::new())
                open=open
                on_intent=Callback::new(move |intent| fired.set(Some(intent)))
            />
        }
    });
    leptos::task::tick().await;
    let edits = root.query_selector_all(".ambre-comments-edit").unwrap();
    assert_eq!(
        edits.length(),
        1,
        "the user corrects their own message alone"
    );
    assert!(first(&root, ".ambre-comments-edited").is_none());

    first(&root, ".ambre-comments-edit").unwrap().click();
    leptos::task::tick().await;
    type_then(&root, "Ship friday", "a");
    // A reply lands before the message while the user types.
    let late = said(WrittenBy::Another, 3, "Wait");
    open.set(Some(thread(vec![theirs, mine.clone(), late])));
    leptos::task::tick().await;
    let field: web_sys::HtmlTextAreaElement = first(&root, ".ambre-comments-field")
        .expect("the reply keeps the field")
        .dyn_into()
        .unwrap();
    assert_eq!(field.value(), "Ship friday");
    let focused = web_sys::window()
        .unwrap()
        .document()
        .unwrap()
        .active_element();
    assert!(focused.is_some_and(|el| el.is_same_node(Some(&field))));
    type_then(&root, "Ship friday", "Enter");
    assert_eq!(
        fired.get_untracked(),
        Some(CommentIntent::Edit {
            thread: Id::<Thread>::from_text("t".to_owned()),
            message: Pos::from_usize(1),
            delta: TextDelta {
                at: Pos::from_usize(5),
                delete: Len::of(3),
                insert: "fri".to_owned(),
            },
        })
    );
    leptos::task::tick().await;
    assert!(first(&root, ".ambre-comments-field").is_none());

    fired.set(None);
    first(&root, ".ambre-comments-edit").unwrap().click();
    leptos::task::tick().await;
    type_then(&root, "Never mind", "Escape");
    leptos::task::tick().await;
    assert!(first(&root, ".ambre-comments-field").is_none());
    assert_eq!(fired.get_untracked(), None, "Escape writes nothing");

    let corrected = CommentMessage {
        edited: Some(Instant::<Authored>::new(9)),
        body: "Ship friday".to_owned(),
        ..mine
    };
    open.set(Some(thread(vec![corrected])));
    leptos::task::tick().await;
    let edited = first(&root, ".ambre-comments-edited").expect("the mark");
    assert_eq!(edited.text_content().as_deref(), Some("edited"));
    root.remove();
}
