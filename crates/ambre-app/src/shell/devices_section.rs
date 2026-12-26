//! The signed-in devices, a section of the settings dialog
//! (`ambre-spec-session.md` section 3). One row shows each open session,
//! this device first. Each end passes through a question.

use ambre_bus::{Browser, DeviceName, OpenSession, SessionAsk, SessionPlace, System};
use ambre_chrome::Openness;
use ambre_chrome::commands::{tr, trf};
use ambre_core::{Flag as _, Instant, Relayed, StaticKey};
use leptos::prelude::*;
use wasm_bindgen::JsValue;

use super::parts::{self, Look, Voice};
use crate::devices::{Asked, Devices, List, Listed};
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

/// The list of the signed-in devices, read again at each opening.
#[component]
pub(super) fn DevicesSection(
    open: RwSignal<Openness>,
    to_logic: StoredValue<ShellOutbox, LocalStorage>,
) -> impl IntoView {
    let devices = use_context::<Devices>().unwrap_or_else(Devices::new);
    let read = move || to_logic.with_value(|outbox| devices.read(outbox));
    Effect::new(move |_| {
        if open.get() == Openness::Open {
            read();
        }
    });
    view! {
        <section class="ambre-settings-sessions" aria-label=tr!("Signed-in devices")>
            <h3>{tr!("Signed-in devices")}</h3>
            {move || devices.0.with(|list| faces(devices, list, read))}
        </section>
    }
}

/// What the section shows of `list`.
fn faces(devices: Devices, list: &List, read: impl Fn() + 'static) -> Vec<AnyView> {
    let sessions = match &list.listed {
        Listed::Reading => {
            let wait = tr!("Reading the list of devices...");
            return vec![parts::line(Some(Voice::Status), wait)];
        }
        Listed::Unread => {
            let failed = tr!("The list of devices could not be read. Check the connection.");
            return vec![
                parts::line(Some(Voice::Alert), failed),
                parts::named_button(
                    "ambre-btn-secondary ambre-settings-sessions-again",
                    tr!("Try again"),
                    None::<String>,
                    false,
                    read,
                ),
            ];
        }
        Listed::Read(sessions) => sessions,
    };
    let idle = list.is_ending();
    let rows: Vec<_> = sessions
        .iter()
        .map(|session| {
            let label = device_label(session.device);
            let end = match session.place {
                SessionPlace::Here => parts::row_note(tr!("This device")),
                SessionPlace::Elsewhere => {
                    let question = Asked {
                        ask: SessionAsk::End(session.id),
                        session: Some(session.clone()),
                    };
                    parts::named_button(
                        Look::Quiet.class(),
                        tr!(ctxt = "session", "End"),
                        Some(trf!("End the session of {device}", device = label)),
                        idle,
                        move || devices.question(Some(question.clone())),
                    )
                }
            };
            parts::row(device_icon(session.device), label, times(session), end)
        })
        .collect();
    let mut faces = vec![view! { <ul>{rows}</ul> }.into_any()];
    // The others are ended together even when none shows: a session older
    // than the list is in no row (`SRV-471`).
    if sessions
        .iter()
        .all(|session| session.place == SessionPlace::Here)
    {
        faces.push(parts::line(None, tr!("No other device is in the list.")));
    }
    faces.push(parts::named_button(
        "ambre-btn-secondary ambre-settings-sessions-others",
        tr!("End all other sessions"),
        None::<String>,
        idle,
        move || {
            devices.question(Some(Asked {
                ask: SessionAsk::EndOthers,
                session: None,
            }));
        },
    ));
    faces
}

/// The question every end passes through (`CHROME-680`). It names the device
/// and says plainly what an end does not do. Only the confirming action asks
/// the relay; Cancel, Escape and the backdrop send nothing.
#[component]
pub(super) fn EndConfirm(to_logic: StoredValue<ShellOutbox, LocalStorage>) -> impl IntoView {
    let devices = use_context::<Devices>().unwrap_or_else(Devices::new);
    let open = RwSignal::new(Openness::Closed);
    Effect::new(move |_| {
        let asks = Openness::from_bool(devices.0.with(|list| list.asked.is_some()));
        if open.get_untracked() != asks {
            open.set(asks);
        }
    });
    let question = move || {
        let asked = devices.0.with(|list| list.asked.clone())?;
        let (title, named, effect, confirming) = match asked.session {
            Some(session) => (
                tr!("End this session?"),
                format!("{}. {}", device_label(session.device), times(&session)),
                tr!("The device is signed out within seconds and gets no more notifications."),
                tr!("End the session"),
            ),
            None => (
                tr!("End all other sessions?"),
                String::new(),
                tr!(
                    "Every other device is signed out within seconds, and this one stays signed in. A device signed in long ago that is not in the list is signed out too."
                ),
                tr!("End all others"),
            ),
        };
        let limits = tr!(
            "A device that is offline is signed out at its next connection. A request it was already allowed to make can still work for up to 15 minutes. Its copies of your documents stay on its disk, sealed. If it was stolen, also end its session with Google or your organization."
        );
        let mut faces = vec![view! { <h3>{title}</h3> }.into_any()];
        if !named.is_empty() {
            faces.push(parts::styled_line(
                "ambre-settings-session-named",
                None,
                named,
            ));
        }
        faces.push(parts::line(None, effect));
        faces.push(parts::line(None, limits));
        faces.push(parts::actions(vec![
            parts::button(Look::Quiet, tr!("Cancel"), move || devices.question(None)),
            parts::button(Look::Danger, confirming, move || {
                to_logic.with_value(|outbox| devices.end(outbox));
            }),
        ]));
        Some(faces)
    };
    view! {
        <ambre_chrome::Dialog
            open=open
            on_close=Callback::new(move |()| devices.question(None))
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
