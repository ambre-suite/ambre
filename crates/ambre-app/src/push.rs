//! The push of a closed tab: the page subscribes the browser under the
//! relay's VAPID key (`ambre-spec-push.md`).
//!
//! The page registers the one service worker of the client, `sw.js`. It
//! holds no key, runs no client and handles no fetch: a push wakes it, and
//! it raises one notification that names nothing (`ARCH-145`,
//! `PUSH-028`). This file is the only one of `crates/` that names the
//! service worker. The page subscribes only once the user allowed
//! notifications. It asks nothing on its own: the question rides on the
//! first notice of an open tab.

use std::cell::RefCell;
use std::rc::Rc;

use ambre_bus::RestCommand;
use ambre_core::{Opaque, PushEndpoints, PushKeys};
use ambre_logic::app::LogicCommand;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Notification, NotificationPermission, PushSubscription, PushSubscriptionOptionsInit,
    ServiceWorkerRegistration,
};

/// The path of the service worker, served beside the page. Its scope is the
/// whole site, so a click on a notification may focus any tab.
const WORKER_PATH: &str = "/sw.js";

/// The key of the relay and the way to the Logic thread, held for a
/// permission the user grants later.
struct Held {
    key: Opaque<PushKeys>,
    send: Rc<dyn Fn(LogicCommand)>,
}

thread_local! {
    static HELD: RefCell<Option<Held>> = const { RefCell::new(None) };
}

/// The relay named its key: subscribe now if the user already allowed
/// notifications, or once they do (`PUSH-003`).
pub(crate) fn subscribe(key: Opaque<PushKeys>, send: Rc<dyn Fn(LogicCommand)>) {
    HELD.with(|held| *held.borrow_mut() = Some(Held { key, send }));
    permission_granted();
}

/// The user allowed notifications: subscribe under the held key, if any.
pub(crate) fn permission_granted() {
    if Notification::permission() != NotificationPermission::Granted {
        return;
    }
    let Some((key, send)) = HELD.with(|held| {
        held.borrow()
            .as_ref()
            .map(|h| (h.key.clone(), Rc::clone(&h.send)))
    }) else {
        return;
    };
    wasm_bindgen_futures::spawn_local(async move {
        match subscribed(&key).await {
            Ok(endpoint) => send(LogicCommand::Rest {
                id: ambre_bus::next_request(),
                cmd: RestCommand::SubscribePush { endpoint },
            }),
            Err(error) => tracing::warn!("push: the browser did not subscribe: {error:?}"),
        }
    });
}

/// The session ended: the page forgets the key. The Sync worker already
/// removed the device from the relay (`PUSH-023`).
pub(crate) fn forget() {
    HELD.with(|held| *held.borrow_mut() = None);
}

/// Registers the worker and subscribes the browser under `key`, and answers
/// the endpoint of the subscription. A subscription under an earlier key of
/// the relay is dropped first, since the browser refuses a second key.
async fn subscribed(key: &Opaque<PushKeys>) -> Result<Opaque<PushEndpoints>, JsValue> {
    let window = web_sys::window().ok_or_else(|| JsValue::from_str("no window"))?;
    let navigator = window.navigator();
    if !js_sys::Reflect::has(&navigator, &JsValue::from_str("serviceWorker"))? {
        return Err(JsValue::from_str("no service worker in this context"));
    }
    let registration: ServiceWorkerRegistration =
        JsFuture::from(navigator.service_worker().register(WORKER_PATH))
            .await?
            .dyn_into()?;
    let manager = registration.push_manager()?;
    let bytes = URL_SAFE_NO_PAD
        .decode(key.as_str())
        .map_err(|_| JsValue::from_str("the relay's key is not base64url"))?;
    let options = PushSubscriptionOptionsInit::new();
    options.set_user_visible_only(true);
    options
        .set_application_server_key_opt_u8_array(Some(&js_sys::Uint8Array::from(bytes.as_slice())));
    let first = JsFuture::from(manager.subscribe_with_options(&options)?).await;
    let subscription = match first {
        Ok(subscription) => subscription,
        Err(_) => {
            // A subscription under another key: drop it, then subscribe again.
            let held = JsFuture::from(manager.get_subscription()?).await?;
            if let Ok(old) = held.dyn_into::<PushSubscription>() {
                JsFuture::from(old.unsubscribe()?).await?;
            }
            JsFuture::from(manager.subscribe_with_options(&options)?).await?
        }
    };
    let subscription: PushSubscription = subscription.dyn_into()?;
    Ok(Opaque::new(subscription.endpoint()))
}
