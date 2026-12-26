use super::*;
use crate::devices::Heard;
use ambre_bus::{Request, RestCommand, RestEvent};
use ambre_core::Seq;
use ambre_core::id::{Id, Session};
use ambre_logic::app::{LogicCommand, UiEvent};
use wasm_bindgen::JsCast as _;
use wasm_bindgen_test::wasm_bindgen_test;

/// The section and its question on a page, over a queue the test reads.
struct Bench {
    page: web_sys::Element,
    devices: Devices,
    outbox: ShellOutbox,
    sent: ambre_bus::conduit::Receiver<LogicCommand>,
    _mounted: super::super::test_mount::Mounted,
}

impl Bench {
    async fn open() -> Self {
        let document = web_sys::window().unwrap().document().unwrap();
        let page = document.create_element("div").unwrap();
        document.body().unwrap().append_child(&page).unwrap();
        let (to_logic, sent) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
            ambre_bus::conduit::ChannelSlots,
        >::of::<8>());
        let outbox = ShellOutbox::new(to_logic);
        let devices = Devices::new();
        let mounted = super::super::test_mount::mount_owned(page.clone().unchecked_into(), {
            let outbox = outbox.clone();
            move || {
                provide_context(devices);
                let to_logic = StoredValue::new_local(outbox);
                let asked = DeviceQuestion::new();
                view! {
                    <DevicesSection open=RwSignal::new(Openness::Open) to_logic=to_logic asked=asked />
                    <EndConfirm asked=asked to_logic=to_logic />
                }
            }
        });
        leptos::task::tick().await;
        Self {
            page,
            devices,
            outbox,
            sent,
            _mounted: mounted,
        }
    }

    /// The next request of the page about its sessions.
    fn asked(&self) -> Option<(Seq<Request>, SessionAsk)> {
        std::iter::from_fn(|| self.sent.try_recv().ok()).find_map(|cmd| match cmd {
            LogicCommand::Rest {
                id,
                cmd: RestCommand::Sessions { ask },
            } => Some((id, ask)),
            _ => None,
        })
    }

    async fn hear(&self, id: Seq<Request>, evt: RestEvent) -> Heard {
        let heard = self
            .devices
            .hear(&UiEvent::Rest { id: Some(id), evt }, &self.outbox);
        leptos::task::tick().await;
        heard
    }

    async fn fail(&self, id: Seq<Request>) -> Heard {
        let ev = UiEvent::ApiError {
            id: Some(id),
            request: ambre_bus::ApiRequest::Rest,
            failure: ambre_core::ApiFailure::NoAnswer,
        };
        let heard = self.devices.hear(&ev, &self.outbox);
        leptos::task::tick().await;
        heard
    }

    async fn press(&self, selector: &str) {
        self.page
            .query_selector(selector)
            .unwrap()
            .unwrap_or_else(|| panic!("no {selector}"))
            .unchecked_into::<web_sys::HtmlElement>()
            .click();
        leptos::task::tick().await;
    }

    fn text(&self, selector: &str) -> Vec<String> {
        let found = self.page.query_selector_all(selector).unwrap();
        (0..found.length())
            .filter_map(|at| found.item(at)?.text_content())
            .collect()
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        self.page.remove();
    }
}

/// An instant of 21 November 2020, a year no test runs in.
const LONG_AGO: Instant<Relayed> = Instant::new(1_605_960_000_000);

fn session(place: SessionPlace, device: Option<DeviceName>) -> OpenSession {
    OpenSession {
        id: Id::<Session>::mint(),
        place,
        device,
        signed_in_at: device.map(|_| LONG_AGO),
        last_used_at: LONG_AGO,
    }
}

fn three() -> Vec<OpenSession> {
    vec![
        session(
            SessionPlace::Here,
            Some(DeviceName {
                browser: Browser::Firefox,
                system: System::Linux,
            }),
        ),
        session(
            SessionPlace::Elsewhere,
            Some(DeviceName {
                browser: Browser::Chrome,
                system: System::Android,
            }),
        ),
        session(SessionPlace::Elsewhere, None),
    ]
}

/// `CHROME-679`: each device shows under a name a person knows, with the days
/// of its sign-in and of its last use. This device has no End, and a session
/// with no name says so.
#[wasm_bindgen_test]
async fn the_settings_list_each_signed_in_device() {
    ambre_chrome::set_language(ambre_chrome::commands::Locale::En);
    let bench = Bench::open().await;
    let (id, ask) = bench.asked().expect("an opening reads the list");
    assert_eq!(ask, SessionAsk::List);
    let sessions = three();
    assert_eq!(
        bench.hear(id, RestEvent::Sessions { sessions }).await,
        Heard::List
    );
    assert_eq!(
        bench.text(".ambre-settings-session b"),
        [
            "Firefox on Linux",
            "Chrome on Android",
            "A device with no name"
        ]
    );
    assert_eq!(
        bench.text(".ambre-settings-session small"),
        [
            "Signed in 21 November 2020",
            "Signed in 21 November 2020, used 21 November 2020",
            "Used 21 November 2020"
        ]
    );
    assert_eq!(bench.text(".ambre-settings-session-here"), ["This device"]);
    assert_eq!(bench.text(".ambre-settings-session button").len(), 2);

    // An answer to an older read changes nothing.
    let late = RestEvent::Sessions { sessions: vec![] };
    bench.hear(ambre_bus::next_request(), late).await;
    assert_eq!(bench.text(".ambre-settings-session").len(), 3);
}

/// `CHROME-679`: a list the relay does not answer says so and asks again on a
/// press. No toast repeats it.
#[wasm_bindgen_test]
async fn a_list_that_is_not_read_says_so_and_asks_again() {
    let bench = Bench::open().await;
    let (id, _) = bench.asked().expect("an opening reads the list");
    assert_eq!(bench.fail(id).await, Heard::List);
    assert_eq!(bench.text(".ambre-settings-sessions [role=alert]").len(), 1);
    bench.press(".ambre-settings-sessions-again").await;
    assert_eq!(bench.asked().map(|(_, ask)| ask), Some(SessionAsk::List));
    assert!(
        bench
            .text(".ambre-settings-sessions [role=alert]")
            .is_empty()
    );
}

/// `CHROME-680`: an end asks its question first, and a cancel sends nothing.
/// The confirmed end names its session, and the row stays until the relay
/// answers. A refused end reads the list again too.
#[wasm_bindgen_test]
async fn an_end_passes_through_its_question_and_waits_for_the_relay() {
    let bench = Bench::open().await;
    let (id, _) = bench.asked().expect("an opening reads the list");
    let sessions = three();
    let phone = sessions[1].id;
    bench.hear(id, RestEvent::Sessions { sessions }).await;

    let end = ".ambre-settings-session:nth-child(2) button";
    bench.press(end).await;
    assert!(
        bench.text(".ambre-settings-session-named")[0].starts_with("Chrome on Android"),
        "the question names the device"
    );
    let limits = bench.text(".ambre-end-session p").join(" ");
    assert!(limits.contains("offline"), "{limits}");
    assert!(limits.contains("stay on its disk"), "{limits}");
    bench.press(".ambre-end-session .ambre-btn-secondary").await;
    assert_eq!(bench.asked(), None, "a cancel sends nothing");

    bench.press(end).await;
    bench.press(".ambre-end-session .ambre-btn-danger").await;
    let (id, ask) = bench.asked().expect("the confirmed end");
    assert_eq!(ask, SessionAsk::End(phone));
    assert_eq!(bench.text(".ambre-settings-session").len(), 3);
    assert!(
        bench
            .page
            .query_selector(&format!("{end}[disabled]"))
            .unwrap()
            .is_some(),
        "one end at a time"
    );
    assert_eq!(
        bench.hear(id, RestEvent::SessionsChanged).await,
        Heard::Ended(SessionAsk::End(phone))
    );
    assert_eq!(bench.asked().map(|(_, ask)| ask), Some(SessionAsk::List));

    bench.press(".ambre-settings-sessions-others").await;
    bench.press(".ambre-end-session .ambre-btn-danger").await;
    let (id, ask) = bench.asked().expect("the end of all the others");
    assert_eq!(ask, SessionAsk::EndOthers);
    assert_eq!(bench.fail(id).await, Heard::Other, "a toast names it");
    assert_eq!(bench.asked().map(|(_, ask)| ask), Some(SessionAsk::List));
}

/// `CHROME-679`: with no other device in the list, the control that ends all
/// the others stays, since an older session is in no row.
#[wasm_bindgen_test]
async fn a_lone_device_can_still_end_the_sessions_no_row_shows() {
    let bench = Bench::open().await;
    let (id, _) = bench.asked().expect("an opening reads the list");
    let mut sessions = three();
    sessions.truncate(1);
    bench.hear(id, RestEvent::Sessions { sessions }).await;
    assert_eq!(bench.text(".ambre-settings-sessions p").len(), 1);
    assert_eq!(bench.text(".ambre-settings-sessions-others").len(), 1);
}
