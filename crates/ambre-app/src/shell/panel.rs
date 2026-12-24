// ambre-app/src/shell/panel.rs
// The view state of the context panel, kept on this device
// (`ambre-spec-shell.md` section 5). The side is one setting for the three
// applications (`CHROME-194`), as the width is. The fold is one per
// application (`CHROME-195`, `CHROME-196`).
//
// A store the browser refuses reads as the defaults and keeps nothing, so a
// private window or a full quota still boots the panel.

use ambre_bus::DocType;
use ambre_chrome::{DockSide, Fold, PanelPrefs, PanelWidth};
use ambre_client_core::{
    PanelApplication, PanelFold, PanelSide, SettingChange, SidebarFold, UserSettings,
};
use ambre_core::{StaticKey, StorageKeys};
use leptos::prelude::*;

/// The side of the panel, shared by Prose, Trame and Toile.
const SIDE_KEY: StaticKey<StorageKeys> = StaticKey::new("ambre.panel.side");

/// The width of the open panel, shared as the side is.
const WIDTH_KEY: StaticKey<StorageKeys> = StaticKey::new("ambre.panel.width");

/// The fold of the panel in one application.
fn fold_key(kind: DocType) -> StaticKey<StorageKeys> {
    match kind {
        DocType::Prose => StaticKey::new("ambre.panel.fold.prose"),
        DocType::Trame => StaticKey::new("ambre.panel.fold.trame"),
        DocType::Toile => StaticKey::new("ambre.panel.fold.toile"),
        DocType::Murmure => StaticKey::new("ambre.panel.fold.murmure"),
        // No route boots the settings document, so no panel reads this key.
        DocType::Settings => StaticKey::new("ambre.panel.fold.settings"),
    }
}

/// The word stored under `key` on this device, or `None`.
fn read(key: StaticKey<StorageKeys>) -> Option<String> {
    crate::platform::stored_word(key)
}

/// Keep `word` under `key` on this device. A refused write keeps nothing,
/// and the panel goes on with the value it shows.
fn keep(key: StaticKey<StorageKeys>, word: &str) {
    crate::platform::keep_word(key, word);
}

/// The prefs of the panel of `kind`, read from this device, each kept back
/// whenever it changes. Called once per page, inside the reactive owner of
/// the shell.
///
/// The side and the fold follow the account once its settings answer
/// (`SETTINGS-041`). Until then the device's own words hold them, so the panel
/// does not move at boot. A change the person makes, before or after that
/// answer, is written to the account through `outbox` (`SETTINGS-080`). A value that came from the account is never written back.
pub(crate) fn panel_prefs(
    kind: DocType,
    account: RwSignal<Option<UserSettings>>,
    outbox: crate::outbox::ShellOutbox,
) -> PanelPrefs {
    let prefs = PanelPrefs::new(
        DockSide::from_stored(read(SIDE_KEY).as_deref()),
        PanelWidth::from_stored(read(WIDTH_KEY).as_deref()),
        Fold::from_stored(read(fold_key(kind)).as_deref()),
    );
    let PanelPrefs { side, width, fold } = prefs;
    let application = application_of(kind);
    // What the account holds, as the panel last applied it.
    // Before the account answers, the word of the device counts as held, so a
    // change made meanwhile leaves too (`SETTINGS-080`).
    let applied = StoredValue::new((side.get_untracked(), fold.get_untracked()));
    Effect::new(move |_| {
        let Some(settings) = account.get() else {
            return;
        };
        let held = (
            dock_side(settings.panel_side),
            application.map_or(fold.get_untracked(), |app| {
                panel_fold(settings.panel_fold(app))
            }),
        );
        applied.set_value(held);
        side.set(held.0);
        fold.set(held.1);
    });
    let outbox = StoredValue::new_local(outbox);
    Effect::new(move |_| {
        let now = (side.get(), fold.get());
        keep(SIDE_KEY, now.0.as_str());
        keep(fold_key(kind), now.1.as_str());
        let held = applied.get_value();
        let mut changes = Vec::new();
        if now.0 != held.0 {
            changes.push(SettingChange::PanelSide(panel_side(now.0)));
        }
        if let Some(app) = application
            && now.1 != held.1
        {
            changes.push(SettingChange::PanelFold(app, panel_fold_of(now.1)));
        }
        applied.set_value(now);
        outbox.with_value(|outbox| {
            for change in changes {
                outbox.send(ambre_logic::app::LogicCommand::ChangeSetting { change });
            }
        });
    });
    Effect::new(move |_| keep(WIDTH_KEY, &width.get().to_stored()));
    prefs
}

/// The fold of the Murmure sidebar, as the account keeps it (the Murmure layout spec). It opens
/// until the account answers, then follows it on every device. A press of the fold control
/// reaches the account through `outbox`, and a value of the account is never written back.
/// Called once per page, inside the reactive owner of the shell.
pub(crate) fn sidebar_fold(
    account: RwSignal<Option<UserSettings>>,
    outbox: crate::outbox::ShellOutbox,
) -> RwSignal<ambre_chrome::Openness> {
    let open = RwSignal::new(ambre_chrome::Openness::Open);
    // What the account holds, as the sidebar last applied it.
    // Before the account answers, the open sidebar counts as held, so a
    // change made meanwhile leaves too (`SETTINGS-080`).
    let applied = StoredValue::new(open.get_untracked());
    Effect::new(move |_| {
        let Some(settings) = account.get() else {
            return;
        };
        let held = sidebar_openness(settings.sidebar_fold);
        applied.set_value(held);
        open.set(held);
    });
    let outbox = StoredValue::new_local(outbox);
    Effect::new(move |_| {
        let now = open.get();
        if now == applied.get_value() {
            return;
        }
        applied.set_value(now);
        let change = SettingChange::SidebarFold(sidebar_fold_of(now));
        outbox.with_value(|outbox| {
            outbox.send(ambre_logic::app::LogicCommand::ChangeSetting { change });
        });
    });
    open
}

/// Carries one change the view asks of the account to the Logic thread
/// (`SETTINGS-012`): a mute, a hide or a show of a channel.
pub(crate) fn setting_sender(outbox: crate::outbox::ShellOutbox) -> Callback<SettingChange> {
    let outbox = StoredValue::new_local(outbox);
    Callback::new(move |change| {
        outbox.with_value(|outbox| {
            outbox.send(ambre_logic::app::LogicCommand::ChangeSetting { change });
        });
    })
}

/// Whether the sidebar shows its body for the fold the account holds.
const fn sidebar_openness(fold: SidebarFold) -> ambre_chrome::Openness {
    match fold {
        SidebarFold::Open => ambre_chrome::Openness::Open,
        SidebarFold::Folded => ambre_chrome::Openness::Closed,
    }
}

/// The fold the account holds for whether the sidebar shows its body.
const fn sidebar_fold_of(open: ambre_chrome::Openness) -> SidebarFold {
    match open {
        ambre_chrome::Openness::Open => SidebarFold::Open,
        ambre_chrome::Openness::Closed => SidebarFold::Folded,
    }
}

/// The application whose fold the account keeps, or `None` for a page that
/// lays out no context panel.
const fn application_of(kind: DocType) -> Option<PanelApplication> {
    match kind {
        DocType::Prose => Some(PanelApplication::Prose),
        DocType::Trame => Some(PanelApplication::Trame),
        DocType::Toile => Some(PanelApplication::Toile),
        DocType::Murmure | DocType::Settings => None,
    }
}

/// The side the panel docks to for the side the account holds.
const fn dock_side(side: PanelSide) -> DockSide {
    match side {
        PanelSide::Left => DockSide::Left,
        PanelSide::Right => DockSide::Right,
    }
}

/// The side the account holds for the side the panel docks to.
const fn panel_side(side: DockSide) -> PanelSide {
    match side {
        DockSide::Left => PanelSide::Left,
        DockSide::Right => PanelSide::Right,
    }
}

/// The fold the panel shows for the fold the account holds.
const fn panel_fold(fold: PanelFold) -> Fold {
    match fold {
        PanelFold::Open => Fold::Open,
        PanelFold::Folded => Fold::Rail,
    }
}

/// The fold the account holds for the fold the panel shows.
const fn panel_fold_of(fold: Fold) -> PanelFold {
    match fold {
        Fold::Open => PanelFold::Open,
        Fold::Rail => PanelFold::Folded,
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "panel_tests.rs"]
mod tests;
