use super::inviter_entries::{Listed, Room};
use super::*;
use ambre_client_core::{PanelFold, PanelSide, PersonalDictionary, SpellWord, ThemeChoice};
use ambre_core::Validated;

/// `SETTINGS-059`: a setting changed twice keeps the later change, at the
/// place of its last change. The queue holds one entry per setting of
/// the catalogue, however many changes it takes.
#[test]
fn held_changes_keep_one_entry_per_setting_in_the_order_of_the_last() {
    use ambre_client_core::{
        DocumentLocale, NumberConvention, PanelApplication, RulerShown, SidebarFold, SnapToGrid,
    };
    let mut held = HeldChanges::default();
    held.push(SettingChange::Theme(ThemeChoice::Dark));
    held.push(SettingChange::PanelSide(PanelSide::Left));
    held.push(SettingChange::Theme(ThemeChoice::Light));
    assert_eq!(
        held.iter().cloned().collect::<Vec<_>>(),
        vec![
            SettingChange::PanelSide(PanelSide::Left),
            SettingChange::Theme(ThemeChoice::Light),
        ]
    );

    let french = DocumentLocale::parse("fr").expect("a tag");
    let every = [
        SettingChange::Theme(ThemeChoice::Dark),
        SettingChange::PanelSide(PanelSide::Right),
        SettingChange::PanelFold(PanelApplication::Prose, PanelFold::Folded),
        SettingChange::PanelFold(PanelApplication::Trame, PanelFold::Folded),
        SettingChange::PanelFold(PanelApplication::Toile, PanelFold::Folded),
        SettingChange::SidebarFold(SidebarFold::default()),
        SettingChange::InterfaceLanguage(french.clone()),
        SettingChange::ReaderLocale(french),
        SettingChange::NumberConvention(NumberConvention::default()),
        SettingChange::ProseRuler(RulerShown::Shown),
        SettingChange::ToileSnap(SnapToGrid::On),
        SettingChange::ProseMarks(ambre_client_core::FormattingMarks::Shown),
        SettingChange::ProsePunctuation(ambre_client_core::TypedPunctuation::AsTyped),
        SettingChange::ProseSigns(sixteen_signs()),
        SettingChange::AccountEnd(ambre_client_core::AccountEnd::Begun),
    ];
    for _ in 0..50 {
        for change in &every {
            held.push(change.clone());
        }
    }
    assert_eq!(held.iter().count(), every.len(), "one entry per setting");
    assert_eq!(held.take().collect::<Vec<_>>(), every.to_vec());
    assert!(held.is_empty());
}

/// The longest list of signs, each of four bytes.
fn sixteen_signs() -> ambre_client_core::LastSigns {
    ('\u{1f600}'..='\u{1f60f}')
        .filter_map(ambre_client_core::Sign::new)
        .collect()
}

/// Two devices that share the settings once, as the relay serves them.
fn two_devices() -> (SettingsDoc, SettingsDoc) {
    let mut laptop = SettingsDoc::create().with_peer(1);
    let mut phone = SettingsDoc::opened().with_peer(2);
    let first = laptop.flush().expect("the marker leaves");
    phone.import(&first).expect("the phone imports it");
    (laptop, phone)
}

/// Hands every pending write of `from` to `to`.
fn sync(from: &mut SettingsDoc, to: &mut SettingsDoc) {
    if let Some(delta) = from.flush() {
        to.import(&delta).expect("a delta imports");
    }
}

/// `SETTINGS-012`: a change reaches the other device as a delta.
#[test]
fn a_change_reaches_the_other_device_as_one_delta() {
    let (mut laptop, mut phone) = two_devices();
    laptop
        .write(catalogue::PANEL_SIDE, &PanelSide::Left)
        .expect("a write");
    sync(&mut laptop, &mut phone);
    assert_eq!(phone.read(catalogue::PANEL_SIDE), PanelSide::Left);
}

/// `SETTINGS-069`: the snap of Toile, turned on on one device, reads on on
/// the other, and the settings the view reads carry it.
#[test]
fn the_snap_of_toile_follows_the_account_to_another_device() {
    use ambre_client_core::SnapToGrid;
    let (mut laptop, mut phone) = two_devices();
    assert_eq!(phone.settings().toile_snap, SnapToGrid::Off);
    laptop
        .apply(&SettingChange::ToileSnap(SnapToGrid::On))
        .expect("a write");
    sync(&mut laptop, &mut phone);
    assert_eq!(phone.settings().toile_snap, SnapToGrid::On);
}

/// `SETTINGS-016`, `SETTINGS-004`: two devices that change one setting
/// apart converge on one value, and two settings never race.
#[test]
fn two_devices_converge_after_writing_apart() {
    let (mut laptop, mut phone) = two_devices();
    laptop
        .write(catalogue::THEME, &ThemeChoice::Dark)
        .expect("a write");
    phone
        .write(catalogue::THEME, &ThemeChoice::Light)
        .expect("a write");
    phone
        .write(catalogue::PANEL_FOLD_TRAME, &PanelFold::Folded)
        .expect("a write");
    let from_laptop = laptop.flush().expect("a delta");
    let from_phone = phone.flush().expect("a delta");
    laptop.import(&from_phone).expect("imports");
    phone.import(&from_laptop).expect("imports");
    assert_eq!(laptop.read(catalogue::THEME), phone.read(catalogue::THEME));
    assert_eq!(laptop.read(catalogue::PANEL_FOLD_TRAME), PanelFold::Folded);
    assert_eq!(laptop.read(catalogue::PANEL_FOLD_PROSE), PanelFold::Open);
}

/// `SETTINGS-036`: writes between two flushes leave as one delta, and a
/// flush with nothing new sends nothing.
#[test]
fn a_burst_of_writes_leaves_as_one_delta() {
    let (mut laptop, mut phone) = two_devices();
    for fold in [PanelFold::Folded, PanelFold::Open, PanelFold::Folded] {
        laptop
            .write(catalogue::PANEL_FOLD_PROSE, &fold)
            .expect("a write");
    }
    let delta = laptop.flush().expect("one delta");
    assert!(laptop.flush().is_none(), "nothing more waits");
    phone.import(&delta).expect("imports");
    assert_eq!(phone.read(catalogue::PANEL_FOLD_PROSE), PanelFold::Folded);
}

/// `SETTINGS-013`: a write touches its own section alone.
#[test]
fn a_write_changes_no_other_section() {
    let mut settings = SettingsDoc::create();
    settings.write_raw(SettingsSection::Murmure, "layout", "compact");
    settings
        .write(catalogue::THEME, &ThemeChoice::Dark)
        .expect("a write");
    assert!(settings.holds(SettingsSection::Murmure, "layout"));
    assert!(!settings.holds(SettingsSection::Locale, "theme"));
    assert!(settings.holds(SettingsSection::Shell, "theme"));
}

/// `SETTINGS-021`, `SETTINGS-038`: a later release's word reads as the
/// default, and a write of another setting keeps it stored.
#[test]
fn an_unknown_setting_survives_an_older_client() {
    let (mut later, mut older) = two_devices();
    later.write_raw(SettingsSection::Shell, "theme", "high-contrast");
    later.write_raw(SettingsSection::Shell, "panel.width.rule", "fraction");
    sync(&mut later, &mut older);
    assert_eq!(older.read(catalogue::THEME), ThemeChoice::System);
    older
        .write(catalogue::PANEL_SIDE, &PanelSide::Left)
        .expect("a write");
    sync(&mut older, &mut later);
    assert!(later.holds(SettingsSection::Shell, "panel.width.rule"));
    assert_eq!(
        later.read(catalogue::PANEL_SIDE),
        PanelSide::Left,
        "the older client's write lands"
    );
    let raw = later
        .doc
        .get_map("shell")
        .get("theme")
        .and_then(|value| value.into_value().ok());
    assert_eq!(raw, Some(LoroValue::String("high-contrast".into())));
}

/// `SETTINGS-030`: a document with content and no marker
/// is refused, reads as the defaults and takes no write.
#[test]
fn a_document_with_no_settings_marker_takes_no_write() {
    let other = LoroDoc::new();
    assert!(other.get_text("body").insert(0, "a novel").is_ok());
    other.commit();
    let bytes = other.export(ExportMode::all_updates()).expect("an export");
    let mut settings = SettingsDoc::opened();
    assert_eq!(settings.kind(), SettingsKind::Empty);
    settings
        .import(&Payload::new(bytes))
        .expect("the bytes import");
    assert_eq!(settings.kind(), SettingsKind::Foreign);
    assert_eq!(
        settings.write(catalogue::THEME, &ThemeChoice::Dark),
        Err(SettingsRefusal::Foreign)
    );
    assert!(settings.flush().is_none(), "nothing is written into it");
    assert_eq!(settings.read(catalogue::THEME), ThemeChoice::System);
}

/// `SETTINGS-018`: a created document carries its marker in its first
/// delta.
#[test]
fn a_created_document_names_its_kind_in_its_first_delta() {
    let mut created = SettingsDoc::create();
    assert_eq!(created.kind(), SettingsKind::Settings);
    let first = created.flush().expect("the first delta");
    let mut opened = SettingsDoc::opened();
    opened.import(&first).expect("imports");
    assert_eq!(opened.kind(), SettingsKind::Settings);
}

/// The boot hint mirrors the two settings it carries.
#[test]
fn the_boot_hint_mirrors_the_theme_and_the_language() {
    let mut settings = SettingsDoc::create();
    settings
        .write(catalogue::THEME, &ThemeChoice::Dark)
        .expect("a write");
    let french = ambre_client_core::DocumentLocale::parse("fr").expect("a tag");
    settings
        .write(catalogue::INTERFACE_LANGUAGE, &french)
        .expect("a write");
    let hint = settings.boot_hint();
    assert_eq!(hint.theme, ThemeChoice::Dark);
    assert_eq!(hint.interface_language, french);
}

/// `SETTINGS-006`: every setting of the catalogue at its longest word
/// holds the document far under its row of `ambre-spec-budgets.md`
/// section 6, 256 KB.
#[test]
fn the_whole_catalogue_stays_within_its_byte_budget() {
    const BUDGET: usize = 256 * 1024;
    let mut settings = SettingsDoc::create();
    let longest = ambre_client_core::DocumentLocale::parse("zh-Hant-TW-x-private1").expect("a tag");
    for change in [
        SettingChange::Theme(ThemeChoice::System),
        SettingChange::PanelSide(PanelSide::Right),
        SettingChange::PanelFold(
            ambre_client_core::PanelApplication::Prose,
            PanelFold::Folded,
        ),
        SettingChange::PanelFold(
            ambre_client_core::PanelApplication::Trame,
            PanelFold::Folded,
        ),
        SettingChange::PanelFold(
            ambre_client_core::PanelApplication::Toile,
            PanelFold::Folded,
        ),
        SettingChange::InterfaceLanguage(longest.clone()),
        SettingChange::ReaderLocale(longest),
        SettingChange::NumberConvention(ambre_client_core::NumberConvention::TypeMine),
        SettingChange::ProseRuler(ambre_client_core::RulerShown::Hidden),
        SettingChange::ToileSnap(ambre_client_core::SnapToGrid::Off),
        SettingChange::ProseMarks(ambre_client_core::FormattingMarks::Hidden),
        SettingChange::ProsePunctuation(ambre_client_core::TypedPunctuation::Typographic),
        SettingChange::ProseSigns(sixteen_signs()),
        SettingChange::AccountEnd(ambre_client_core::AccountEnd::Kept),
        SettingChange::SidebarFold(ambre_client_core::SidebarFold::Folded),
    ] {
        settings.apply(&change).expect("a write");
    }
    let delta = settings.flush().expect("a delta");
    assert!(
        delta.as_bytes().len() < BUDGET / 100,
        "{} bytes",
        delta.as_bytes().len()
    );
}

/// An import is never sent back.
#[test]
fn an_imported_delta_is_never_sent_back() {
    let (_, mut phone) = two_devices();
    assert!(phone.flush().is_none());
}

fn spell(text: &str) -> Validated<SpellWord> {
    Validated::<SpellWord>::parse(text).expect("a word")
}

/// `SETTINGS-071`: each word is an entry of its own, so two devices that
/// add two words apart keep both. A word removed on one device and kept on
/// the other converges on one state on both.
#[test]
fn two_devices_that_add_two_words_apart_keep_both() {
    let (mut laptop, mut phone) = two_devices();
    laptop
        .apply(&SettingChange::DictionaryAdd(spell("Ambre")))
        .expect("a write");
    phone
        .apply(&SettingChange::DictionaryAdd(spell("Trame")))
        .expect("a write");
    let from_laptop = laptop.flush().expect("a delta");
    let from_phone = phone.flush().expect("a delta");
    laptop.import(&from_phone).expect("imports");
    phone.import(&from_laptop).expect("imports");
    let both: PersonalDictionary = [spell("Ambre"), spell("Trame")].into_iter().collect();
    assert_eq!(laptop.dictionary(), both);
    assert_eq!(phone.dictionary(), both);
    assert_eq!(laptop.settings().dictionary, both);

    laptop
        .apply(&SettingChange::DictionaryRemove(spell("Ambre")))
        .expect("a write");
    phone
        .apply(&SettingChange::DictionaryAdd(spell("Toile")))
        .expect("a write");
    let from_laptop = laptop.flush().expect("a delta");
    let from_phone = phone.flush().expect("a delta");
    laptop.import(&from_phone).expect("imports");
    phone.import(&from_laptop).expect("imports");
    let after: PersonalDictionary = [spell("Toile"), spell("Trame")].into_iter().collect();
    assert_eq!(laptop.dictionary(), after, "a removal travels as well");
    assert_eq!(phone.dictionary(), after);
    // The dictionary sits in the Prose section beside the ruler, and moves it not.
    assert_eq!(
        laptop.read(catalogue::PROSE_RULER),
        ambre_client_core::RulerShown::Hidden
    );
}

/// `SETTINGS-072`: a full dictionary of the longest words
/// stays within the byte budget, and an add past the cap writes nothing.
#[test]
fn a_full_personal_dictionary_stays_within_the_byte_budget() {
    const BUDGET: usize = 256 * 1024;
    let mut settings = SettingsDoc::create();
    let cap = ambre_client_core::MAX_DICTIONARY_WORDS.get();
    for at in 0..cap {
        let word = format!("{at:04}{}", "x".repeat(60));
        settings
            .apply(&SettingChange::DictionaryAdd(spell(&word)))
            .expect("a write");
    }
    let delta = settings.flush().expect("a delta");
    settings
        .apply(&SettingChange::DictionaryAdd(spell("past-the-cap")))
        .expect("a refusal writes nothing");
    assert!(settings.flush().is_none(), "nothing past the cap");
    assert_eq!(settings.dictionary().len().get(), cap);
    let snapshot = settings.snapshot().expect("a snapshot");
    assert!(
        delta.as_bytes().len() < BUDGET && snapshot.as_bytes().len() < BUDGET,
        "{} and {} bytes",
        delta.as_bytes().len(),
        snapshot.as_bytes().len()
    );
}

/// `SETTINGS-071`: one held entry per word, whatever the gesture.
#[test]
fn held_changes_keep_one_entry_per_word() {
    let mut held = HeldChanges::default();
    held.push(SettingChange::DictionaryAdd(spell("ambre")));
    held.push(SettingChange::DictionaryAdd(spell("trame")));
    held.push(SettingChange::DictionaryRemove(spell("ambre")));
    assert_eq!(
        held.take().collect::<Vec<_>>(),
        vec![
            SettingChange::DictionaryAdd(spell("trame")),
            SettingChange::DictionaryRemove(spell("ambre")),
        ]
    );
}
/// `SETTINGS-068`: two devices that mute or hide two channels
/// apart both keep each choice, since each channel is its own entry. One
/// channel changed on both converges on one value.
#[test]
fn two_devices_that_mute_and_hide_two_channels_apart_keep_both() {
    use ambre_client_core::{ChannelVisibility, Muting, NotifyLevel};
    let (busy, old, shared) = (
        Id::<Channel>::mint(),
        Id::<Channel>::mint(),
        Id::<Channel>::mint(),
    );
    let (mut laptop, mut phone) = two_devices();
    laptop
        .apply(&SettingChange::ChannelLevel(busy, NotifyLevel::Mentions))
        .expect("a mute");
    phone
        .apply(&SettingChange::ChannelVisibility(
            old,
            ChannelVisibility::Hidden,
        ))
        .expect("a hide");
    laptop
        .apply(&SettingChange::ChannelLevel(shared, NotifyLevel::Mentions))
        .expect("a mute");
    phone
        .apply(&SettingChange::ChannelLevel(shared, NotifyLevel::All))
        .expect("an unmute");
    sync(&mut laptop, &mut phone);
    sync(&mut phone, &mut laptop);
    let (on_laptop, on_phone) = (laptop.channel_prefs(), phone.channel_prefs());
    assert_eq!(on_laptop, on_phone);
    assert_eq!(on_laptop.muting(busy), Muting::Muted);
    assert_eq!(on_laptop.level(busy), Some(NotifyLevel::Mentions));
    assert_eq!(on_laptop.visibility(old), ChannelVisibility::Hidden);
    assert_eq!(on_laptop.level(old), None, "a hide sets no level");
    assert_eq!(on_laptop.visibility(busy), ChannelVisibility::Shown);
    assert!(on_laptop.level(shared).is_some(), "one value wins");
    assert_eq!(laptop.settings().murmure_channels, on_laptop);
}

/// `SETTINGS-038`, `SETTINGS-021`: a channel entry of a word this release
/// does not know reads as unset, and a channel write keeps it.
#[test]
fn an_unknown_channel_word_reads_as_unset_and_survives() {
    let channel = Id::<Channel>::mint();
    let level = ambre_client_core::channel_settings::catalogue::CHANNEL_LEVEL;
    let mut settings = SettingsDoc::create();
    settings.write_raw(
        SettingsSection::Murmure,
        level.key(channel).as_str(),
        "loud",
    );
    assert_eq!(settings.channel_prefs().level(channel), None);
    let other = Id::<Channel>::mint();
    settings
        .apply(&SettingChange::ChannelLevel(
            other,
            ambre_client_core::NotifyLevel::Mentions,
        ))
        .expect("a write");
    assert!(settings.holds(SettingsSection::Murmure, level.key(channel).as_str()));
}

/// `SETTINGS-059`: a channel changed twice holds one entry, and two channels
/// hold two.
#[test]
fn held_changes_keep_one_entry_per_channel_and_kind() {
    use ambre_client_core::{ChannelVisibility, NotifyLevel};
    let (one, two) = (Id::<Channel>::mint(), Id::<Channel>::mint());
    let mut held = HeldChanges::default();
    held.push(SettingChange::ChannelLevel(one, NotifyLevel::Mentions));
    held.push(SettingChange::ChannelLevel(two, NotifyLevel::Mentions));
    held.push(SettingChange::ChannelVisibility(
        one,
        ChannelVisibility::Hidden,
    ));
    held.push(SettingChange::ChannelLevel(one, NotifyLevel::All));
    assert_eq!(
        held.take().collect::<Vec<_>>(),
        vec![
            SettingChange::ChannelLevel(two, NotifyLevel::Mentions),
            SettingChange::ChannelVisibility(one, ChannelVisibility::Hidden),
            SettingChange::ChannelLevel(one, NotifyLevel::All),
        ]
    );
}

/// `SETTINGS-006`: a user who mutes and hides a thousand channels keeps the
/// settings document within its byte budget.
#[test]
fn a_thousand_muted_and_hidden_channels_stay_within_the_byte_budget() {
    use ambre_client_core::{ChannelVisibility, NotifyLevel};
    const BUDGET: usize = 256 * 1024;
    let mut settings = SettingsDoc::create();
    for _ in 0..1000 {
        let channel = Id::<Channel>::mint();
        settings
            .apply(&SettingChange::ChannelLevel(channel, NotifyLevel::Mentions))
            .expect("a mute");
        settings
            .apply(&SettingChange::ChannelVisibility(
                channel,
                ChannelVisibility::Hidden,
            ))
            .expect("a hide");
    }
    let snapshot = settings.snapshot().expect("a snapshot");
    assert!(
        snapshot.as_bytes().len() < BUDGET,
        "{} bytes",
        snapshot.as_bytes().len()
    );
}

/// `SYNC-426`, `SETTINGS-006`: an account keeps its share of inviter pins and
/// takes no more, and the settings document stays within its byte budget.
#[test]
fn a_full_share_of_inviter_pins_stays_within_the_byte_budget() {
    use ambre_client_core::inviter_pins::MAX_ACCOUNT_INVITERS;
    const BUDGET: usize = 256 * 1024;
    let mut session = SettingsSession::new(Id::<Document>::mint());
    session.doc = SettingsDoc::create();
    session.replay = Step::Done;
    session.identity = Identity::Known(PeerId::new(7));
    let share = MAX_ACCOUNT_INVITERS.get() as usize;
    let mut proved = (0..=share)
        .map(|at| {
            let mut bytes = [0; 32];
            scatter(at, &mut bytes);
            (Id::<Document>::mint(), FixedBytes::from_array(bytes))
        })
        .collect();
    assert!(session.keep_inviters(&mut proved, Room::Fill, None));
    assert_eq!(session.doc.inviters().len(), share);
    let snapshot = session.doc.snapshot().expect("a snapshot");
    assert!(
        snapshot.as_bytes().len() < BUDGET / 2,
        "{} bytes",
        snapshot.as_bytes().len()
    );
}

/// `SYNC-426`: with its share of pins, the settings document takes a new one
/// in the place of the document written longest ago. Before a listing says
/// which, the new pin waits. A pin that asks for a free place alone drops.
#[test]
fn a_pin_past_the_share_takes_the_place_of_the_oldest_document() {
    let mut session = SettingsSession::new(Id::<Document>::mint());
    session.doc = SettingsDoc::create();
    session.replay = Step::Done;
    session.identity = Identity::Known(PeerId::new(7));
    use ambre_client_core::inviter_pins::MAX_ACCOUNT_INVITERS;
    use std::collections::HashMap;
    let share = MAX_ACCOUNT_INVITERS.get();
    let pin = FixedBytes::from_array([1; 32]);
    let ids: Vec<_> = (0..share).map(|_| Id::<Document>::mint()).collect();
    let mut full = ids.iter().map(|id| (*id, pin)).collect();
    assert!(session.keep_inviters(&mut full, Room::Wait, None));
    // The one in the middle is the oldest, so no order of the entries finds it.
    let oldest = ids[250];
    let listed = ids
        .iter()
        .map(|id| {
            let at = if *id == oldest { 1 } else { 2 };
            let listed = Listed {
                doc_type: ambre_bus::DocType::Prose,
                updated_at: Some(Instant::new(at)),
            };
            (*id, listed)
        })
        .collect();
    let new = Id::<Document>::mint();
    let one = || HashMap::from([(new, pin)]);

    let mut proved = one();
    assert!(!session.keep_inviters(&mut proved, Room::Fill, None));
    assert!(proved.is_empty(), "dropped");
    let mut proved = one();
    assert!(!session.keep_inviters(&mut proved, Room::Wait, None));
    assert_eq!(proved, one(), "it waits");
    assert!(session.keep_inviters(&mut proved, Room::Make(&listed), None));
    let held = session.doc.inviters();
    assert_eq!(held.len(), ids.len());
    assert!(held.contains_key(&new) && !held.contains_key(&oldest));
}

/// Bytes that do not compress, one run per `at`.
fn scatter(at: usize, out: &mut [u8; 32]) {
    let mut word = at as u64 ^ 0x9E37_79B9_7F4A_7C15;
    for byte in out {
        word = word
            .wrapping_mul(0x5851_F42D_4C95_7F2D)
            .wrapping_add(0x1405_7B7E_F767_814F);
        *byte = (word >> 33) as u8;
    }
}
