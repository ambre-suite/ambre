//! The core types that the client alone uses, apart from `ambre-core`, which
//! the relay, the wire and the SFU link too (`ARCH-117`).
//!
//! The markers of the container that `ambre-core` itself names stay there:
//! the version space, the salt role and the digest role
//! (`ambre_core::container`).

#![forbid(unsafe_code)]

/// The number a cell holds and a chart draws.
pub mod cell_float;
/// The settings of the user that each name one channel: its level and its visibility.
pub mod channel_settings;
/// The files a copy of pictures still owes, and the bound they share.
pub mod copied_files;
/// What the floating surfaces of the shell cover of the canvas, which a fit keeps clear of.
pub mod cover;
/// The decimal a reader sees in a binary number, and the one way to round it.
pub mod decimal;
/// The word a spell check reads, and the personal dictionary of a reader.
pub mod dictionary;
/// The `.ambre` container in its plaintext and passphrase-sealed lineages.
pub mod docfile;
/// The name and the bytes of a file an import reads or an export writes.
pub mod export_file;
/// Why a sign-in, an open or a worker failed, as typed values.
pub mod failure;
/// The interop vocabulary of an import or an export that every application shares.
pub mod interop;
/// The codec of the fragment of an invite link.
pub mod invite_link;
/// The inviter pins the settings document carries to every device of the account.
pub mod inviter_pins;
/// The document locale, the reader locale and the forms each one formats.
pub mod locale;
/// The pattern language a number is shown through, in a cell and on the axis of a chart.
pub mod number_pattern;
/// The typed catalogue of the user settings, and the boot hint.
pub mod settings;
/// A special character a user inserts, and the last ones they used.
pub mod signs;

pub use cell_float::CellFloat;
pub use channel_settings::{
    ChannelPrefs, ChannelSetting, ChannelSettingKey, ChannelValue, ChannelVisibility, Muting,
    NotifyLevel,
};
pub use copied_files::{COPIED_FILES_MAX, OwedFiles, TakenFile};
pub use decimal::{Decimal, DecimalPlace, Dropped};
pub use dictionary::{
    DictionaryEntry, DictionaryRefusal, MAX_DICTIONARY_WORDS, MAX_WORD_CHARS, NotAWord,
    PersonalDictionary, SpellWord, WordChars,
};
pub use docfile::{
    AMBRE_MAGIC, AMBRE_SEALED_VERSION, AMBRE_VERSION, AmbreHeader, ContainerFile, ContainerKind,
    DocFileError, HEADER_LEN, SEAL_NONCE_LEN, SEALED_AAD_LEN, SEALED_HEADER_LEN, SealedAmbre,
    classify, into_lineage, migrate_ambre, parse_sealed_header, read_ambre_plaintext,
    read_ambre_plaintext_as, sealed_aad, write_ambre_plaintext, write_ambre_sealed,
};
pub use export_file::{ExportExtension, ExportFilename, ExportFilenameError, FileBytes};
pub use locale::{
    CalendarNames, CurrencyCode, DateAmbiguity, DateOrder, DocumentLocale, EURO, Entry, Grouping,
    LocaleError, MeasureSystem, MonthDay, NotACurrencyCode, NumberConvention, NumberForms,
    ReaderLocale, TypedDate, currency_symbol_of, resolve,
};
pub use settings::{
    AccountEnd, BootHint, BootHintText, FormattingMarks, PanelApplication, PanelFold, PanelSide,
    RulerShown, Setting, SettingChange, SettingEntry, SettingValue, SettingWord, SettingsSection,
    SidebarFold, SnapToGrid, ThemeChoice, TypedPunctuation, UserSettings,
};
pub use signs::{LastSigns, NotASign, Sign};
