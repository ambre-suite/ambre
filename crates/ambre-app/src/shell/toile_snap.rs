// ambre-app/src/shell/toile_snap.rs
// ============================================================================
// The snap of a Toile user follows the account (`TOILE-UI-434`,
// `SETTINGS-069`). The board view owns the live value; this hands it the
// value the account keeps and sends each press of the toggle to the account.
// ============================================================================

use ambre_client_core::{SettingChange, SettingValue, SettingWord, SnapToGrid, UserSettings};
use ambre_core::{StaticKey, StorageKeys};
use ambre_toile::ui::grid::BoardLook;
use leptos::prelude::*;

/// The snap this device used last, read at boot before the settings of the
/// account answer.
const SNAP_KEY: StaticKey<StorageKeys> = StaticKey::new("ambre.toile.snap");

/// Bind the snap of this user to the account. Called once per Toile page,
/// inside the reactive owner of the shell.
///
/// The device's own word goes to the view at once, so a board boots with the
/// snap it used last. Once the account answers, its choice wins. The view
/// adopts each value through `BoardLook::kept`. A press of the toggle
/// reaches the account through `outbox`, and a value that came from the
/// account is never written back.
pub(crate) fn bind_snap(
    board: RwSignal<BoardLook>,
    account: RwSignal<Option<UserSettings>>,
    outbox: crate::outbox::ShellOutbox,
) {
    let kept = crate::platform::stored_word(SNAP_KEY)
        .and_then(|word| SnapToGrid::from_word(&SettingWord::new(word)))
        .unwrap_or_default();
    board.update(|look| look.kept = Some(kept));
    // What the account holds, as the snap last applied it.
    // Before the account answers, the word of the device counts as held, so a
    // change made meanwhile leaves too (`SETTINGS-080`).
    let applied = StoredValue::new(kept);
    Effect::new(move |_| {
        let Some(settings) = account.get() else {
            return;
        };
        applied.set_value(settings.toile_snap);
        board.update(|look| look.kept = Some(settings.toile_snap));
    });
    // The snap the view uses, `None` while a kept value waits for it. Until
    // the view adopts the kept value, the look holds the old one. That old
    // value goes neither to the device nor to the account.
    let used = Memo::new(move |_| board.with(|look| look.kept.is_none().then_some(look.snap)));
    let outbox = StoredValue::new_local(outbox);
    Effect::new(move |_| {
        let Some(now) = used.get() else {
            return;
        };
        crate::platform::keep_setting_word(SNAP_KEY, &now.to_word());
        if now == applied.get_value() {
            return;
        }
        applied.set_value(now);
        outbox.with_value(|outbox| {
            outbox.send(ambre_logic::app::LogicCommand::ChangeSetting {
                change: SettingChange::ToileSnap(now),
            });
        });
    });
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "toile_snap_tests.rs"]
mod tests;
