//! A change laid over the settings read: what the view shows before the
//! settings document holds the change (`SETTINGS-063`).

use ambre_client_core::{SettingChange, UserSettings};

/// `settings` with `change` laid over.
pub(super) fn lay_over(settings: &mut UserSettings, change: &SettingChange) {
    match change {
        SettingChange::Theme(theme) => settings.theme = *theme,
        SettingChange::PanelSide(side) => settings.panel_side = *side,
        SettingChange::PanelFold(application, fold) => match application {
            ambre_client_core::PanelApplication::Prose => settings.panel_fold_prose = *fold,
            ambre_client_core::PanelApplication::Trame => settings.panel_fold_trame = *fold,
            ambre_client_core::PanelApplication::Toile => settings.panel_fold_toile = *fold,
        },
        SettingChange::SidebarFold(fold) => settings.sidebar_fold = *fold,
        SettingChange::InterfaceLanguage(language) => {
            settings.interface_language = language.clone();
        }
        SettingChange::ReaderLocale(locale) => settings.reader_locale = locale.clone(),
        SettingChange::NumberConvention(convention) => settings.number_convention = *convention,
        SettingChange::ProseRuler(ruler) => settings.prose_ruler = *ruler,
        SettingChange::ToileSnap(snap) => settings.toile_snap = *snap,
        SettingChange::DictionaryAdd(word) => {
            let _ = settings.dictionary.insert(word.clone());
        }
        SettingChange::DictionaryRemove(word) => settings.dictionary.remove(word),
        SettingChange::ChannelLevel(channel, level) => {
            settings.murmure_channels.set_level(*channel, *level);
        }
        SettingChange::ChannelVisibility(channel, visibility) => {
            settings
                .murmure_channels
                .set_visibility(*channel, *visibility);
        }
        SettingChange::ProseMarks(marks) => settings.prose_marks = *marks,
        SettingChange::ProsePunctuation(typed) => settings.prose_punctuation = *typed,
        SettingChange::ProseSigns(signs) => settings.prose_signs = *signs,
        SettingChange::AccountEnd(end) => settings.account_end = *end,
    }
}
