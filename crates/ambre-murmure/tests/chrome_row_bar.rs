//! The bar of the main actions over a message, in a real page
//! (`features/ambre-spec-murmure-message-list.md`).
//!
//! The chrome is wasm-only Leptos, so this file is empty on the host target.
#![cfg(target_arch = "wasm32")]
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "a test asserts by panicking (ARCH-028 holds outside the tests)"
)]

use ambre_bus::RestEvent;
use ambre_core::id::{Channel, Id, Message, Segment, User};
use ambre_core::{Commands, Point, Px, StaticKey, View};
use ambre_murmure::Region;
use ambre_murmure::chrome::{MessageBar, MurmureRelay};
use ambre_murmure::message::{MessageAt, UiEvent};
use ambre_murmure::ui::commands::{EDIT, MessageTarget, REACT, REPLY, Writer};
use ambre_murmure::ui::view::{BAR_TALL, CHANNEL_CANVAS, RowBar, THREAD_CANVAS};
use leptos::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::{JsCast as _, prelude::Closure};
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

/// The bar mounted beside the two canvases of a page, the member signed in,
/// and the commands its buttons ran.
struct Stage {
    root: web_sys::Element,
    relay: MurmureRelay,
    me: Id<User>,
    ran: RwSignal<Vec<StaticKey<Commands>>>,
    _mounted: Box<dyn std::any::Any>,
}

impl Stage {
    fn new() -> Self {
        let root = document().create_element("div").unwrap();
        let canvas = |id: StaticKey<ambre_core::Canvases>, left: u32| {
            format!(
                "<canvas id='{}' style='position:fixed;left:{left}px;top:60px;width:300px;\
                 height:400px'></canvas>",
                id.as_str()
            )
        };
        root.set_inner_html(&format!(
            "{}{}<div class='mount'></div>",
            canvas(CHANNEL_CANVAS, 40),
            canvas(THREAD_CANVAS, 400)
        ));
        document().body().unwrap().append_child(&root).unwrap();
        let mount = root.query_selector(".mount").unwrap().unwrap();
        let (relay, ran, handle) = {
            let owner = Owner::new();
            owner.set();
            let relay = MurmureRelay::new();
            let ran = RwSignal::new(Vec::new());
            let handle = leptos::mount::mount_to(mount.dyn_into().unwrap(), move || {
                let run = Callback::new(move |id| ran.update(|all| all.push(id)));
                view! { <MessageBar relay=relay on_command=run /> }
            });
            (relay, ran, (owner, handle))
        };
        let me = Id::<User>::mint();
        relay.absorb(&UiEvent::Rest {
            id: Some(ambre_bus::next_request()),
            evt: RestEvent::SessionReady {
                user_id: me,
                display_name: ambre_core::Validated::<ambre_core::DisplayName>::parse("Ada")
                    .unwrap(),
                email: ambre_bus::Email::from("ada@test.local"),
            },
        });
        Self {
            root,
            relay,
            me,
            ran,
            _mounted: Box::new(handle),
        }
    }

    /// The bar of a message of `author` in `region`, its corner at `y`.
    async fn show(&self, region: Region, author: Id<User>, y: f32) -> MessageTarget {
        let canvas = match region {
            Region::Channel => CHANNEL_CANVAS,
            Region::Thread => THREAD_CANVAS,
        };
        let target = MessageTarget {
            channel: Id::<Channel>::mint(),
            at: MessageAt::Segment(Id::<Segment>::mint()),
            message: Id::<Message>::mint(),
            author,
            text: "hello".to_owned(),
            mentions: Vec::new(),
            styles: Vec::new(),
            writer: Writer::Member,
            deleted: ambre_murmure::message::Deletion::Live,
            pressed: None,
            canvas,
            from_thread: None,
            call: None,
        };
        let bar = RowBar {
            region,
            target: target.clone(),
            corner: Point::new(Px::<View>::new(284.0), Px::<View>::new(y)),
        };
        self.relay.show_row_bar(region, Some(bar));
        leptos::task::tick().await;
        target
    }

    fn bars(&self) -> Vec<web_sys::HtmlElement> {
        elements(&self.root, ".murmure-row-bar:not(:empty)")
    }

    fn buttons(&self) -> Vec<web_sys::HtmlElement> {
        elements(&self.root, ".murmure-row-bar button")
    }

    fn element(&self, selector: &str) -> web_sys::Element {
        self.root.query_selector(selector).unwrap().unwrap()
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        self.root.remove();
    }
}

fn elements(root: &web_sys::Element, selector: &str) -> Vec<web_sys::HtmlElement> {
    let list = root.query_selector_all(selector).unwrap();
    (0..list.length())
        .filter_map(|i| list.item(i)?.dyn_into().ok())
        .collect()
}

/// `MURMURE-940`: each button of the bar runs its command of the table on the
/// message of the bar. The last one opens the menu of that message under the
/// bar. No button is a stop of the Tab key, and each one says its name.
#[wasm_bindgen_test]
async fn the_bar_runs_the_commands_of_the_table_on_its_message() {
    let stage = Stage::new();
    let own = stage.show(Region::Channel, stage.me, 20.0).await;
    let buttons = stage.buttons();
    let names: Vec<_> = buttons
        .iter()
        .map(|b| b.get_attribute("aria-label").unwrap_or_default())
        .collect();
    assert_eq!(
        names,
        [
            "Add reaction",
            "Reply in thread",
            "Edit message",
            "More actions"
        ]
    );
    assert!(buttons.iter().all(|b| b.tab_index() == -1));
    for (button, id) in buttons.iter().zip([REACT, REPLY, EDIT]) {
        button.click();
        assert_eq!(stage.relay.target.get_untracked(), Some(own.clone()));
        assert_eq!(stage.ran.get_untracked().last(), Some(&id));
        stage.relay.target.set(None);
    }
    buttons[3].click();
    let opened = MessageTarget {
        pressed: Some(Point::new(
            Px::<View>::new(284.0),
            Px::<View>::new(20.0) + BAR_TALL,
        )),
        ..own
    };
    assert_eq!(stage.relay.target.get_untracked(), Some(opened));
    assert_eq!(stage.ran.get_untracked().len(), 3, "the menu runs nothing");

    stage.show(Region::Channel, Id::<User>::mint(), 20.0).await;
    assert_eq!(stage.buttons().len(), 3, "no edit of another's message");
}

/// `MURMURE-935`: one bar serves the page. It moves from a message to the
/// next, and to the canvas of a thread, and a region hides only its own.
#[wasm_bindgen_test]
async fn one_bar_moves_over_the_canvas_of_its_message() {
    let stage = Stage::new();
    assert!(stage.bars().is_empty());
    for (region, left, y) in [
        (Region::Channel, 40.0, 20.0),
        (Region::Channel, 40.0, 90.0),
        (Region::Thread, 400.0, 10.0),
    ] {
        stage.show(region, stage.me, y).await;
        let bars = stage.bars();
        assert_eq!(bars.len(), 1, "one bar");
        let bar = &bars[0];
        let _ = bar.style().set_property("position", "fixed");
        let rect = bar.get_bounding_client_rect();
        assert!((rect.right() - (left + 284.0)).abs() < 1.0, "{region:?}");
        assert!((rect.top() - (60.0 + f64::from(y))).abs() < 1.0);
    }
    stage.relay.show_row_bar(Region::Channel, None);
    leptos::task::tick().await;
    assert_eq!(stage.bars().len(), 1, "the bar is the thread's");
    stage.relay.show_row_bar(Region::Thread, None);
    leptos::task::tick().await;
    assert!(stage.bars().is_empty());
}

/// `MURMURE-938`: the wheel over the bar reaches the canvas under it, as far
/// as it turned.
#[wasm_bindgen_test]
async fn the_wheel_over_the_bar_moves_the_list() {
    let stage = Stage::new();
    stage.show(Region::Thread, stage.me, 20.0).await;
    let heard = Rc::new(RefCell::new(Vec::new()));
    let hears = Rc::clone(&heard);
    let listener =
        Closure::<dyn FnMut(web_sys::WheelEvent)>::new(move |ev: web_sys::WheelEvent| {
            hears.borrow_mut().push((ev.delta_y(), ev.delta_mode()));
        });
    stage
        .element("canvas + canvas")
        .add_event_listener_with_callback("wheel", listener.as_ref().unchecked_ref())
        .unwrap();
    let init = web_sys::WheelEventInit::new();
    init.set_bubbles(true);
    init.set_cancelable(true);
    init.set_delta_y(-37.0);
    init.set_delta_mode(1);
    let wheel = web_sys::WheelEvent::new_with_event_init_dict("wheel", &init).unwrap();
    stage.buttons()[0].dispatch_event(&wheel).unwrap();
    assert_eq!(*heard.borrow(), [(-37.0, 1)]);
}
