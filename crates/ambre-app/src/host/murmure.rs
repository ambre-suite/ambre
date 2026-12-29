// ambre-app/src/host/murmure.rs
// The page's side of a Murmure message region. The view lives in ambre-murmure
// and reads the page through closures. They give the pane, a member's name,
// and the time in the reader's language and zone.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use ambre_bus::{Authored, DraftKey, Instant, RowLabel, RowPlace, SealedRow};
use ambre_canvas::TextInput;
use ambre_core::id::{Id, User};
use ambre_logic::persistence::PersistenceStore;
use ambre_logic::store_rows;
use ambre_murmure::chrome::MurmureRelay;
use ambre_murmure::message::Attachment;
use ambre_murmure::ui::drafts::{DraftRows, DraftShelf, DraftWrite};
use ambre_murmure::ui::uploads::{download_name, opens_as};
use ambre_murmure::ui::view::PageReads;
use leptos::prelude::{GetUntracked, Set, Update};
use wasm_bindgen::JsValue;

use crate::vault::Vault;
use ambre_core::{Ms, Opaque, Seq, SeqKind, TimeSpan};

/// What the page tells a Murmure region, read from the shell's relay. `warn`
/// puts a warning in front of the user.
pub fn page_reads(relay: MurmureRelay, pipe: TextInput, warn: Rc<dyn Fn(&str)>) -> PageReads {
    let clock = LocalTime::new();
    PageReads {
        pane: Rc::new(move || relay.pane.get_untracked()),
        name_of: Rc::new(move |user| relay.member_name(user)),
        time_of: Rc::new(move |ts| clock.format(ts)),
        day_of: Rc::new({
            let days = LocalDay::new();
            move |ts| days.day(ts)
        }),
        now: Rc::new(super::probe::now),
        // `Date.now()` is a whole, non-negative count of milliseconds.
        wall_clock: Rc::new(|| Instant::<Authored>::new(js_sys::Date::now() as u64)),
        motion: Rc::new({
            // The query is asked once; its answer follows the user's setting.
            let query = web_sys::window()
                .and_then(|w| w.match_media("(prefers-reduced-motion: reduce)").ok())
                .flatten();
            move || {
                if query.as_ref().is_some_and(web_sys::MediaQueryList::matches) {
                    ambre_murmure::ui::pictures::Motion::Reduced
                } else {
                    ambre_murmure::ui::pictures::Motion::Full
                }
            }
        }),
        announce: Rc::new({
            let pipe = pipe.clone();
            move |text| pipe.announce(text)
        }),
        act_on: Rc::new(move |target| relay.target.set(target)),
        take_edit: Rc::new(move |region| relay.take_edit(region)),
        back: Rc::new(move || relay.pane.update(|pane| *pane = pane.back())),
        open: Rc::new(move |pane| relay.pane.set(pane)),
        me: Rc::new(move || relay.me()),
        pipe,
        members_of: Rc::new(move |channel| relay.members_of(channel)),
        show_mentions: Rc::new(move |region, list| relay.show_mentions(region, list)),
        take_pick: Rc::new(move |region| relay.take_pick(region)),
        show_bar: Rc::new(move |region, bar| relay.show_bar(region, bar)),
        take_press: Rc::new(move |region| relay.take_press(region)),
        take_returned: Rc::new(move |region| relay.take_returned(region)),
        take_capped: Rc::new(move || relay.take_capped()),
        cap_line: Rc::new(move |band| {
            let (channel, _) = relay.capped.get_untracked()?;
            if relay.cap_band.get_untracked() != band {
                relay.cap_band.set(band);
            }
            Some((channel, cap_room()))
        }),
        cap_sent: Rc::new(move |channel| relay.cap_sent(channel)),
        // The link of a message opens in this page.
        shut: Rc::new(move |region| relay.shuts(region).then(|| alone_room(region))),
        open_link: Rc::new(move |address: &ambre_core::LinkUrl| {
            match super::message_link_in(address) {
                Some(link) => relay.arriving.set(Some(link)),
                None => super::open_address(address),
            }
        }),
        linked: Rc::new(move |region| relay.linked_row(region)),
        leave_link: Rc::new(move || relay.leave_link()),
        check_link: Rc::new(move |check| relay.checking_link.set(Some(check))),
        show_refused: Rc::new(move |copy| relay.refused_copy.set(Some(copy))),
        show_target: Rc::new(move |target: Option<&ambre_core::LinkUrl>| {
            relay.link_target.set(target.cloned())
        }),
        show_row_bar: Rc::new(move |region, bar| relay.show_row_bar(region, bar)),
        pointing: Rc::new(ambre_murmure::chrome::pointing),
        drafts: relay.drafts(),
        ask_emoji: Rc::new(move |region| relay.ask_emoji(region)),
        take_emoji: Rc::new(move |region| relay.take_emoji(region)),
        take_files: Rc::new(move |region| relay.take_files(region)),
        take_bar: Rc::new(move |region| relay.take_bar(region)),
        channel_name: Rc::new(move |channel| relay.name_of(channel)),
        save_file: Rc::new(save_file),
        warn,
        // The page holds the call, and the render runtime the video of each slot.
        call: Rc::new(move || {
            crate::call_stage::stage(relay.me(), relay.pane.get_untracked().shown_channel())
        }),
        covered_top: Rc::new(follow_room),
        press_call: Rc::new(crate::call_stage::press),
        join_call: Rc::new(crate::call::join),
    }
}

/// How long a tab has to read the address of an image it opened before the
/// page lets the bytes go.
const OPENED_FOR: TimeSpan<Ms> = TimeSpan::<Ms>::new(60_000);

/// Hand the browser a file a member fetched. A raster image opens in a tab of
/// its own. Any other file saves, typed as a plain stream of bytes. So no
/// file a member sent runs in this page's origin.
/// The room the banner of the cap takes over the composer, with the gap
/// under it (the Murmure composer spec). `0` before it shows.
fn cap_room() -> ambre_core::Px<ambre_core::View> {
    use wasm_bindgen::JsCast as _;
    let tall = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.query_selector(".murmure-capline").ok().flatten())
        .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok())
        .map_or(0, |e| e.offset_height());
    // The gap under the banner is the stylesheet's `--space-3`.
    if tall > 0 {
        ambre_core::Px::<ambre_core::View>::new(tall as f32) + ambre_canvas::theme::SPACE_3
    } else {
        ambre_core::Px::<ambre_core::View>::ZERO
    }
}

/// The room the line of a direct message nobody else reads takes at the foot
/// of `region` (`MURMURE-990`). The page wraps it, so it is measured.
fn alone_room(region: ambre_murmure::Region) -> ambre_core::Px<ambre_core::View> {
    let selector = match region {
        ambre_murmure::Region::Channel => ".murmure-alone[data-region=channel]",
        ambre_murmure::Region::Thread => ".murmure-alone[data-region=thread]",
    };
    let tall = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.query_selector(selector).ok().flatten())
        .map_or(0.0, |e| e.get_bounding_client_rect().height());
    ambre_core::Px::<ambre_core::View>::new(tall as f32)
}

/// How far down the follow banner covers the content region, with the gap under it, zero
/// while no banner shows (`MURMURE-872`). The banner floats over the top of the channel, so the
/// list starts under it.
fn follow_room() -> ambre_core::Px<ambre_core::View> {
    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return ambre_core::Px::<ambre_core::View>::ZERO;
    };
    let rect = |selector: &str| {
        document
            .query_selector(selector)
            .ok()
            .flatten()
            .map(|e| e.get_bounding_client_rect())
    };
    match (rect(".murmure-follow"), rect(".ambre-content")) {
        // The gap under the banner is the stylesheet's `--space-5`.
        (Some(banner), Some(content)) if banner.bottom() > content.top() => {
            ambre_core::Px::<ambre_core::View>::new((banner.bottom() - content.top()) as f32)
                + ambre_canvas::theme::SPACE_5
        }
        _ => ambre_core::Px::<ambre_core::View>::ZERO,
    }
}

fn save_file(file: &Attachment, data: ambre_core::Payload<ambre_core::MediaBytes>) {
    use wasm_bindgen::JsCast;
    let opens = opens_as(&file.media_type);
    let parts = js_sys::Array::new();
    parts.push(&js_sys::Uint8Array::from(data.as_bytes()).buffer());
    let options = web_sys::BlobPropertyBag::new();
    options.set_type(
        opens
            .unwrap_or(ambre_core::KnownMediaType::OctetStream)
            .as_str(),
    );
    let url = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &options)
        .and_then(|blob| web_sys::Url::create_object_url_with_blob(&blob));
    let url = match url {
        Ok(url) => url,
        Err(e) => {
            tracing::warn!("Murmure: the file could not open: {e:?}");
            return;
        }
    };
    let Some(window) = web_sys::window() else {
        return;
    };
    if opens.is_some() {
        let _ = window.open_with_url_and_target_and_features(&url, "_blank", "noopener,noreferrer");
        let revoke = wasm_bindgen::closure::Closure::once_into_js(move || {
            let _ = web_sys::Url::revoke_object_url(&url);
        });
        let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(
            revoke.unchecked_ref(),
            OPENED_FOR.to_timer_i32(),
        );
        return;
    }
    let anchor = window
        .document()
        .and_then(|d| d.create_element("a").ok())
        .and_then(|e| e.dyn_into::<web_sys::HtmlAnchorElement>().ok());
    if let Some(anchor) = anchor {
        anchor.set_href(&url);
        anchor.set_download(download_name(file).as_str());
        anchor.click();
    }
    let _ = web_sys::Url::revoke_object_url(&url);
}

/// The page's drafts in the local store (`MURMURE-210`). The store opens
/// once the session names its user, in that user's database. The user's
/// rows load once both are known, and every write of the shelf lands in the
/// store from then on.
///
/// Each row lands sealed by the Sync worker, and opens through it when read
/// (`RESID-025`). A row that does not open leaves the store (`RESID-027`).
/// The shelf's key names a channel and a thread. So the row key is its tag,
/// and the key itself travels sealed in the row (`RESID-036`).
#[derive(Clone)]
pub struct DraftKeeper(Rc<RefCell<Keeper>>);

struct Keeper {
    shelf: DraftShelf,
    store: Option<PersistenceStore>,
    user: Option<Id<User>>,
    /// The user whose rows were read, so a second sign-in reads its own.
    loaded: Option<Id<User>>,
    vault: Vault,
    /// The row key of each shelf key this page read or wrote.
    slots: Rc<RefCell<HashMap<DraftKey, DraftKey>>>,
}

/// The rows on their way to their seal, by key: the number of the latest
/// write each waits for. A write that is no longer the latest of its key
/// lands nothing, so a delete made meanwhile stays a delete.
#[derive(Default)]
struct Sealing {
    next: Seq<DraftSeals>,
    latest: HashMap<DraftKey, Seq<DraftSeals>>,
}

/// The number of a draft write on its way to its seal, issued going up by
/// one [`Sealing`]. It crosses nothing: a write compares it to the latest.
enum DraftSeals {}

impl SeqKind for DraftSeals {
    type IssueRight = ();
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("DraftSeal");
}

/// The row key the worker's answer names: the tag of the shelf's key.
fn slot_of(tags: Option<Vec<ambre_core::FixedBytes<ambre_core::RowTag>>>) -> Option<DraftKey> {
    tags?.first().map(DraftKey::of_tag)
}

impl DraftKeeper {
    pub fn new(shelf: DraftShelf, vault: Vault) -> Self {
        Self(Rc::new(RefCell::new(Keeper {
            shelf,
            store: None,
            user: None,
            loaded: None,
            vault,
            slots: Rc::new(RefCell::new(HashMap::new())),
        })))
    }

    /// The store opened: the shelf writes into it.
    pub fn store_opened(&self, store: PersistenceStore) {
        let sink = store.clone();
        let (vault, slots) = {
            let keeper = self.0.borrow();
            (keeper.vault.clone(), Rc::clone(&keeper.slots))
        };
        let sealing = Rc::new(RefCell::new(Sealing::default()));
        self.0
            .borrow()
            .shelf
            .set_sink(Rc::new(move |write| match write {
                DraftWrite::Put { key, row } => {
                    let number = {
                        let mut sealing = sealing.borrow_mut();
                        sealing.next = sealing.next.next();
                        let number = sealing.next;
                        sealing.latest.insert(key.clone(), number);
                        number
                    };
                    let (sink, sealing) = (sink.clone(), Rc::clone(&sealing));
                    let (sealer, slots) = (vault.clone(), Rc::clone(&slots));
                    let plaintext = store_rows::draft_row(&key, &row.into_plaintext());
                    vault.tags_of(vec![RowLabel::Draft(key.clone())], move |tags| {
                        let Some(slot) = slot_of(tags) else {
                            tracing::warn!("Drafts: no session tags the draft");
                            return;
                        };
                        if sealing.borrow().latest.get(&key) != Some(&number) {
                            return;
                        }
                        slots.borrow_mut().insert(key.clone(), slot.clone());
                        let place = RowPlace::Draft(slot.clone());
                        sealer.seal(place, plaintext, move |sealed| {
                            let mut sealing = sealing.borrow_mut();
                            if sealing.latest.get(&key) != Some(&number) {
                                return;
                            }
                            sealing.latest.remove(&key);
                            match sealed {
                                Some(sealed) => sink.save_draft(&slot, &sealed),
                                None => tracing::warn!("Drafts: no session seals the draft"),
                            }
                        });
                    });
                }
                DraftWrite::Delete { key } => {
                    sealing.borrow_mut().latest.remove(&key);
                    let sink = sink.clone();
                    vault.tags_of(vec![RowLabel::Draft(key)], move |tags| {
                        if let Some(slot) = slot_of(tags) {
                            sink.delete_draft(&slot);
                        }
                    });
                }
                DraftWrite::DeleteRange { lower, upper } => {
                    let within = |key: &DraftKey| (&lower..=&upper).contains(&key);
                    sealing.borrow_mut().latest.retain(|key, _| !within(key));
                    // The row keys are tags, so no range of them holds a
                    // channel: each key this page knows in the range goes.
                    slots.borrow_mut().retain(|key, slot| {
                        if within(key) {
                            sink.delete_draft(slot);
                        }
                        !within(key)
                    });
                }
            }));
        self.0.borrow_mut().store = Some(store);
        self.load();
    }

    /// The session named `user`.
    pub fn signed_in(&self, user: Id<User>) {
        self.0.borrow_mut().user = Some(user);
        self.load();
    }

    /// Resolves once every write handed to the store so far has landed. A
    /// read starts only after each read-write transaction opened before it
    /// on the same store has ended, so a read is the barrier.
    pub async fn written(&self) {
        let store = self.0.borrow().store.clone();
        if let Some(store) = store {
            let (first, last) = DraftKey::every();
            let _ = store.load_drafts(&first, &last).await;
        }
    }

    /// Read the user's rows into the shelf, once the store and the user are
    /// both known. The database is the user's own, so every row is.
    fn load(&self) {
        let mut keeper = self.0.borrow_mut();
        let (Some(store), Some(user)) = (keeper.store.clone(), keeper.user) else {
            return;
        };
        if keeper.loaded == Some(user) {
            return;
        }
        keeper.loaded = Some(user);
        let shelf = keeper.shelf.clone();
        let vault = keeper.vault.clone();
        let slots = Rc::clone(&keeper.slots);
        wasm_bindgen_futures::spawn_local(async move {
            let (lower, upper) = DraftKey::every();
            let rows = store.load_drafts(&lower, &upper).await.unwrap_or_default();
            let keys: Vec<DraftKey> = rows.iter().map(|(slot, _)| slot.clone()).collect();
            let sealed = rows
                .into_iter()
                .map(|(slot, sealed)| SealedRow {
                    place: RowPlace::Draft(slot),
                    sealed,
                })
                .collect();
            vault.open(sealed, move |opened| {
                // No session holds the key: the rows stay for the next.
                let opened = opened.unwrap_or_default();
                let mut drafts = Vec::new();
                for (slot, row) in keys.into_iter().zip(opened) {
                    let draft =
                        row.as_ref()
                            .and_then(store_rows::read_draft_row)
                            .and_then(|(key, row)| {
                                Some((key, Opaque::<DraftRows>::from_bytes(row.into_plaintext())?))
                            });
                    match draft {
                        Some((key, row)) => {
                            slots.borrow_mut().insert(key.clone(), slot);
                            drafts.push((key, row));
                        }
                        None => store.delete_draft(&slot),
                    }
                }
                shelf.load(user, drafts);
            });
        });
    }
}

/// The time of a message as the reader reads it: hours and minutes, in the
/// browser's language and time zone (`MURMURE-418`). Built once per page.
pub struct LocalTime(js_sys::Function);

impl LocalTime {
    pub fn new() -> Self {
        let options = js_sys::Object::new();
        for key in ["hour", "minute"] {
            let _ = js_sys::Reflect::set(&options, &key.into(), &"2-digit".into());
        }
        let format = js_sys::Intl::DateTimeFormat::new(&js_sys::Array::new(), &options);
        Self(format.format())
    }

    /// `ts`, written for the reader.
    pub fn format(&self, ts: Instant<Authored>) -> String {
        let date = js_sys::Date::new(&JsValue::from_f64(ts.get() as f64));
        self.0
            .call1(&JsValue::NULL, &date)
            .ok()
            .and_then(|written| written.as_string())
            .unwrap_or_default()
    }
}

/// The day of an instant in the reader's zone: its local midnight, and its
/// date as the reader's language writes it (`MURMURE-749`).
pub struct LocalDay(js_sys::Function);

impl LocalDay {
    pub fn new() -> Self {
        let options = js_sys::Object::new();
        for (key, value) in [("weekday", "long"), ("day", "numeric"), ("month", "long")] {
            let _ = js_sys::Reflect::set(&options, &key.into(), &value.into());
        }
        let format = js_sys::Intl::DateTimeFormat::new(&js_sys::Array::new(), &options);
        Self(format.format())
    }

    /// The day `ts` falls in, for the reader.
    pub fn day(&self, ts: Instant<Authored>) -> ambre_murmure::ui::paint::Day {
        let date = js_sys::Date::new(&JsValue::from_f64(ts.get() as f64));
        let written = self
            .0
            .call1(&JsValue::NULL, &date)
            .ok()
            .and_then(|written| written.as_string())
            .unwrap_or_default();
        // The local midnight, a whole count of milliseconds.
        date.set_minutes(0);
        date.set_seconds(0);
        date.set_milliseconds(0);
        let midnight = date.set_hours(0);
        ambre_murmure::ui::paint::Day {
            start: Instant::<Authored>::new(midnight.max(0.0) as u64),
            written,
        }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "murmure_tests.rs"]
mod tests;
