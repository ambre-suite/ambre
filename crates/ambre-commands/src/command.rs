//! A command of the registry: its words, its home, its runtime state and the
//! checks of a command table.

use super::*;
use ambre_core::{Categories, Commands, Icons, StaticKey};
use std::collections::HashMap;
use std::hash::Hash;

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
