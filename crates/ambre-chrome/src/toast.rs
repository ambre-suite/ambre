// ambre-chrome/src/toast.rs
// ============================================================================
// Toasts -- transient notifications in an ARIA live region
// (ambre-spec-accessibility.md, CHROME-006). The host is a `position: fixed`
// container marked `role="status" aria-live="polite"`, so screen readers
// announce each new toast without stealing focus. A visual toast is hidden
// from them, because a live line of the page already says its words. Entrance/exit are CSS
// transform/opacity animations run by the compositor, off the canvas rAF budget:
// zero millisecond stolen from the frame (ambre-spec-chrome.md).
//
// Shared, app-agnostic: an app pushes messages through the `Toasts` handle; the
// `ToastHost` renders + auto-dismisses them. Written once for every Ambre app.
//
// A toast may carry one action, such as Undo. Its button sits in the tab order,
// and the toast stays while the focus or the pointer is in it (`CHROME-652`,
// `CHROME-653`).
// ============================================================================

use std::collections::HashSet;
use std::time::Duration;

use ambre_core::{Seq, SeqKind};
use leptos::prelude::*;

use crate::For;

/// Severity of a toast -- drives its accent stripe (status tokens) and, for
/// errors, a longer dwell so they are not missed.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Warning,
    Error,
}

impl ToastKind {
    fn class(self) -> &'static str {
        match self {
            ToastKind::Info => "info",
            ToastKind::Success => "success",
            ToastKind::Warning => "warning",
            ToastKind::Error => "error",
        }
    }

    /// Auto-dismiss delay. Errors linger longer.
    fn dwell(self) -> Duration {
        match self {
            ToastKind::Error => Duration::from_millis(7000),
            _ => Duration::from_millis(4000),
        }
    }
}

/// Whether a screen reader announces a toast. A live line of the page can
/// already announce the words of a toast. That toast is visual alone, so a
/// screen reader does not read the words twice (`CHROME-136`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToastVoice {
    /// The live region announces the toast (`CHROME-006`).
    Announced,
    /// The toast is hidden from assistive technology: another line of the
    /// page announces the same words.
    Visual,
    /// The live region says the words, and the page draws no toast: it shows
    /// the result already (`CHROME-765`).
    Spoken,
}

/// Whether the page draws a line of the live region.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Drawn {
    Yes,
    No,
}

/// The number a toast is raised under, so a dismissal names that toast alone.
pub enum ToastId {}

impl SeqKind for ToastId {
    type IssueRight = ();
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ToastId");
}

/// The one action a toast offers, such as Undo: the words of its button and
/// what a press runs. A press also dismisses the toast.
#[derive(Clone)]
pub struct ToastAction {
    pub label: String,
    pub run: Callback<()>,
}

/// How long a toast that offers an action stays: long enough to reach its
/// button from the keyboard.
const ACTION_DWELL: Duration = Duration::from_millis(10_000);

#[derive(Clone)]
struct Toast {
    id: Seq<ToastId>,
    message: String,
    kind: ToastKind,
    voice: ToastVoice,
    stay: Stay,
    action: Option<ToastAction>,
}

ambre_core::define_flag! {
    /// Whether a toast leaves by itself.
    enum Stay {
        /// It leaves after its dwell.
        Passing,
        /// It stays until its raiser or the user closes it, and offers the
        /// button that closes it (`CHROME-758`).
        Standing,
    }
}

/// Shared toast store. Cheap to copy (just signals); created inside the Leptos
/// owner and handed to the `ToastHost` plus anything that raises notifications.
#[derive(Clone, Copy)]
pub struct Toasts {
    items: RwSignal<Vec<Toast>>,
    next_id: RwSignal<Seq<ToastId>>,
    /// The toasts that hold the focus or the pointer: their timers wait.
    held: RwSignal<HashSet<Seq<ToastId>>>,
    /// How long a toast that offers an action stays.
    action_dwell: Duration,
}

impl Default for Toasts {
    fn default() -> Self {
        Self::new()
    }
}

impl Toasts {
    pub fn new() -> Self {
        Self {
            items: RwSignal::new(Vec::new()),
            next_id: RwSignal::new(Seq::ZERO),
            held: RwSignal::new(HashSet::new()),
            action_dwell: ACTION_DWELL,
        }
    }

    /// The same store, whose action toasts stay `dwell`. A test waits less
    /// than the ten seconds a person gets.
    #[must_use]
    pub fn with_action_dwell(self, dwell: Duration) -> Self {
        Self {
            action_dwell: dwell,
            ..self
        }
    }

    pub fn info(self, message: impl Into<String>) {
        self.push(ToastKind::Info, message);
    }
    pub fn success(self, message: impl Into<String>) {
        self.push(ToastKind::Success, message);
    }
    pub fn warning(self, message: impl Into<String>) {
        self.push(ToastKind::Warning, message);
    }
    pub fn error(self, message: impl Into<String>) {
        self.push(ToastKind::Error, message);
    }

    /// Raise an announced toast and schedule its auto-dismiss.
    pub fn push(self, kind: ToastKind, message: impl Into<String>) {
        self.raise(kind, ToastVoice::Announced, message);
    }

    /// Say `message` to a screen reader alone. It is for a result the page
    /// shows already (`CHROME-765`).
    pub fn say(self, message: impl Into<String>) {
        self.raise(ToastKind::Info, ToastVoice::Spoken, message);
    }

    /// Raise an announced toast, unless one with the same words stands.
    pub fn raise_once(self, kind: ToastKind, message: impl Into<String>) {
        let message = message.into();
        let stands = self
            .items
            .with_untracked(|items| items.iter().any(|toast| toast.message == message));
        if !stands {
            self.push(kind, message);
        }
    }

    /// Raise a toast under `voice` and schedule its auto-dismiss.
    pub fn raise(
        self,
        kind: ToastKind,
        voice: ToastVoice,
        message: impl Into<String>,
    ) -> RaisedToast {
        self.add(kind, voice, message.into(), Stay::Passing, None)
    }

    /// Raise an announced toast that offers `action`, and schedule its
    /// auto-dismiss (`CHROME-652`). It stays longer than a plain toast, and
    /// while the focus or the pointer is in it (`CHROME-653`).
    pub fn raise_with_action(
        self,
        kind: ToastKind,
        message: impl Into<String>,
        action: ToastAction,
    ) -> RaisedToast {
        self.add(
            kind,
            ToastVoice::Announced,
            message.into(),
            Stay::Passing,
            Some(action),
        )
    }

    /// Raise an announced toast that stays until its raiser or the user
    /// closes it (`CHROME-758`). One with the same words that stands already
    /// is handed back, and nothing is said twice.
    pub fn raise_to_stay(
        self,
        kind: ToastKind,
        message: impl Into<String>,
        action: Option<ToastAction>,
    ) -> RaisedToast {
        let message = message.into();
        let stands = self.items.with_untracked(|items| {
            items
                .iter()
                .find(|toast| toast.stay == Stay::Standing && toast.message == message)
                .map(|toast| toast.id)
        });
        match stands {
            Some(id) => RaisedToast { toasts: self, id },
            None => self.add(kind, ToastVoice::Announced, message, Stay::Standing, action),
        }
    }

    /// The toasts the page draws, or the lines it says alone.
    fn of(self, drawn: Drawn) -> Vec<Toast> {
        let mut items = self.items.get();
        items.retain(|toast| (toast.voice == ToastVoice::Spoken) == (drawn == Drawn::No));
        items
    }

    fn add(
        self,
        kind: ToastKind,
        voice: ToastVoice,
        message: String,
        stay: Stay,
        action: Option<ToastAction>,
    ) -> RaisedToast {
        let id = self.next_id.get_untracked();
        self.next_id.set(id.next());
        let dwell = if action.is_some() {
            self.action_dwell
        } else {
            kind.dwell()
        };
        self.items.update(|v| {
            v.push(Toast {
                id,
                message,
                kind,
                voice,
                stay,
                action,
            });
        });
        if stay == Stay::Passing {
            self.expire(id, dwell);
        }
        RaisedToast { toasts: self, id }
    }

    /// Dismiss toast `id` after `dwell`, unless it is held then: a held
    /// toast waits one more dwell.
    fn expire(self, id: Seq<ToastId>, dwell: Duration) {
        set_timeout(
            move || {
                let held = self.held.try_with_untracked(|h| h.contains(&id));
                match held {
                    Some(true) => self.expire(id, dwell),
                    Some(false) => self.dismiss(id),
                    None => {}
                }
            },
            dwell,
        );
    }

    fn dismiss(self, id: Seq<ToastId>) {
        self.held.try_update(|h| h.remove(&id));
        self.items.try_update(|v| v.retain(|t| t.id != id));
    }

    /// Mark toast `id` held: its timer waits.
    fn hold(self, id: Seq<ToastId>) {
        self.held.update(|h| {
            h.insert(id);
        });
    }

    /// Let toast `id` go: its next timer dismisses it.
    fn release(self, id: Seq<ToastId>) {
        self.held.update(|h| {
            h.remove(&id);
        });
    }
}

/// One toast on its way, which its raiser may end before its time.
#[derive(Clone, Copy)]
pub struct RaisedToast {
    toasts: Toasts,
    id: Seq<ToastId>,
}

impl RaisedToast {
    /// Take the toast off the page. A toast already gone changes nothing.
    pub fn dismiss(self) {
        self.toasts.dismiss(self.id);
    }
}

impl std::fmt::Debug for RaisedToast {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "RaisedToast({:?})", self.id)
    }
}

/// The live-region container. Mount once near the app root; it renders whatever
/// toasts are in `toasts`. Clicking a toast dismisses it early.
#[component]
pub fn ToastHost(toasts: Toasts) -> impl IntoView {
    view! {
        <div class="ambre-toasts" role="status" aria-live="polite" aria-atomic="false">
            <For
                each=move || toasts.of(Drawn::No)
                key=|t| t.id
                let:toast
            >
                <p class="ambre-toast-spoken">{toast.message}</p>
            </For>
            <For each=move || toasts.of(Drawn::Yes) key=|t| t.id let:toast>
                <div
                    class=format!("ambre-toast {}", toast.kind.class())
                    aria-hidden=(toast.voice == ToastVoice::Visual).then_some("true")
                    on:click=move |_| {
                        // Its words can be selected, and its own buttons close it.
                        if toast.stay == Stay::Passing {
                            toasts.dismiss(toast.id);
                        }
                    }
                    data-stays=(toast.stay == Stay::Standing).then_some("")
                    on:focusin=move |_| toasts.hold(toast.id)
                    on:focusout=move |_| toasts.release(toast.id)
                    on:pointerenter=move |_| toasts.hold(toast.id)
                    on:pointerleave=move |_| toasts.release(toast.id)
                >
                    <span class="ambre-toast-message">{toast.message.clone()}</span>
                    {toast.action.clone().map(|action| {
                        let run = action.run;
                        view! {
                            <button
                                type="button"
                                class="ambre-toast-action"
                                on:click=move |_| run.run(())
                            >
                                {action.label}
                            </button>
                        }
                    })}
                    {(toast.stay == Stay::Standing).then(|| view! {
                        <crate::IconButton
                            icon=icondata::LuX
                            label=ambre_commands::tr!("Close")
                            class="ambre-toast-close"
                            look=crate::IconLook::Ghost
                            on_press=Callback::new(move |()| toasts.dismiss(toast.id))
                        />
                    })}
                </div>
            </For>
        </div>
    }
}
