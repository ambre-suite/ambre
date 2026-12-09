// ambre-commands/src/lib.rs
// ============================================================================
// Shared command registry for the Ambre UI thread.
//
// Menus, toolbar buttons, keyboard shortcuts, context menus and the command
// palette are all *views* of one registry of `Command`s. This keeps the chrome
// tractable across 5 apps x ~200 commands (ambre-spec-commands.md).
//
// Layering: a `Command` here, named by an `ambre_core::StaticKey<Commands>`,
// is a UI *affordance*. It is distinct
// from the `AppCommand`/`LogicCommand` IPC payloads in `ambre-bus`: invoking a
// `Command` *produces* a `LogicCommand`. This crate never knows about IPC, the
// renderer, or Leptos -- it is the leaf of the UI-thread crate graph.
// ============================================================================

/// The words of a failure, in the interface language.
pub mod failure;
/// The words of an import or an export, in the interface language.
pub mod interop;
mod keybinding;
mod mode;
/// The options an export asks before it writes its file (`CHROME-303`).
pub mod options;

pub use keybinding::{
    FunctionKey, Key, KeyBinding, KeyChar, KeyState, ModifierFold, ModifierKeys, TwoStepChord,
};
pub use mode::{ClipboardWrite, PasteForm, SelectionMode};

use ambre_core::{Categories, Commands, Count, Icons, NarrowCount, Properties, StaticKey};

use std::collections::HashMap;
use std::hash::Hash;

/// The interface language a person reads the chrome in: one variant per
/// language that ships (`SETTINGS-024`, `SETTINGS-033`). English is the
/// default, the language of every label at its declaration.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Locale {
    #[default]
    En,
    Fr,
}

impl Locale {
    /// Every language that ships, in the order a picker lists them.
    pub const ALL: [Self; 2] = [Self::En, Self::Fr];
}

thread_local! {
    // The interface language the page shows. The UI thread alone draws
    // labels, so the cell is the thread's own. `ambre_chrome` wakes the
    // reactive views on a change (`SETTINGS-042`).
    static SHOWN: std::cell::Cell<Locale> = std::cell::Cell::new(Locale::default());
}

/// The interface language of the page, read with no reactive tracking.
#[must_use]
pub fn shown_locale() -> Locale {
    SHOWN.with(std::cell::Cell::get)
}

/// Make `locale` the interface language of the page. The caller wakes
/// what reads it.
pub fn show_locale(locale: Locale) {
    SHOWN.with(|shown| shown.set(locale));
}

/// The words of `words` in the interface language of the page, read once
/// where a view draws them. A view reads every word it shows through
/// [`tr!`], never as a literal of one language.
#[must_use]
pub fn shown(words: &TitleWords) -> &'static str {
    match shown_locale() {
        Locale::En => words.en,
        Locale::Fr => words.fr,
    }
}

/// The words of a label in English then in French, read in the interface
/// language of the page where the view draws them.
#[macro_export]
macro_rules! tr {
    ($en:literal, $fr:literal) => {
        $crate::shown(&$crate::words!($en, $fr))
    };
}

/// A sentence that names values, in English then in French: each language
/// keeps its own word order, and both name the same arguments.
#[macro_export]
macro_rules! trf {
    ($en:literal, $fr:literal $(, $arg:expr)* $(,)?) => {
        match $crate::shown_locale() {
            $crate::Locale::En => ::std::format!($en $(, $arg)*),
            $crate::Locale::Fr => ::std::format!($fr $(, $arg)*),
        }
    };
}

/// The words of a label in English then in French, as data: a constant
/// table holds them, and the view reads them through [`shown`].
#[macro_export]
macro_rules! words {
    ($en:literal, $fr:literal) => {
        $crate::TitleWords { en: $en, fr: $fr }
    };
}

/// The words of one label in every language that ships, as data. One
/// shared [`TitleWords::pick`] reads every label of the workspace: a
/// function per label cost Main about 50 bytes each (`ambre-spec-budgets.md`
/// section 5). Adding a language adds a field, so a table that forgets the
/// new language does not compile.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TitleWords {
    /// The English words, the language of the declaration.
    pub en: &'static str,
    /// The French words.
    pub fr: &'static str,
}

impl TitleWords {
    /// The title in `locale`, as a person reads it.
    #[must_use]
    pub fn pick(&self, locale: &Locale) -> ambre_core::Validated<CommandTitle> {
        ambre_core::Validated::new(match locale {
            Locale::En => self.en,
            Locale::Fr => self.fr,
        })
    }

    /// The same words as the description of a command (`CHROME-185`).
    #[must_use]
    pub fn describe(&self, locale: &Locale) -> ambre_core::Validated<CommandDescription> {
        ambre_core::Validated::new(match locale {
            Locale::En => self.en,
            Locale::Fr => self.fr,
        })
    }
}

/// The label of a command in one locale, which a person reads in a menu or
/// the palette. `Validated<CommandTitle>`: no rule bounds it.
pub enum CommandTitle {}

impl ambre_core::Free for CommandTitle {}

impl ambre_core::Displayed for CommandTitle {}

/// One line that says what a command does where its name is not enough,
/// which a person reads in the tooltip of its icon (`CHROME-185`).
/// `Validated<CommandDescription>`: no rule bounds it.
pub enum CommandDescription {}

impl ambre_core::Free for CommandDescription {}

impl ambre_core::Displayed for CommandDescription {}

/// The name of a home region, which a person reads beside a command in the
/// palette (`CHROME-157`). `Validated<RegionName>`: no rule bounds it.
pub enum RegionName {}

impl ambre_core::Free for RegionName {}

impl ambre_core::Displayed for RegionName {}

/// The one region a command lives in (`ambre-spec-shell.md` section 2,
/// `CHROME-148`). The six homes are the only variants. The context bar and
/// the palette reach commands but home none, so neither is a variant.
///
/// [`Command::home`] is a required field, so a description that names no
/// region does not compile:
///
/// ```compile_fail,E0063
/// use ambre_commands::{Command, TitleWords};
/// use ambre_core::{Categories, Commands, StaticKey};
/// const BOLD: Command = Command {
///     id: StaticKey::<Commands>::new("t.format.bold"),
///     title: TitleWords { en: "Bold", fr: "Gras" },
///     icon: None,
///     keybindings: &[],
///     category: StaticKey::<Categories>::new("format"),
///     description: None,
/// };
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Home {
    /// Shows the state of the document and never writes it (`CHROME-149`).
    StatusBar,
    /// The tools that act on the selection.
    ContextPanel,
    /// The tools that add a new element.
    CreationBar,
    /// The verbs on the thing under the pointer.
    ContextMenu,
    /// The whole document: the file, the history, the palette.
    AmbreMenu,
    /// The person: preferences and identity.
    AvatarMenu,
}

impl Home {
    /// The name a person reads for the region, in one locale.
    pub fn name(self, locale: &Locale) -> ambre_core::Validated<RegionName> {
        ambre_core::Validated::new(match (self, locale) {
            (Self::StatusBar, Locale::Fr) => "Barre d'\u{e9}tat",
            (Self::StatusBar, Locale::En) => "Status bar",
            (Self::ContextPanel, Locale::Fr) => "Panneau contextuel",
            (Self::ContextPanel, Locale::En) => "Context panel",
            (Self::CreationBar, Locale::Fr) => "Barre de cr\u{e9}ation",
            (Self::CreationBar, Locale::En) => "Creation bar",
            (Self::ContextMenu, Locale::Fr) => "Menu contextuel",
            (Self::ContextMenu, Locale::En) => "Context menu",
            (Self::AmbreMenu, Locale::Fr) => "Menu Ambre",
            (Self::AmbreMenu, Locale::En) => "Ambre menu",
            (Self::AvatarMenu, Locale::Fr) => "Menu de l'avatar",
            (Self::AvatarMenu, Locale::En) => "Avatar menu",
        })
    }

    /// The word that names the region to the stylesheet: the tag of a palette
    /// row reads its colour from it (`CHROME-282`).
    pub fn slug(self) -> &'static str {
        match self {
            Self::StatusBar => "status-bar",
            Self::ContextPanel => "context-panel",
            Self::CreationBar => "creation-bar",
            Self::ContextMenu => "context-menu",
            Self::AmbreMenu => "ambre-menu",
            Self::AvatarMenu => "avatar-menu",
        }
    }
}

/// One verb on the call of the page (the Murmure calls spec, section 3, the call controls).
/// Each icon of the call controls names one, and its command names the same one. A verb that
/// sets a state names the state it sets, so a palette entry on a state already set does nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallVerb {
    /// Start a call in this channel, or join the one that runs there.
    Start(ambre_core::id::Id<ambre_core::id::Channel>),
    /// Mute the microphone.
    Mute,
    /// Unmute the microphone.
    Unmute,
    /// Turn the camera on.
    CameraOn,
    /// Turn the camera off.
    CameraOff,
    /// Share the screen.
    ShareScreen,
    /// Stop the share of the screen.
    StopSharing,
    /// Widen the call to the whole channel region.
    Fill,
    /// Shrink the call back to a band.
    Shrink,
    /// Open or close the list of the participants.
    Participants,
    /// Open or close the panel of the devices.
    Devices,
    /// Show the page of the grid before.
    PreviousPage,
    /// Show the page of the grid after.
    NextPage,
    /// Show the channel of the call again.
    BackToCall,
    /// Leave the call.
    HangUp,
    /// Accept the call that rings.
    Accept,
    /// Decline the call that rings.
    Decline,
}

/// Static description of a command. Apps build `const` tables of these and
/// expose them through [`CommandSource`].
pub struct Command {
    pub id: StaticKey<Commands>,
    /// The label in every language that ships, read through
    /// [`TitleWords::pick`] in the interface language (`SETTINGS-033`).
    pub title: TitleWords,
    pub icon: Option<StaticKey<Icons>>,
    /// Every chord the command answers, the announced one first. A slice and
    /// not one chord, because a command may answer two. Redo takes
    /// Ctrl+Shift+Z and Ctrl+Y, and each clipboard intent takes a modern chord
    /// and a legacy one. Empty for a command no chord triggers.
    pub keybindings: &'static [KeyBinding],
    pub category: StaticKey<Categories>,
    /// The one region the command lives in (`CHROME-148`). A required field,
    /// so a command without a home does not compile.
    pub home: Home,
    /// One line the tooltip of the icon shows under the name, where the name
    /// is not enough (`CHROME-185`). Its words in every language, as the
    /// title, read through [`TitleWords::describe`]. `None` for a command its
    /// name describes.
    pub description: Option<TitleWords>,
    /// What else runs the command where no chord does: a two-step chord, or
    /// the word of an item of the Prose slash menu. A surface shows it where
    /// a chord sits (`UI-THREAD-076`, `UI-THREAD-078`).
    pub trigger: Trigger,
}

impl Command {
    /// The chord a surface announces beside the command: the first it
    /// declares. `None` for a command no chord triggers.
    pub fn chord(&self) -> Option<KeyBinding> {
        self.keybindings.first().copied()
    }

    /// What a surface shows where a chord sits: the first chord, else the
    /// two-step chord, else the slash word. `None` for a command with none
    /// of the three.
    pub fn chip(&self) -> Option<Chip> {
        self.chord().map(Chip::Chord).or(match self.trigger {
            Trigger::Chords => None,
            Trigger::TwoStep(chord) => Some(Chip::TwoStep(chord)),
            Trigger::Slash(words) => Some(Chip::Slash(words)),
        })
    }
}

/// What runs a command beside the chords it declares.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trigger {
    /// The chords of the command alone, if it declares any.
    Chords,
    /// A chord, then a second chord (`UI-THREAD-073`).
    TwoStep(TwoStepChord),
    /// A word typed after a slash at the start of a block of Prose. It is
    /// the label of the item of the slash menu that inserts what the command
    /// inserts. The item and the command read one constant, so the word
    /// shown is the word that picks the item.
    Slash(TitleWords),
}

/// What a surface shows where a chord sits: in the palette, a tooltip and a
/// row of a menu. A key cap draws it. Only a [`Chip::Chord`] has a form in
/// `aria-keyshortcuts`, so a view takes that attribute from
/// [`Command::chord`] alone.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Chip {
    /// One chord: "Ctrl+B".
    Chord(KeyBinding),
    /// A two-step chord: "Ctrl+K K" (`UI-THREAD-076`).
    TwoStep(TwoStepChord),
    /// A slash word, in the interface language: "/table" (`UI-THREAD-078`).
    Slash(TitleWords),
}

impl From<KeyBinding> for Chip {
    fn from(chord: KeyBinding) -> Self {
        Self::Chord(chord)
    }
}

/// The text of the key cap. A slash word reads the interface language of
/// the page, lowercased, after a slash.
impl core::fmt::Display for Chip {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Chord(chord) => chord.fmt(f),
            Self::TwoStep(chord) => chord.fmt(f),
            Self::Slash(words) => write!(f, "/{}", shown(words).to_lowercase()),
        }
    }
}

/// The picture a row of the Export submenu shows, after the shared chrome
/// mockup. A paged file shows a printer, and an image a picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportGlyph {
    Download,
    Print,
    Image,
}

/// One row of the Export submenu of the Ambre menu (`CHROME-300`).
pub struct ExportRow {
    /// The command the row runs.
    pub command: StaticKey<Commands>,
    /// The name of the format and its extension, as `Markdown (.md)`. A
    /// trailing ellipsis names a row that asks for options first
    /// (`CHROME-303`).
    pub label: TitleWords,
    pub glyph: ExportGlyph,
}

/// The file entries of the Ambre menu that an application declares
/// (`ambre-spec-shell.md` section 2, the Ambre menu). The menu draws its other
/// entries itself, in every application alike.
pub struct FileMenu {
    /// The one picker of Import..., which takes every format the application
    /// reads (`CHROME-298`).
    pub import: StaticKey<Commands>,
    /// The rows of the Export submenu, in order (`CHROME-300`, `CHROME-301`).
    pub exports: &'static [ExportRow],
    /// The commands on the file that no entry shows: the `.ambre` save and
    /// the import of one format. The palette reaches each (`CHROME-307`).
    pub palette_only: &'static [StaticKey<Commands>],
    /// The commands on the view the menu lists after Rename, under a rule.
    /// The one exception `CHROME-307` makes: the start of the presentation of
    /// the board. Prose and Trame list none.
    pub view_rows: &'static [StaticKey<Commands>],
    /// The commands on the setup of the document the menu lists between
    /// Export and Print. Prose lists Page setup...; Trame and Toile list
    /// none.
    pub setup_rows: &'static [StaticKey<Commands>],
}

/// The rows of the Export submenu in their two groups (`CHROME-386`).
pub struct ExportGroups {
    /// The rows the mockup draws, which come first (`CHROME-301`).
    pub mockup: &'static [ExportRow],
    /// Every other format the application writes, after a separator. Empty
    /// for a menu of the mockup rows alone.
    pub others: &'static [ExportRow],
}

impl FileMenu {
    /// The rows of Export split after the three of the mockup, as the owner
    /// ruled on 2026-12-03 (`CHROME-386`). A menu of three rows or fewer
    /// has no second group.
    #[must_use]
    pub fn export_groups(&self) -> ExportGroups {
        // The mockup draws three formats in each application.
        let (mockup, others) = self
            .exports
            .split_at_checked(3)
            .unwrap_or((self.exports, &[]));
        ExportGroups { mockup, others }
    }

    /// The command Print runs: the first row of Export that shows a printer,
    /// the paged file of the application (`CHROME-369`). `None` for an
    /// application that exports no paged file.
    #[must_use]
    pub fn print(&self) -> Option<StaticKey<Commands>> {
        self.exports
            .iter()
            .find(|row| row.glyph == ExportGlyph::Print)
            .map(|row| row.command)
    }
}

/// A defect of a [`FileMenu`] against the table of its application.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileMenuDefect {
    /// The menu names a command the table does not file under the file.
    NotOnTheFile(StaticKey<Commands>),
    /// The table files a command under the file, and the menu places it
    /// nowhere.
    Unplaced(StaticKey<Commands>),
    /// The menu places one command twice.
    PlacedTwice(StaticKey<Commands>),
    /// The label of an export row names no extension in this language.
    NoExtension(StaticKey<Commands>, Locale),
}

/// Every defect of `menu` against `table`. Each command on the file takes
/// exactly one place: the import, an export row, a setup row, or the
/// palette alone.
#[must_use]
pub fn file_menu_defects(menu: &FileMenu, table: &[Command]) -> Vec<FileMenuDefect> {
    let placed: Vec<StaticKey<Commands>> = std::iter::once(menu.import)
        .chain(menu.exports.iter().map(|row| row.command))
        .chain(menu.setup_rows.iter().copied())
        .chain(menu.palette_only.iter().copied())
        .collect();
    let on_file = |id: StaticKey<Commands>| {
        table
            .iter()
            .any(|c| c.id == id && c.category == shared::FILE)
    };
    let mut defects = Vec::new();
    for (i, &id) in placed.iter().enumerate() {
        if placed.iter().take(i).any(|&p| p == id) {
            defects.push(FileMenuDefect::PlacedTwice(id));
        }
        if !on_file(id) {
            defects.push(FileMenuDefect::NotOnTheFile(id));
        }
    }
    defects.extend(
        table
            .iter()
            .filter(|c| c.category == shared::FILE && !placed.contains(&c.id))
            .map(|c| FileMenuDefect::Unplaced(c.id)),
    );
    for row in menu.exports {
        for locale in Locale::ALL {
            let label = row.label.pick(&locale);
            let label = label.as_str().trim_end_matches("...");
            let named = label
                .rsplit_once(" (.")
                .is_some_and(|(_, ext)| ext.len() > 1 && ext.ends_with(')'));
            if !named {
                defects.push(FileMenuDefect::NoExtension(row.command, locale));
            }
        }
    }
    defects
}

/// Static description of a property (`ambre-spec-shell.md` section 2, the
/// property model). A property is a value of the selection that a control of
/// the context panel reads and writes. A colour, a font or a size is a
/// property; bold is a command.
///
/// A property has no `home` field: the context panel is its one home by
/// construction, so no description can file it elsewhere.
pub struct Property {
    pub id: StaticKey<Properties>,
    /// The label in every language that ships, as a command's.
    pub title: TitleWords,
    pub icon: Option<StaticKey<Icons>>,
}

/// What one entry of a contextual surface reaches: a command, or a property
/// (`CHROME-207`). The context bar and the context menu are lists of these,
/// and each control of the context panel carries one.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Reach {
    /// A command, run with no argument.
    Command(StaticKey<Commands>),
    /// A property, written with a value.
    Property(StaticKey<Properties>),
}

impl Reach {
    /// The prefix of [`Reach::marker`] for a command.
    const COMMAND: &'static str = "command:";
    /// The prefix of [`Reach::marker`] for a property.
    const PROPERTY: &'static str = "property:";

    /// The word a control writes on its `data-reach` attribute, which a test
    /// reads back with [`Reach::matches_marker`].
    #[must_use]
    pub fn marker(self) -> String {
        match self {
            Self::Command(id) => format!("{}{}", Self::COMMAND, id.as_str()),
            Self::Property(id) => format!("{}{}", Self::PROPERTY, id.as_str()),
        }
    }

    /// Whether `marker`, read off a `data-reach` attribute, names this entry.
    #[must_use]
    pub fn matches_marker(self, marker: &str) -> bool {
        let (prefix, id) = match self {
            Self::Command(id) => (Self::COMMAND, id.as_str()),
            Self::Property(id) => (Self::PROPERTY, id.as_str()),
        };
        marker.strip_prefix(prefix) == Some(id)
    }
}

/// The value a property reads off the selection (`CHROME-210`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Reading<T> {
    /// Every selected element holds this value.
    Uniform(T),
    /// The selected elements disagree.
    Mixed,
}

impl<T> Reading<T> {
    /// The one value, or `None` when the selection is mixed.
    pub fn uniform(self) -> Option<T> {
        match self {
            Self::Uniform(value) => Some(value),
            Self::Mixed => None,
        }
    }

    /// Whether the selected elements disagree.
    pub fn is_mixed(&self) -> bool {
        matches!(self, Self::Mixed)
    }
}

/// Look up a property by id in a table.
pub fn find_property(properties: &[Property], id: StaticKey<Properties>) -> Option<&Property> {
    properties.iter().find(|p| p.id == id)
}

/// Why an entry of a contextual surface breaks the rules of its region
/// (`CHROME-150`, `CHROME-151`, `CHROME-182`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ReachDefect {
    /// The entry names a command no table describes.
    Undeclared(Reach),
    /// The command lives in another region than the context panel.
    NotPanelHomed(StaticKey<Commands>, Home),
    /// The context bar holds a clipboard command.
    ClipboardInBar(StaticKey<Commands>),
    /// The context menu does not open on cut, copy and paste, in that order.
    ClipboardNotFirst,
}

/// The order of the three clipboard entries a context menu opens on
/// (`CHROME-179`).
pub const MENU_CLIPBOARD: [Reach; 3] = [
    Reach::Command(shared::CUT),
    Reach::Command(shared::COPY),
    Reach::Command(shared::PASTE),
];

/// Every defect of a context bar. Each entry is a declared property, or a
/// command whose home is the context panel. No entry is a clipboard command.
pub fn bar_defects(
    bar: &[Reach],
    commands: &[Command],
    properties: &[Property],
) -> Vec<ReachDefect> {
    bar.iter()
        .filter_map(|&entry| match entry {
            Reach::Command(id) if shared::BROWSER_SERVICED.contains(&id) => {
                Some(ReachDefect::ClipboardInBar(id))
            }
            _ => panel_defect(entry, commands, properties),
        })
        .collect()
}

/// Every defect of a context menu (`CHROME-179`, `CHROME-182`). Its clipboard
/// entries come first, and cut, copy and paste keep that order among those
/// the menu shows. Every other entry is a declared property, or a command
/// whose home is the context panel.
pub fn menu_defects(
    menu: &[Reach],
    commands: &[Command],
    properties: &[Property],
) -> Vec<ReachDefect> {
    let clipboard = |entry: &Reach| matches!(entry, Reach::Command(id) if shared::BROWSER_SERVICED.contains(id));
    let lead = menu.iter().take_while(|e| clipboard(e)).count();
    let order: Vec<usize> = menu
        .iter()
        .filter_map(|e| MENU_CLIPBOARD.iter().position(|c| c == e))
        .collect();
    let mut defects = Vec::new();
    if menu.iter().skip(lead).any(clipboard)
        || order.windows(2).any(|w| matches!(w, [a, b] if a >= b))
    {
        defects.push(ReachDefect::ClipboardNotFirst);
    }
    defects.extend(
        menu.iter()
            .skip(lead)
            .filter(|e| !clipboard(e))
            .filter_map(|&entry| panel_defect(entry, commands, properties)),
    );
    defects
}

/// The defect of one entry that must reach the context panel, if any.
fn panel_defect(
    entry: Reach,
    commands: &[Command],
    properties: &[Property],
) -> Option<ReachDefect> {
    match entry {
        Reach::Command(id) => match find(commands, id) {
            None => Some(ReachDefect::Undeclared(entry)),
            Some(c) if c.home != Home::ContextPanel => Some(ReachDefect::NotPanelHomed(id, c.home)),
            Some(_) => None,
        },
        Reach::Property(id) => find_property(properties, id)
            .is_none()
            .then_some(ReachDefect::Undeclared(entry)),
    }
}

/// The subtitle of a context panel over an empty selection, the same words
/// in Prose, Trame and Toile (`CHROME-241`).
pub const NOTHING_SELECTED: &str = "nothing selected";

/// What every application shares, decided once: the clipboard identities and
/// the chords the universal operations answer (`ambre-spec-commands.md`,
/// `UI-THREAD-011`).
pub mod shared {
    use super::{Key, KeyBinding, KeyChar, ModifierKeys};
    use ambre_core::{Categories, Commands, StaticKey};

    /// The gap between the selection and a context menu a key opens beside
    /// it, as the shared chrome mockup leaves it (`CHROME-357`).
    pub const MENU_GAP: ambre_core::Px<ambre_core::View> = ambre_core::Px::new(10.0);

    /// The group of every command that acts on the document as a file: save,
    /// import, export, share. Its home is the Ambre menu (`CHROME-154`).
    pub const FILE: StaticKey<Categories> = StaticKey::<Categories>::new("file");
    /// The group of every command that acts on the account or a preference
    /// of the person. Its home is the avatar menu (`CHROME-156`).
    pub const ACCOUNT: StaticKey<Categories> = StaticKey::<Categories>::new("account");
    /// The group of every command that inserts a new object: a picture, a
    /// table, a chart, a comment. Its home is the creation bar (`CHROME-152`).
    pub const INSERT: StaticKey<Categories> = StaticKey::<Categories>::new("insert");
    /// The group of every tool of the pointer. A tool is the mode the next
    /// press on the content takes, as the pen of a board. Its home is the
    /// creation bar (`CHROME-152`).
    pub const TOOL: StaticKey<Categories> = StaticKey::<Categories>::new("tool");

    /// The clipboard identities. One intent, one identity, in every
    /// application: a menu entry, a toolbar button and the browser's own event
    /// name the same command. A paste is one operation whichever raised it.
    /// They carry no application prefix because they belong to no application.
    pub const CUT: StaticKey<Commands> = StaticKey::<Commands>::new("clipboard.cut");
    pub const COPY: StaticKey<Commands> = StaticKey::<Commands>::new("clipboard.copy");
    pub const PASTE: StaticKey<Commands> = StaticKey::<Commands>::new("clipboard.paste");
    /// Paste the plain text alone, whatever richer half the clipboard holds.
    pub const PASTE_PLAIN: StaticKey<Commands> =
        StaticKey::<Commands>::new("clipboard.paste_plain");

    /// The identities the browser services itself. It raises `cut`, `copy` and
    /// `paste` with the clipboard attached, on the modern and the legacy chords
    /// alike. A keymap therefore declares those chords and decodes none of them
    /// (`ambre-spec-text-input.md`, `CHROME-021`).
    /// The plain paste rides the same `paste` event. The host notes its chord
    /// on the keydown, then strips the richer halves from the event.
    pub const BROWSER_SERVICED: [StaticKey<Commands>; 4] = [CUT, COPY, PASTE, PASTE_PLAIN];

    /// The command palette answers one chord in every application. The
    /// header finds the palette command of a table by it, so the shell names
    /// no command id of an application (`ARCH-018`).
    pub const PALETTE_CHORD: KeyBinding = KeyBinding::primary(KeyChar::K);

    /// The one picker of Import... answers one chord in every application
    /// (`CHROME-304`).
    pub const IMPORT_CHORDS: &[KeyBinding] = &[KeyBinding::primary(KeyChar::O)];

    /// Undo answers one chord.
    pub const UNDO_CHORDS: &[KeyBinding] = &[KeyBinding::primary(KeyChar::Z)];

    /// Redo answers two: Ctrl+Shift+Z, and Ctrl+Y after Excel and Sheets. Both
    /// reach the same identity, in every application.
    pub const REDO_CHORDS: &[KeyBinding] = &[
        KeyBinding::primary_shift(KeyChar::Z),
        KeyBinding::primary(KeyChar::Y),
    ];

    /// Cut: the modern chord, then the legacy one.
    pub const CUT_CHORDS: &[KeyBinding] = &[
        KeyBinding::primary(KeyChar::X),
        KeyBinding::shift(Key::Delete),
    ];

    /// Copy: the modern chord, then the legacy one.
    pub const COPY_CHORDS: &[KeyBinding] = &[
        KeyBinding::primary(KeyChar::C),
        KeyBinding::new(ModifierKeys::PRIMARY, Key::Insert),
    ];

    /// Paste: the modern chord, then the legacy one.
    pub const PASTE_CHORDS: &[KeyBinding] = &[
        KeyBinding::primary(KeyChar::V),
        KeyBinding::shift(Key::Insert),
    ];

    /// Paste as plain text: the chord Chrome, Edge, Firefox, Word and Google
    /// Docs share.
    pub const PASTE_PLAIN_CHORDS: &[KeyBinding] = &[KeyBinding::primary_shift(KeyChar::V)];

    /// Collapse an open context panel to its rail, or open a collapsed one
    /// (`CHROME-175`, `CHROME-176`). The panel is the shell's in every
    /// application, so the chord is shared.
    pub const PANEL_TOGGLE_CHORDS: &[KeyBinding] = &[KeyBinding::primary(KeyChar::new('.'))];

    /// The chord the mockup shows beside Settings, in the avatar menu and in
    /// the palette (`CHROME-314`, `CHROME-468`).
    pub const SETTINGS_CHORD: KeyBinding = KeyBinding::primary(KeyChar::new(','));

    /// The primary chord of Fit to window in every application that offers
    /// it (`CHROME-387`). A menu row shows it. `Ctrl` with `0` alone stays the reset to one (`ZOOM-005`).
    pub const FIT_CHORD: KeyBinding =
        KeyBinding::new(ModifierKeys::PRIMARY_ALT, Key::Char(KeyChar::new('0')));

    /// The second chord of Fit to window. Windows reports AltGr as `Ctrl`
    /// with `Alt`, and a French keyboard types `@` under AltGr and `0`, so
    /// [`FIT_CHORD`] stays text there (`CHROME-387`).
    pub const FIT_SHIFT_CHORD: KeyBinding = KeyBinding::primary_shift(KeyChar::new('0'));

    /// The chords of Fit to window, the primary first, in every application
    /// that offers it (`CHROME-387`).
    pub const FIT_CHORDS: &[KeyBinding] = &[FIT_CHORD, FIT_SHIFT_CHORD];

    /// The zoom step a chord asks for, in every application (`ZOOM-004`,
    /// `ZOOM-005`). `Ctrl` with `=` or `+` zooms in, and with `-` zooms out.
    /// `Ctrl` with `0` returns to one. Shift is free for a step, as `+` is a shifted
    /// `=` on most layouts. `Ctrl` with Shift and `0` is Fit to window, never the
    /// reset ([`FIT_SHIFT_CHORD`]). Any other chord is `None`, so it stays the caller's.
    #[must_use]
    pub fn zoom_step(
        key: Key,
        mods: ambre_core::Flags<ModifierKeys>,
    ) -> Option<ambre_core::ZoomStep> {
        use ambre_core::ZoomStep;
        let held = mods.without(ModifierKeys::SHIFT);
        if held != ModifierKeys::PRIMARY {
            return None;
        }
        match key {
            Key::Char(c) => match c.get() {
                '=' | '+' => Some(ZoomStep::In),
                '-' => Some(ZoomStep::Out),
                '0' if !mods.contains(ModifierKeys::SHIFT) => Some(ZoomStep::Reset),
                _ => None,
            },
            _ => None,
        }
    }
}

/// Runtime state of a command, derived from app state on each interrogation
/// (never stored on the `Command`). Drives enable/visibility/toggle in every
/// view of the registry.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CommandState {
    pub enabled: ambre_core::Availability,
    pub visible: Listing,
    pub toggled: ambre_core::Toggle,
}

ambre_core::define_flag! {
    /// Whether the views of the registry list a command now.
    pub enum Listing {
        /// No view lists the command.
        Hidden,
        /// The menus, the palette and the toolbars list the command.
        Listed,
    }
}

impl Default for CommandState {
    /// Enabled and listed, not toggled -- the neutral default for a command
    /// with no contextual constraints.
    fn default() -> Self {
        Self {
            enabled: ambre_core::Availability::Enabled,
            visible: Listing::Listed,
            toggled: ambre_core::Toggle::Off,
        }
    }
}

/// An owner of commands. Each app implements this. The chrome consumes it
/// without knowing which app it is (the same dependency inversion as the
/// `AppView` enum on the render side).
///
/// `Context` is the app's own state handle. Keeping it an associated type
/// rather than a concrete `AppContext` preserves this crate as a true leaf.
/// The app, not `ambre-commands`, decides what state derivation needs.
pub trait CommandSource {
    type Context;

    /// The full, static command table.
    fn commands(&self) -> &[Command];

    /// Derive a command's runtime state from current app context.
    fn state(&self, id: StaticKey<Commands>, ctx: &Self::Context) -> CommandState;

    /// Invoke a command against app context (typically: emit a `LogicCommand`).
    fn invoke(&self, id: StaticKey<Commands>, ctx: &mut Self::Context);
}

/// Look up a command by id in a table. Linear scan: tables are small and this
/// runs off the hot path (palette open, menu build), so a map would only add
/// allocation.
pub fn find(commands: &[Command], id: StaticKey<Commands>) -> Option<&Command> {
    commands.iter().find(|c| c.id == id)
}

/// What makes a command table unfit to describe its commands
/// (`ambre-spec-commands.md`, `UI-THREAD-019`, `UI-THREAD-037`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TableDefect {
    /// The table describes the identity twice, so `find` reaches one of them.
    DescribedTwice(StaticKey<Commands>),
    /// The command has no label in a locale, so a view has nothing to show.
    Unlabelled(StaticKey<Commands>, Locale),
    /// The command belongs to no group, so the palette cannot place it.
    Ungrouped(StaticKey<Commands>),
    /// The command names an icon with no name, which no icon set resolves.
    BlankIcon(StaticKey<Commands>),
    /// The command declares a description with no words in a locale, so its
    /// tooltip shows an empty line (`CHROME-185`).
    BlankDescription(StaticKey<Commands>, Locale),
    /// Two entries declare one default chord. Seeding keeps the last one, so
    /// the first silently leaves the keyboard.
    SharedChord(KeyBinding, StaticKey<Commands>, StaticKey<Commands>),
    /// The command acts on the file or on the account, and lives in another
    /// region than the one its subject names (`CHROME-154`, `CHROME-156`).
    HomedAway(StaticKey<Commands>, Home),
    /// The command lives in the creation bar, yet neither inserts an object
    /// nor arms a tool of the pointer (`CHROME-152`).
    CreatesNothing(StaticKey<Commands>),
}

/// The one region the subject of `category` names, if it names one. A
/// command on the document as a file lives in the Ambre menu. A command on
/// the account of the person lives in the avatar menu. A command that inserts
/// an object, or arms a tool of the pointer, lives in the creation bar
/// (`ambre-spec-shell.md` section 2).
#[must_use]
pub fn subject_home(category: StaticKey<Categories>) -> Option<Home> {
    if category == shared::FILE {
        Some(Home::AmbreMenu)
    } else if category == shared::ACCOUNT {
        Some(Home::AvatarMenu)
    } else if category == shared::INSERT || category == shared::TOOL {
        Some(Home::CreationBar)
    } else {
        None
    }
}

/// Every defect of `table`, in declaration order. An empty answer is a table
/// whose every command carries one whole description.
///
/// An icon and a chord are optional: a command may have neither. A command
/// that declares one must declare a usable one.
pub fn table_defects(table: &[Command]) -> Vec<TableDefect> {
    let mut defects = Vec::new();
    let mut chords: HashMap<KeyBinding, StaticKey<Commands>> = HashMap::new();
    for (i, cmd) in table.iter().enumerate() {
        if table.iter().take(i).any(|c| c.id == cmd.id) {
            defects.push(TableDefect::DescribedTwice(cmd.id));
        }
        for locale in [Locale::Fr, Locale::En] {
            if cmd.title.pick(&locale).as_str().trim().is_empty() {
                defects.push(TableDefect::Unlabelled(cmd.id, locale));
            }
        }
        if cmd.category.as_str().trim().is_empty() {
            defects.push(TableDefect::Ungrouped(cmd.id));
        }
        if cmd.icon.is_some_and(|icon| icon.as_str().trim().is_empty()) {
            defects.push(TableDefect::BlankIcon(cmd.id));
        }
        if let Some(description) = cmd.description {
            for locale in [Locale::Fr, Locale::En] {
                if description.describe(&locale).as_str().trim().is_empty() {
                    defects.push(TableDefect::BlankDescription(cmd.id, locale));
                }
            }
        }
        for &kb in cmd.keybindings {
            if let Some(first) = chords.insert(kb, cmd.id) {
                defects.push(TableDefect::SharedChord(kb, first, cmd.id));
            }
        }
        let subject = subject_home(cmd.category);
        if subject.is_some_and(|home| home != cmd.home) {
            defects.push(TableDefect::HomedAway(cmd.id, cmd.home));
        }
        if cmd.home == Home::CreationBar && subject != Some(Home::CreationBar) {
            defects.push(TableDefect::CreatesNothing(cmd.id));
        }
    }
    defects
}

/// The chords a [`Keymap`] binds, one per binding.
pub enum Bindings {}

impl NarrowCount for Bindings {
    const NAME: StaticKey<ambre_core::DebugNames> = StaticKey::new("Bindings");
}

/// Resolves keyboard chords to commands: a `HashMap<KeyBinding, StaticKey<Commands>>`.
///
/// Seeded from each command's declared chords; the chrome may later rebind
/// entries from user preferences via [`Keymap::bind`].
#[derive(Default)]
pub struct Keymap {
    map: HashMap<KeyBinding, StaticKey<Commands>>,
    /// The two-step chords, by their two steps (`UI-THREAD-073`).
    two_steps: HashMap<TwoStepChord, StaticKey<Commands>>,
}

/// The first step of a two-step chord the keymap holds between two key
/// presses (`UI-THREAD-073`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Armed {
    /// No first step waits.
    #[default]
    Idle,
    /// This chord began a two-step chord, and the next chord ends it.
    After(KeyBinding),
}

/// What one key press runs, as [`Keymap::read`] reads it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Runs {
    /// The key runs no command: it does what it does alone.
    Nothing,
    /// The chord alone runs this command.
    Chord(StaticKey<Commands>),
    /// The chord ends a two-step chord, which runs this command.
    SecondStep(StaticKey<Commands>),
}

/// One key press as the keymap reads it: what it runs, and the step it leaves
/// armed for the next press.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct KeyPress {
    pub runs: Runs,
    pub armed: Armed,
}

impl Keymap {
    pub fn new() -> Self {
        Self::default()
    }

    /// Build from one or more command tables. Later tables override earlier
    /// ones on a chord collision; same-table collisions keep the last seen.
    pub fn from_commands<'a>(tables: impl IntoIterator<Item = &'a [Command]>) -> Self {
        let mut km = Self::new();
        for table in tables {
            km.bind_table(table);
        }
        km
    }

    /// Register every chord a table declares, except the chords of the
    /// identities the browser services itself. The table announces those and
    /// the keymap never resolves them. No path decodes a copy twice
    /// (`ambre-spec-commands.md`, `UI-THREAD-011`).
    ///
    /// The one seeding path an application calls, so the exception holds
    /// wherever a table is loaded.
    pub fn bind_table(&mut self, commands: &[Command]) {
        for cmd in commands
            .iter()
            .filter(|c| !shared::BROWSER_SERVICED.contains(&c.id))
        {
            for &kb in cmd.keybindings {
                self.map.insert(kb, cmd.id);
            }
            if let Trigger::TwoStep(chord) = cmd.trigger {
                self.two_steps.insert(chord, cmd.id);
            }
        }
    }

    /// Bind (or rebind) a two-step chord to a command. Returns the command
    /// it displaced, if any.
    pub fn bind_two_step(
        &mut self,
        chord: TwoStepChord,
        id: StaticKey<Commands>,
    ) -> Option<StaticKey<Commands>> {
        self.two_steps.insert(chord, id)
    }

    /// Read one key press, `armed` being the step the press before it left.
    ///
    /// * The second step of the armed two-step chord runs its command, and
    ///   disarms (`UI-THREAD-074`).
    /// * Any other chord resolves as it would alone, and disarms. Escape is
    ///   such a chord (`UI-THREAD-075`).
    /// * A chord that begins a two-step chord runs its own command, if it has
    ///   one, and arms the second step (`UI-THREAD-073`).
    ///
    /// No clock reads here: only the next chord, or a pointer press the
    /// caller reads, ends the step (`UI-THREAD-077`).
    pub fn read(&self, armed: Armed, chord: KeyBinding) -> KeyPress {
        if let Armed::After(first) = armed
            && let Some(id) = self.two_steps.get(&TwoStepChord { first, then: chord })
        {
            return KeyPress {
                runs: Runs::SecondStep(*id),
                armed: Armed::Idle,
            };
        }
        let runs = self.resolve(chord).map_or(Runs::Nothing, Runs::Chord);
        let begins = self.two_steps.keys().any(|steps| steps.first == chord);
        KeyPress {
            runs,
            armed: if begins {
                Armed::After(chord)
            } else {
                Armed::Idle
            },
        }
    }

    /// Bind (or rebind) a chord to a command. Returns the command it displaced,
    /// if any -- useful to surface shortcut conflicts to the user.
    pub fn bind(&mut self, kb: KeyBinding, id: StaticKey<Commands>) -> Option<StaticKey<Commands>> {
        self.map.insert(kb, id)
    }

    /// Remove a binding, returning the command it pointed at.
    pub fn unbind(&mut self, kb: KeyBinding) -> Option<StaticKey<Commands>> {
        self.map.remove(&kb)
    }

    /// Resolve a chord to the command it triggers, if any.
    pub fn resolve(&self, kb: KeyBinding) -> Option<StaticKey<Commands>> {
        self.map.get(&kb).copied()
    }

    /// The chords the keymap binds.
    pub fn len(&self) -> Count<Bindings> {
        Count::of(self.map.len())
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty() && self.two_steps.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `ZOOM-004`, `ZOOM-005`: the zoom chords are one decision, read by
    /// every application. A plain key and another modifier are no zoom.
    /// Shift is free for a step, and `Ctrl+Shift+0` stays Fit to window
    /// (`CHROME-387`).
    #[test]
    fn the_zoom_chords_step_the_zoom_in_every_application() {
        use ambre_core::ZoomStep;
        let ctrl = ModifierKeys::PRIMARY;
        for (c, step) in [
            ('=', ZoomStep::In),
            ('+', ZoomStep::In),
            ('-', ZoomStep::Out),
            ('0', ZoomStep::Reset),
        ] {
            let key = Key::Char(KeyChar::new(c));
            assert_eq!(shared::zoom_step(key, ctrl), Some(step), "{c}");
            let shifted = (step != ZoomStep::Reset).then_some(step);
            assert_eq!(
                shared::zoom_step(key, ctrl.with(ModifierKeys::SHIFT)),
                shifted
            );
            assert_eq!(shared::zoom_step(key, ModifierKeys::NONE), None);
            assert_eq!(shared::zoom_step(key, ctrl.with(ModifierKeys::ALT)), None);
        }
        assert_eq!(shared::zoom_step(Key::Char(KeyChar::Z), ctrl), None);
        let fit = shared::FIT_SHIFT_CHORD;
        assert_eq!(shared::zoom_step(fit.key, fit.mods), None);
    }

    const BOLD_TITLE: crate::TitleWords = crate::TitleWords {
        en: "Bold",
        fr: "Gras",
    };

    const ITALIC_TITLE: crate::TitleWords = crate::TitleWords {
        en: "Italic",
        fr: "Italique",
    };

    const FORMAT: StaticKey<Categories> = StaticKey::<Categories>::new("format");

    const COMMANDS: &[Command] = &[
        Command {
            id: StaticKey::<Commands>::new("prose.format.bold"),
            title: BOLD_TITLE,
            icon: Some(StaticKey::<Icons>::new("bold")),
            trigger: Trigger::Chords,
            keybindings: &[KeyBinding::primary(KeyChar::B)],
            category: FORMAT,
            home: Home::ContextPanel,
            description: None,
        },
        Command {
            id: StaticKey::<Commands>::new("prose.format.italic"),
            title: ITALIC_TITLE,
            icon: Some(StaticKey::<Icons>::new("italic")),
            trigger: Trigger::Chords,
            keybindings: &[KeyBinding::primary(KeyChar::I)],
            category: FORMAT,
            home: Home::ContextPanel,
            description: None,
        },
    ];

    /// A table shaped like a real application's clipboard and history rows. It
    /// holds the shared identities and the shared chords, which is what every
    /// table declares once this crate owns them.
    const EDITING: &[Command] = &[
        Command {
            id: StaticKey::<Commands>::new("prose.history.redo"),
            title: BOLD_TITLE,
            icon: None,
            trigger: Trigger::Chords,
            keybindings: shared::REDO_CHORDS,
            category: FORMAT,
            home: Home::ContextPanel,
            description: None,
        },
        Command {
            id: shared::COPY,
            title: BOLD_TITLE,
            icon: None,
            trigger: Trigger::Chords,
            keybindings: shared::COPY_CHORDS,
            category: FORMAT,
            home: Home::ContextPanel,
            description: None,
        },
        Command {
            id: shared::PASTE,
            title: BOLD_TITLE,
            icon: None,
            trigger: Trigger::Chords,
            keybindings: shared::PASTE_CHORDS,
            category: FORMAT,
            home: Home::ContextPanel,
            description: None,
        },
    ];

    #[test]
    fn find_returns_matching_command() {
        let cmd = find(COMMANDS, StaticKey::<Commands>::new("prose.format.italic")).unwrap();
        assert_eq!(cmd.title.pick(&Locale::Fr).as_str(), "Italique");
        assert_eq!(cmd.title.pick(&Locale::En).as_str(), "Italic");
        assert!(find(COMMANDS, StaticKey::<Commands>::new("prose.format.unknown")).is_none());
    }

    #[test]
    fn keymap_resolves_default_bindings() {
        let km = Keymap::from_commands([COMMANDS]);
        assert_eq!(km.len().get(), 2);
        assert_eq!(
            km.resolve(KeyBinding::primary(KeyChar::B)),
            Some(StaticKey::<Commands>::new("prose.format.bold"))
        );
        // Shift state matters: Ctrl+Shift+B is not bound.
        assert_eq!(km.resolve(KeyBinding::primary_shift(KeyChar::B)), None);
        assert_eq!(km.resolve(KeyBinding::primary(KeyChar::Z)), None);
    }

    /// A table where `Ctrl+K` runs a command of its own and begins a
    /// two-step chord, as the palette and Link of Prose do.
    const TWO_STEPS: &[Command] = &[
        Command {
            id: StaticKey::<Commands>::new("prose.palette"),
            title: BOLD_TITLE,
            icon: None,
            trigger: Trigger::Chords,
            keybindings: &[KeyBinding::primary(KeyChar::K)],
            category: FORMAT,
            home: Home::AmbreMenu,
            description: None,
        },
        Command {
            id: StaticKey::<Commands>::new("prose.format.link"),
            title: ITALIC_TITLE,
            icon: None,
            trigger: Trigger::TwoStep(LINK_STEPS),
            keybindings: &[],
            category: FORMAT,
            home: Home::ContextPanel,
            description: None,
        },
    ];

    const LINK_STEPS: TwoStepChord = TwoStepChord {
        first: KeyBinding::primary(KeyChar::K),
        then: KeyBinding::new(ModifierKeys::NONE, Key::Char(KeyChar::K)),
    };

    /// `UI-THREAD-073`, `UI-THREAD-074`, `UI-THREAD-075`: the first step
    /// runs its own command and arms; the second step runs the two-step
    /// chord and disarms. Any other chord, Escape included, disarms and
    /// resolves alone.
    #[test]
    fn a_two_step_chord_runs_on_its_second_step() {
        let palette = StaticKey::<Commands>::new("prose.palette");
        let link = StaticKey::<Commands>::new("prose.format.link");
        let km = Keymap::from_commands([TWO_STEPS]);
        let k = LINK_STEPS.then;
        let first = km.read(Armed::Idle, LINK_STEPS.first);
        assert_eq!(
            first.runs,
            Runs::Chord(palette),
            "the first step runs its own"
        );
        assert_eq!(first.armed, Armed::After(LINK_STEPS.first));
        let second = km.read(first.armed, k);
        assert_eq!(second.runs, Runs::SecondStep(link));
        assert_eq!(second.armed, Armed::Idle, "the second step disarms");
        assert_eq!(
            km.read(Armed::Idle, k).runs,
            Runs::Nothing,
            "K alone runs nothing"
        );
        let escape = KeyBinding::new(ModifierKeys::NONE, Key::Escape);
        let b = KeyBinding::new(ModifierKeys::NONE, Key::Char(KeyChar::B));
        for other in [escape, b, KeyBinding::primary_shift(KeyChar::K)] {
            let read = km.read(first.armed, other);
            assert_eq!(read.runs, km.read(Armed::Idle, other).runs, "{other}");
            assert_eq!(read.armed, Armed::Idle, "{other} disarms");
            assert_eq!(km.read(read.armed, k).runs, Runs::Nothing, "{other}");
        }
        let again = km.read(first.armed, LINK_STEPS.first);
        assert_eq!(again.runs, Runs::Chord(palette), "the first step again");
        assert_eq!(again.armed, first.armed, "arms once more");
    }

    /// `UI-THREAD-076`, `UI-THREAD-078`: the chip is the first chord, else
    /// the two-step chord, else the slash word, lowercased after a slash in
    /// the interface language.
    #[test]
    fn the_chip_of_a_command_is_its_chord_its_two_steps_or_its_slash_word() {
        let chip = |id: &'static str| {
            find(TWO_STEPS, StaticKey::<Commands>::new(id))
                .and_then(Command::chip)
                .map(|c| c.to_string())
        };
        assert_eq!(chip("prose.palette").as_deref(), Some("Ctrl+K"));
        assert_eq!(chip("prose.format.link").as_deref(), Some("Ctrl+K K"));
        let table = Command {
            id: StaticKey::<Commands>::new("prose.insert.table"),
            title: BOLD_TITLE,
            icon: None,
            trigger: Trigger::Slash(words!("Table", "Tableau")),
            keybindings: &[],
            category: FORMAT,
            home: Home::ContextPanel,
            description: None,
        };
        assert_eq!(table.chord(), None, "no chord for aria-keyshortcuts");
        let slash = table.chip().map(|c| c.to_string());
        assert_eq!(slash.as_deref(), Some("/table"));
        show_locale(Locale::Fr);
        let slash = table.chip().map(|c| c.to_string());
        show_locale(Locale::En);
        assert_eq!(slash.as_deref(), Some("/tableau"));
        assert_eq!(
            COMMANDS.first().and_then(Command::chip),
            Some(Chip::Chord(KeyBinding::primary(KeyChar::B)))
        );
    }

    #[test]
    fn rebinding_reports_the_displaced_command() {
        let mut km = Keymap::from_commands([COMMANDS]);
        let displaced = km.bind(
            KeyBinding::primary(KeyChar::B),
            StaticKey::<Commands>::new("prose.format.italic"),
        );
        assert_eq!(
            displaced,
            Some(StaticKey::<Commands>::new("prose.format.bold"))
        );
        assert_eq!(
            km.resolve(KeyBinding::primary(KeyChar::B)),
            Some(StaticKey::<Commands>::new("prose.format.italic"))
        );
        assert_eq!(
            km.unbind(KeyBinding::primary(KeyChar::B)),
            Some(StaticKey::<Commands>::new("prose.format.italic"))
        );
        assert!(km.resolve(KeyBinding::primary(KeyChar::B)).is_none());
    }

    /// A rebinding reaches its own chord and no other: every chord it did not
    /// name resolves to the command it resolved to before (`UI-THREAD-042`).
    #[test]
    fn a_rebinding_leaves_every_other_chord_alone() {
        let mut km = Keymap::from_commands([COMMANDS, EDITING]);
        let chords: Vec<KeyBinding> = COMMANDS
            .iter()
            .chain(EDITING)
            .flat_map(|c| c.keybindings.iter().copied())
            .chain([
                KeyBinding::primary(KeyChar::Q),
                KeyBinding::primary_shift(KeyChar::B),
            ])
            .collect();
        let before: Vec<Option<StaticKey<Commands>>> =
            chords.iter().map(|&kb| km.resolve(kb)).collect();

        let rebound = KeyBinding::primary(KeyChar::B);
        km.bind(rebound, StaticKey::<Commands>::new("prose.format.italic"));
        km.bind(
            KeyBinding::primary(KeyChar::Q),
            StaticKey::<Commands>::new("prose.format.bold"),
        );

        for (kb, was) in chords.iter().zip(before) {
            if *kb == rebound || *kb == KeyBinding::primary(KeyChar::Q) {
                continue;
            }
            assert_eq!(km.resolve(*kb), was, "{kb} moved");
        }
    }

    const BLANK: crate::TitleWords = crate::TitleWords { en: "", fr: "" };

    const BLANK_DESCRIPTION: crate::TitleWords = crate::TitleWords { en: " ", fr: " " };

    const ENGLISH_ONLY: crate::TitleWords = crate::TitleWords {
        en: "Bold",
        fr: " ",
    };

    /// A command on the file outside the Ambre menu is a defect of the table.
    /// So is a command on the account outside the avatar menu. A
    /// command of another group may live in any region (`CHROME-154`,
    /// `CHROME-156`).
    #[test]
    fn a_command_on_the_file_or_the_account_homed_away_is_a_defect() {
        let save = StaticKey::<Commands>::new("t.file.save");
        let theme = StaticKey::<Commands>::new("t.account.theme");
        let bold = StaticKey::<Commands>::new("t.format.bold");
        let entry = |id, category, home| Command {
            id,
            title: BOLD_TITLE,
            icon: None,
            trigger: Trigger::Chords,
            keybindings: &[],
            category,
            home,
            description: None,
        };
        let homed = [
            entry(save, shared::FILE, Home::AmbreMenu),
            entry(theme, shared::ACCOUNT, Home::AvatarMenu),
            entry(bold, FORMAT, Home::AvatarMenu),
        ];
        assert_eq!(table_defects(&homed), []);
        let away = [
            entry(save, shared::FILE, Home::ContextPanel),
            entry(theme, shared::ACCOUNT, Home::AmbreMenu),
        ];
        assert_eq!(
            table_defects(&away),
            [
                TableDefect::HomedAway(save, Home::ContextPanel),
                TableDefect::HomedAway(theme, Home::AmbreMenu),
            ]
        );
    }

    /// Each command on the file takes one place in the file menu. That is the
    /// import, an export row that names its extension, or the palette alone
    /// (`CHROME-300`, `CHROME-307`).
    #[test]
    fn a_file_menu_places_each_command_on_the_file_once() {
        const IMPORT: StaticKey<Commands> = StaticKey::<Commands>::new("t.file.import");
        const SAVE: StaticKey<Commands> = StaticKey::<Commands>::new("t.file.save");
        let (import, csv, save, bold) = (IMPORT, CSV, SAVE, BOLD);
        let entry = |id, category, home| Command {
            id,
            title: BOLD_TITLE,
            icon: None,
            trigger: Trigger::Chords,
            keybindings: &[],
            category,
            home,
            description: None,
        };
        let table = [
            entry(import, shared::FILE, Home::AmbreMenu),
            entry(csv, shared::FILE, Home::AmbreMenu),
            entry(save, shared::FILE, Home::AmbreMenu),
            entry(bold, FORMAT, Home::ContextPanel),
        ];
        const fn row(command: StaticKey<Commands>, en: &'static str) -> ExportRow {
            ExportRow {
                command,
                label: crate::TitleWords { en, fr: en },
                glyph: ExportGlyph::Download,
            }
        }
        const CSV: StaticKey<Commands> = StaticKey::<Commands>::new("t.file.export_csv");
        const BOLD: StaticKey<Commands> = StaticKey::<Commands>::new("t.format.bold");
        const NAMED: &[ExportRow] = &[row(CSV, "Comma-separated values (.csv)")];
        const BARE: &[ExportRow] = &[row(CSV, "CSV"), row(BOLD, "PDF (.pdf)...")];
        let good = FileMenu {
            import,
            exports: NAMED,
            palette_only: &[SAVE],
            view_rows: &[],
            setup_rows: &[],
        };
        assert_eq!(file_menu_defects(&good, &table), []);
        let bad = FileMenu {
            import,
            exports: BARE,
            palette_only: &[IMPORT],
            view_rows: &[],
            setup_rows: &[],
        };
        assert_eq!(
            file_menu_defects(&bad, &table),
            [
                FileMenuDefect::NotOnTheFile(bold),
                FileMenuDefect::PlacedTwice(import),
                FileMenuDefect::Unplaced(save),
                FileMenuDefect::NoExtension(csv, Locale::En),
                FileMenuDefect::NoExtension(csv, Locale::Fr),
            ]
        );
    }

    /// `CHROME-369`: Print runs the first row of Export that shows a
    /// printer, and a menu with no paged file has no Print.
    #[test]
    fn print_runs_the_first_paged_row_of_export() {
        const fn row(command: &'static str, glyph: ExportGlyph) -> ExportRow {
            ExportRow {
                command: StaticKey::<Commands>::new(command),
                label: words!("A (.a)", "A (.a)"),
                glyph,
            }
        }
        const PAGED: &[ExportRow] = &[
            row("t.file.export_png", ExportGlyph::Image),
            row("t.file.export_pdf", ExportGlyph::Print),
            row("t.file.export_selection_pdf", ExportGlyph::Print),
        ];
        const FLAT: &[ExportRow] = &[row("t.file.export_csv", ExportGlyph::Download)];
        let import = StaticKey::<Commands>::new("t.file.import");
        let menu = |exports| FileMenu {
            import,
            exports,
            palette_only: &[],
            view_rows: &[],
            setup_rows: &[],
        };
        assert_eq!(
            menu(PAGED).print(),
            Some(StaticKey::<Commands>::new("t.file.export_pdf"))
        );
        assert_eq!(menu(FLAT).print(), None);
    }

    /// `CHROME-386`: Export splits after the three rows of the mockup, and
    /// a menu of three rows or fewer keeps one group.
    #[test]
    fn the_export_rows_split_after_the_three_of_the_mockup() {
        const fn row(command: &'static str) -> ExportRow {
            ExportRow {
                command: StaticKey::<Commands>::new(command),
                label: words!("A (.a)", "A (.a)"),
                glyph: ExportGlyph::Download,
            }
        }
        const FIVE: &[ExportRow] = &[
            row("t.file.export_a"),
            row("t.file.export_b"),
            row("t.file.export_c"),
            row("t.file.export_d"),
            row("t.file.export_e"),
        ];
        let ids = |rows: &[ExportRow]| rows.iter().map(|r| r.command.as_str()).collect::<Vec<_>>();
        let menu = |exports| FileMenu {
            import: StaticKey::<Commands>::new("t.file.import"),
            exports,
            palette_only: &[],
            view_rows: &[],
            setup_rows: &[],
        };
        let five = menu(FIVE).export_groups();
        assert_eq!(
            ids(five.mockup),
            ["t.file.export_a", "t.file.export_b", "t.file.export_c"]
        );
        assert_eq!(ids(five.others), ["t.file.export_d", "t.file.export_e"]);
        let Some(three) = FIVE.get(..3) else {
            return;
        };
        let three = menu(three).export_groups();
        assert_eq!(three.mockup.len(), 3);
        assert!(three.others.is_empty());
        let Some(two) = FIVE.get(..2) else {
            return;
        };
        assert_eq!(menu(two).export_groups().mockup.len(), 2);
    }

    /// `CHROME-152`: a command that inserts an object or arms a tool lives in
    /// the creation bar, and the bar homes no other command.
    #[test]
    fn the_creation_bar_homes_every_insert_and_tool_and_nothing_else() {
        let picture = StaticKey::<Commands>::new("t.insert.picture");
        let pen = StaticKey::<Commands>::new("t.tool.pen");
        let bold = StaticKey::<Commands>::new("t.format.bold");
        let entry = |id, category, home| Command {
            id,
            title: BOLD_TITLE,
            icon: None,
            trigger: Trigger::Chords,
            keybindings: &[],
            category,
            home,
            description: None,
        };
        let homed = [
            entry(picture, shared::INSERT, Home::CreationBar),
            entry(pen, shared::TOOL, Home::CreationBar),
            entry(bold, FORMAT, Home::ContextPanel),
        ];
        assert_eq!(table_defects(&homed), []);
        let away = [
            entry(picture, shared::INSERT, Home::ContextPanel),
            entry(pen, shared::TOOL, Home::StatusBar),
            entry(bold, FORMAT, Home::CreationBar),
        ];
        assert_eq!(
            table_defects(&away),
            [
                TableDefect::HomedAway(picture, Home::ContextPanel),
                TableDefect::HomedAway(pen, Home::StatusBar),
                TableDefect::CreatesNothing(bold),
            ]
        );
    }

    /// A whole table has no defect, and each part of a description that goes
    /// missing is named (`UI-THREAD-019`, `UI-THREAD-037`).
    #[test]
    fn a_table_names_each_missing_part_of_a_description() {
        assert_eq!(table_defects(COMMANDS), []);
        assert_eq!(table_defects(EDITING), []);

        let bold = StaticKey::<Commands>::new("prose.format.bold");
        let other = StaticKey::<Commands>::new("prose.format.other");
        const CHORD: &[KeyBinding] = &[KeyBinding::primary(KeyChar::B)];
        let broken = [
            Command {
                id: bold,
                title: BLANK,
                icon: Some(StaticKey::<Icons>::new(" ")),
                trigger: Trigger::Chords,
                keybindings: CHORD,
                category: StaticKey::<Categories>::new(""),
                home: Home::ContextPanel,
                description: Some(BLANK_DESCRIPTION),
            },
            Command {
                id: other,
                title: ENGLISH_ONLY,
                icon: None,
                trigger: Trigger::Chords,
                keybindings: CHORD,
                category: FORMAT,
                home: Home::ContextPanel,
                description: None,
            },
            Command {
                id: bold,
                title: BOLD_TITLE,
                icon: None,
                trigger: Trigger::Chords,
                keybindings: &[],
                category: FORMAT,
                home: Home::ContextPanel,
                description: None,
            },
        ];
        assert_eq!(
            table_defects(&broken),
            [
                TableDefect::Unlabelled(bold, Locale::Fr),
                TableDefect::Unlabelled(bold, Locale::En),
                TableDefect::Ungrouped(bold),
                TableDefect::BlankIcon(bold),
                TableDefect::BlankDescription(bold, Locale::Fr),
                TableDefect::BlankDescription(bold, Locale::En),
                TableDefect::Unlabelled(other, Locale::Fr),
                TableDefect::SharedChord(KeyBinding::primary(KeyChar::B), bold, other),
                TableDefect::DescribedTwice(bold),
            ]
        );
    }

    #[test]
    fn both_redo_chords_reach_the_same_command() {
        let km = Keymap::from_commands([EDITING]);
        let redo = Some(StaticKey::<Commands>::new("prose.history.redo"));
        assert_eq!(km.resolve(KeyBinding::primary_shift(KeyChar::Z)), redo);
        assert_eq!(km.resolve(KeyBinding::primary(KeyChar::Y)), redo);
    }

    #[test]
    fn the_keymap_binds_no_browser_serviced_chord() {
        // The table declares the four clipboard chords, so a surface announces
        // them. The keymap resolves none, so the browser's own event stays the
        // one path (`UI-THREAD-011`, `CHROME-021`).
        let km = Keymap::from_commands([EDITING]);
        for chord in shared::COPY_CHORDS
            .iter()
            .chain(shared::PASTE_CHORDS)
            .chain(shared::PASTE_PLAIN_CHORDS)
        {
            assert_eq!(km.resolve(*chord), None, "{chord} must reach no command");
        }
        assert_eq!(km.len(), Count::of(shared::REDO_CHORDS.len()));
    }

    #[test]
    fn a_command_announces_the_first_chord_it_declares() {
        let redo = find(EDITING, StaticKey::<Commands>::new("prose.history.redo")).unwrap();
        assert_eq!(redo.chord(), Some(KeyBinding::primary_shift(KeyChar::Z)));
        let bold = find(COMMANDS, StaticKey::<Commands>::new("prose.format.bold")).unwrap();
        assert_eq!(bold.chord(), Some(KeyBinding::primary(KeyChar::B)));
    }

    #[test]
    fn command_state_default_is_enabled_visible_untoggled() {
        let s = CommandState::default();
        assert_eq!(s.enabled, ambre_core::Availability::Enabled);
        assert_eq!(s.visible, Listing::Listed);
        assert_eq!(s.toggled, ambre_core::Toggle::Off);
    }

    const T: crate::TitleWords = crate::TitleWords { en: "x", fr: "x" };

    const BOLD: StaticKey<Commands> = StaticKey::<Commands>::new("t.bold");
    const SAVE: StaticKey<Commands> = StaticKey::<Commands>::new("t.save");
    const FILL: StaticKey<Properties> = StaticKey::<Properties>::new("t.fill");

    const TABLE: &[Command] = &[
        Command {
            id: BOLD,
            title: T,
            icon: None,
            trigger: Trigger::Chords,
            keybindings: &[],
            category: StaticKey::<Categories>::new("format"),
            home: Home::ContextPanel,
            description: None,
        },
        Command {
            id: SAVE,
            title: T,
            icon: None,
            trigger: Trigger::Chords,
            keybindings: &[],
            category: StaticKey::<Categories>::new("file"),
            home: Home::AmbreMenu,
            description: None,
        },
    ];

    const PROPS: &[Property] = &[Property {
        id: FILL,
        title: T,
        icon: None,
    }];

    #[test]
    fn a_bar_of_panel_commands_and_properties_has_no_defect() {
        let bar = [Reach::Command(BOLD), Reach::Property(FILL)];
        assert!(bar_defects(&bar, TABLE, PROPS).is_empty());
    }

    #[test]
    fn a_bar_refuses_the_clipboard_and_a_command_of_another_home() {
        let bar = [Reach::Command(shared::COPY), Reach::Command(SAVE)];
        assert_eq!(
            bar_defects(&bar, TABLE, PROPS),
            vec![
                ReachDefect::ClipboardInBar(shared::COPY),
                ReachDefect::NotPanelHomed(SAVE, Home::AmbreMenu),
            ]
        );
    }

    #[test]
    fn a_menu_opens_on_cut_copy_paste_then_reaches_the_panel_alone() {
        let mut menu = MENU_CLIPBOARD.to_vec();
        menu.push(Reach::Command(BOLD));
        assert!(menu_defects(&menu, TABLE, PROPS).is_empty());
        // A menu that shows copy and paste alone keeps them first.
        let locked = [
            Reach::Command(shared::COPY),
            Reach::Command(shared::PASTE),
            Reach::Command(BOLD),
        ];
        assert!(menu_defects(&locked, TABLE, PROPS).is_empty());
        let late = [Reach::Command(BOLD), Reach::Command(shared::PASTE)];
        assert_eq!(
            menu_defects(&late, TABLE, PROPS),
            vec![ReachDefect::ClipboardNotFirst]
        );
        let swapped = [
            Reach::Command(shared::COPY),
            Reach::Command(shared::CUT),
            Reach::Command(shared::PASTE),
            Reach::Command(SAVE),
        ];
        assert_eq!(
            menu_defects(&swapped, TABLE, PROPS),
            vec![
                ReachDefect::ClipboardNotFirst,
                ReachDefect::NotPanelHomed(SAVE, Home::AmbreMenu),
            ]
        );
    }

    #[test]
    fn a_reach_marker_reads_back_as_its_entry_alone() {
        let cmd = Reach::Command(BOLD);
        let prop = Reach::Property(FILL);
        assert!(cmd.matches_marker(&cmd.marker()));
        assert!(prop.matches_marker(&prop.marker()));
        assert!(!cmd.matches_marker(&prop.marker()));
        assert!(
            !Reach::Property(StaticKey::<Properties>::new("t.bold")).matches_marker(&cmd.marker())
        );
    }
}
