//! The core types that the client alone uses, apart from `ambre-core`, which
//! the relay, the wire and the SFU link too (`ARCH-117`).
//!
//! - [`cover`]: what the floating surfaces of the shell cover of the canvas,
//!   which a fit keeps clear of (`ambre-spec-shell.md` section 2)
//! - [`docfile`]: the `.ambre` container in its two lineages -- plaintext and
//!   passphrase-sealed -- shared by every application
//!   (`ambre-spec-docfile.md`)
//! - [`export_file`]: the name and the bytes of a file an import reads or an
//!   export writes
//! - [`locale`]: the document locale, the reader locale and the forms each one
//!   formats numbers and dates in (`ambre-spec-locale.md`)
//!
//! The markers of the container that `ambre-core` itself names stay there:
//! the version space, the salt role and the digest role
//! (`ambre_core::container`).

#![forbid(unsafe_code)]

pub mod cover;
pub mod docfile;
/// The name and the bytes of a file an import reads or an export writes.
pub mod export_file;
/// Why a sign-in, an open or a worker failed, as typed values.
pub mod failure;
/// The interop vocabulary every application shares: the formats, the outcomes,
/// the reports and the answers of an import or an export.
pub mod interop;
pub mod invite_link;
pub mod locale;
/// The typed catalogue of the user settings, and the boot hint.
pub mod settings;

pub use docfile::{
    AMBRE_MAGIC, AMBRE_SEALED_VERSION, AMBRE_VERSION, AmbreHeader, ContainerFile, ContainerKind,
    DocFileError, HEADER_LEN, SEAL_NONCE_LEN, SEALED_AAD_LEN, SEALED_HEADER_LEN, SealedAmbre,
    classify, into_lineage, migrate_ambre, parse_sealed_header, read_ambre_plaintext,
    read_ambre_plaintext_as, sealed_aad, write_ambre_plaintext, write_ambre_sealed,
};
pub use export_file::{ExportExtension, ExportFilename, ExportFilenameError, FileBytes};
pub use locale::{
    CalendarNames, DateAmbiguity, DateOrder, DocumentLocale, EURO, Grouping, LocaleError,
    MeasureSystem, MonthDay, NumberConvention, NumberForms, ReaderLocale, TypedDate, resolve,
};
pub use settings::{
    BootHint, BootHintText, PanelApplication, PanelFold, PanelSide, RulerShown, Setting,
    SettingChange, SettingEntry, SettingValue, SettingWord, SettingsSection, SidebarFold,
    ThemeChoice, UserSettings,
};
