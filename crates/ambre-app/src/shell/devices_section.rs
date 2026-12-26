//! The signed-in devices, a section of the settings dialog
//! (`ambre-spec-session.md` section 3). One row shows each open session,
//! this device first. Each end passes through a question.

use ambre_bus::{Browser, DeviceName, OpenSession, SessionAsk, SessionPlace, System};
use ambre_chrome::Openness;
use ambre_chrome::commands::{tr, trf};
use ambre_core::{Instant, Relayed, StaticKey};
use leptos::prelude::*;
use leptos_icons::Icon;
use wasm_bindgen::JsValue;

use crate::devices::{Devices, Listed};
use crate::outbox::ShellOutbox;

/// The name a person knows a device by (`CHROME-679`).
fn device_label(device: Option<DeviceName>) -> String {
    let Some(DeviceName { browser, system }) = device else {
        return tr!("A device with no name").to_owned();
    };
    let browser = match browser {
        Browser::Other => tr!("Another browser"),
        Browser::Chrome => "Chrome",
        Browser::Edge => "Edge",
        Browser::Firefox => "Firefox",
        Browser::Opera => "Opera",
        Browser::Safari => "Safari",
        Browser::Samsung => "Samsung Internet",
    };
    let system = match system {
        System::Other => tr!("another system"),
        System::Android => "Android",
        System::ChromeOs => "ChromeOS",
        System::Ios => "iOS",
        System::Linux => "Linux",
        System::MacOs => "macOS",
        System::Windows => "Windows",
    };
    trf!("{browser} on {system}", browser = browser, system = system)
}

/// The day of `at` in the reader's zone and the interface language, with its
/// year when it is not this one. `None` for today.
fn day(at: Instant<Relayed>) -> Option<String> {
    let now = js_sys::Date::new_0();
    let date = js_sys::Date::new(&JsValue::from_f64(at.get() as f64));
    let same_year = date.get_full_year() == now.get_full_year();
    if same_year && date.get_month() == now.get_month() && date.get_date() == now.get_date() {
        return None;
    }
    let options = js_sys::Object::new();
    let year = (!same_year).then_some(("year", "numeric"));
    for (key, value) in [("day", "numeric"), ("month", "long")]
        .into_iter()
        .chain(year)
    {
        let _ = js_sys::Reflect::set(&options, &key.into(), &value.into());
    }
    let tag = match ambre_chrome::language() {
        ambre_chrome::commands::Locale::En => "en-GB",
        ambre_chrome::commands::Locale::Fr => "fr",
    };
    Some(date.to_locale_date_string(tag, &options).into())
}

/// When the device signed in and when it was last used. The last use of this
/// device is now, so its row leaves it out.
fn times(session: &OpenSession) -> String {
    let signed_in = session.signed_in_at.map(|at| {
        day(at).map_or_else(
            || tr!("Signed in today").to_owned(),
            |day| trf!("Signed in {}", day),
        )
    });
    if session.place == SessionPlace::Here {
        return signed_in.unwrap_or_default();
    }
    let used = day(session.last_used_at);
    match (signed_in, used) {
        (Some(signed_in), None) => trf!("{}, used today", signed_in),
        (Some(signed_in), Some(used)) => trf!(
            "{signed_in}, used {used}",
            signed_in = signed_in,
            used = used
        ),
        (None, None) => tr!("Used today").to_owned(),
        (None, Some(used)) => trf!("Used {}", used),
    }
}

/// The picture of the kind of device.
const fn device_icon(device: Option<DeviceName>) -> icondata::Icon {
    match device {
        None => icondata::LuCircleHelp,
        Some(DeviceName {
            system: System::Android | System::Ios,
            ..
        }) => icondata::LuSmartphone,
        Some(_) => icondata::LuLaptop,
    }
}

/// The question an end asks, kept while its dialog fades.
#[derive(Clone, PartialEq, Eq)]
struct Asked {
    ask: SessionAsk,
    /// The session named. `None` for all the others.
    session: Option<OpenSession>,
}

/// The list of the signed-in devices, read again at each opening.
#[component]
pub(super) fn DevicesSection(
    open: RwSignal<Openness>,
    to_logic: StoredValue<ShellOutbox, LocalStorage>,
    /// The question to ask, which [`EndConfirm`] answers.
    asked: DeviceQuestion,
) -> impl IntoView {
    let devices = use_context::<Devices>().unwrap_or_else(Devices::new);
    Effect::new(move |_| {
        if open.get() == Openness::Open {
            to_logic.with_value(|outbox| devices.read(outbox));
        }
    });
    let ending = move || devices.ending.with(Option::is_some);
    let row = move |session: OpenSession| {
        let label = device_label(session.device);
        let when = times(&session);
        let end = match session.place {
            SessionPlace::Here => {
                view! { <span class="ambre-settings-session-here">{tr!("This device")}</span> }
                    .into_any()
            }
            SessionPlace::Elsewhere => {
                let question = Asked {
                    ask: SessionAsk::End(session.id),
                    session: Some(session.clone()),
                };
                view! {
                    <button
                        class="ambre-btn-secondary"
                        aria-label=trf!("End the session of {device}", device = label)
                        disabled=ending
                        on:click=move |_| asked.0.set(Some(question.clone()))
                    >
                        {tr!(ctxt = "session", "End")}
                    </button>
                }
                .into_any()
            }
        };
        view! {
            <li class="ambre-settings-session">
                <Icon icon=device_icon(session.device) />
                <span class="ambre-settings-session-text">
                    <b>{label}</b>
                    <small>{when}</small>
                </span>
                {end}
            </li>
        }
    };
    let list = move || match devices.listed.get() {
        Listed::Reading => {
            view! { <p role="status">{tr!("Reading the list of devices...")}</p> }.into_any()
        }
        Listed::Unread => view! {
            <p role="alert">
                {tr!("The list of devices could not be read. Check the connection.")}
            </p>
            <button
                class="ambre-btn-secondary ambre-settings-sessions-again"
                on:click=move |_| to_logic.with_value(|outbox| devices.read(outbox))
            >
                {tr!("Try again")}
            </button>
        }
        .into_any(),
        Listed::Read(sessions) => {
            // The others are ended together even when none shows: a session
            // older than the list is in no row (`SRV-471`).
            let alone = sessions
                .iter()
                .all(|session| session.place == SessionPlace::Here);
            view! {
                <ul>{sessions.into_iter().map(row).collect_view()}</ul>
                {alone.then(|| view! { <p>{tr!("No other device is in the list.")}</p> })}
                <button
                    class="ambre-btn-secondary ambre-settings-sessions-others"
                    disabled=ending
                    on:click=move |_| asked.0.set(Some(Asked {
                        ask: SessionAsk::EndOthers,
                        session: None,
                    }))
                >
                    {tr!("End all other sessions")}
                </button>
            }
            .into_any()
        }
    };
    view! {
        <section class="ambre-settings-sessions" aria-label=tr!("Signed-in devices")>
            <h3>{tr!("Signed-in devices")}</h3>
            {list}
        </section>
    }
}

/// The question the section asks and the dialog answers.
#[derive(Clone, Copy)]
pub(super) struct DeviceQuestion(RwSignal<Option<Asked>>);

impl DeviceQuestion {
    pub(super) fn new() -> Self {
        Self(RwSignal::new(None))
    }
}

/// The question every end passes through (`CHROME-680`). It names the device
/// and says plainly what an end does not do. Only the confirming action asks
/// the relay; Cancel, Escape and the backdrop send nothing.
#[component]
pub(super) fn EndConfirm(
    asked: DeviceQuestion,
    to_logic: StoredValue<ShellOutbox, LocalStorage>,
) -> impl IntoView {
    let devices = use_context::<Devices>().unwrap_or_else(Devices::new);
    let asked = asked.0;
    let open = RwSignal::new(Openness::Closed);
    Effect::new(move |_| {
        open.set(if asked.with(Option::is_some) {
            Openness::Open
        } else {
            Openness::Closed
        });
    });
    let confirm = move |_| {
        if let Some(question) = asked.get_untracked() {
            to_logic.with_value(|outbox| devices.end(outbox, question.ask));
        }
        asked.set(None);
    };
    let question = move || {
        asked.get().map(|question| {
            let (title, named, effect, confirming) = match question.session {
                Some(session) => (
                    tr!("End this session?"),
                    Some(format!("{}. {}", device_label(session.device), times(&session))),
                    tr!("The device is signed out within seconds and gets no more notifications."),
                    tr!("End the session"),
                ),
                None => (
                    tr!("End all other sessions?"),
                    None,
                    tr!(
                        "Every other device is signed out within seconds, and this one stays signed in. A device signed in long ago that is not in the list is signed out too."
                    ),
                    tr!("End all others"),
                ),
            };
            view! {
                <h3>{title}</h3>
                {named.map(|device| view! { <p class="ambre-settings-session-named">{device}</p> })}
                <p>{effect}</p>
                <p>{tr!(
                    "A device that is offline is signed out at its next connection. A request it was already allowed to make can still work for up to 15 minutes. Its copies of your documents stay on its disk, sealed. If it was stolen, also end its session with Google or your organization."
                )}</p>
                <div class="ambre-confirm-actions">
                    <button class="ambre-btn-secondary" on:click=move |_| asked.set(None)>
                        {tr!("Cancel")}
                    </button>
                    <button class="ambre-btn-danger" on:click=confirm>{confirming}</button>
                </div>
            }
        })
    };
    view! {
        <ambre_chrome::Dialog
            open=open
            on_close=Callback::new(move |()| asked.set(None))
            class={StaticKey::<ambre_core::CssClasses>::new("ambre-confirm-dialog ambre-end-session")}
        >
            {question}
        </ambre_chrome::Dialog>
    }
}

/// The browser-tier tests of the section.
#[cfg(test)]
#[path = "devices_section_tests.rs"]
mod tests;
