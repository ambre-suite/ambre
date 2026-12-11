//! Murmure's command registry: one `Command` per shortcut the shell routes
//! (the Murmure keyboard spec, `UI-THREAD-019`).
//!
//! A key inside a conversation, such as the up arrow of an empty composer, is
//! the message region's. The region holds the focus it needs. The find chord opens the search of Murmure, as it opens the find of the
//! other applications.
//!
//! The actions of a message are commands of the same table, with no chord
//! (`MURMURE-419`). The menu of a message offers the ones its target allows.
use ambre_commands::{
    Command, FunctionKey, Home, Key, KeyBinding, KeyChar, Keymap, Locale, ModifierKeys,
};
use ambre_core::{Categories, Commands, StaticKey};

/// The commands of a call, their titles and their verbs.
mod call;
/// The actions of a message, the menu and what each leaves pending.
mod message;

pub use call::{
    ACCEPT, ACCEPT_COMMAND, BACK_TO_CALL, BACK_TO_CALL_COMMAND, CAMERA_OFF, CAMERA_OFF_COMMAND,
    CAMERA_ON, CAMERA_ON_COMMAND, DECLINE, DECLINE_COMMAND, DEVICES, DEVICES_COMMAND, FILL,
    FILL_COMMAND, HANG_UP, HANG_UP_COMMAND, MUTE, MUTE_COMMAND, NEXT_PAGE, NEXT_PAGE_COMMAND,
    PARTICIPANTS, PARTICIPANTS_COMMAND, PIN, PIN_COMMAND, PREVIOUS_PAGE, PREVIOUS_PAGE_COMMAND,
    SHARE_SCREEN, SHARE_SCREEN_COMMAND, SHRINK, SHRINK_COMMAND, START_CALL, START_CALL_COMMAND,
    STOP_SHARING, STOP_SHARING_COMMAND, UNMUTE, UNMUTE_COMMAND, UNPIN, UNPIN_COMMAND, call_command,
    call_verb, pin_command,
};
pub use message::{
    AskedAll, FromThread, MessageAction, MessageTarget, PendingDelete, PendingEdit,
    PendingReaction, Picking, Writer, asked_all_title, message_action, message_actions,
};

/// Commands that belong to the application shell rather than a channel.
const GENERAL: StaticKey<Categories> = StaticKey::<Categories>::new("general");
/// Moving from one channel to another.
const NAVIGATE: StaticKey<Categories> = StaticKey::<Categories>::new("navigate");
/// The read state of the channels.
const UNREAD: StaticKey<Categories> = StaticKey::<Categories>::new("unread");
/// Finding a message by its words.
const SEARCH_CATEGORY: StaticKey<Categories> = StaticKey::<Categories>::new("search");
/// The actions of one message, offered in its floating menu.
const MESSAGE: StaticKey<Categories> = StaticKey::<Categories>::new("message");

/// Open the command palette, channels first: a UI-only intent the shell
/// intercepts (`CHROME-008`).
pub const PALETTE: StaticKey<Commands> = StaticKey::<Commands>::new("murmure.palette.open");
/// Open the next channel with activity, in sidebar order.
pub const NEXT_ACTIVITY: StaticKey<Commands> =
    StaticKey::<Commands>::new("murmure.navigate.next_activity");
/// Open the previous channel with activity, in sidebar order.
pub const PREVIOUS_ACTIVITY: StaticKey<Commands> =
    StaticKey::<Commands>::new("murmure.navigate.previous_activity");
/// Mark every channel of the user read (the Murmure unread spec).
pub const MARK_ALL_READ: StaticKey<Commands> =
    StaticKey::<Commands>::new("murmure.unread.mark_all_read");
/// Open the search over the loaded segments, on the find chord of every
/// application (the Murmure search spec).
pub const SEARCH: StaticKey<Commands> = StaticKey::<Commands>::new("murmure.search.open");
/// Open the thread of the message the actions are open on.
pub const REPLY: StaticKey<Commands> = StaticKey::<Commands>::new("murmure.message.reply");
/// Show the channel unread from the message on (the Murmure unread spec).
pub const MARK_UNREAD: StaticKey<Commands> =
    StaticKey::<Commands>::new("murmure.message.mark_unread");
/// Put the text of the message on the clipboard.
pub const COPY_TEXT: StaticKey<Commands> = StaticKey::<Commands>::new("murmure.message.copy_text");
/// Load a message of the member into the composer, to send it edited
/// (`MURMURE-203`).
pub const EDIT: StaticKey<Commands> = StaticKey::<Commands>::new("murmure.message.edit");
/// Delete a message of the member, once a dialog confirms it (`MURMURE-512`).
pub const DELETE: StaticKey<Commands> = StaticKey::<Commands>::new("murmure.message.delete");
/// Open the emoji picker on the message, to react with the emoji picked
/// (`MURMURE-140`).
pub const REACT: StaticKey<Commands> = StaticKey::<Commands>::new("murmure.message.react");
/// Join the call of a call message (`MURMURE-411`).
pub const JOIN_CALL: StaticKey<Commands> = StaticKey::<Commands>::new("murmure.message.join_call");
/// Open the list of the keys Murmure takes (`MURMURE-540`).
pub const KEYS: StaticKey<Commands> = StaticKey::<Commands>::new("murmure.general.keys");

/// The modifiers of the chord of each space of the switcher, with the digit of its rank. This
/// is the one place the chord is chosen. The browser takes Ctrl and a digit (`MURMURE-171`).
/// The switcher and the list of keys show each chord as the command table states it.
pub const SPACE_MODIFIERS: ambre_core::Flags<ModifierKeys> = ModifierKeys::ALT_SHIFT;

/// The chord of the command `id`, as the command table states it: its first binding.
#[must_use]
pub fn chord_of(id: StaticKey<Commands>) -> Option<KeyBinding> {
    COMMANDS
        .iter()
        .find(|c| c.id == id)
        .and_then(|c| c.keybindings.first().copied())
}

/// Show the space of each rank of the switcher, the first nine (`MURMURE-712`).
pub const SHOW_SPACE: [StaticKey<Commands>; 9] = [
    StaticKey::<Commands>::new("murmure.navigate.space_1"),
    StaticKey::<Commands>::new("murmure.navigate.space_2"),
    StaticKey::<Commands>::new("murmure.navigate.space_3"),
    StaticKey::<Commands>::new("murmure.navigate.space_4"),
    StaticKey::<Commands>::new("murmure.navigate.space_5"),
    StaticKey::<Commands>::new("murmure.navigate.space_6"),
    StaticKey::<Commands>::new("murmure.navigate.space_7"),
    StaticKey::<Commands>::new("murmure.navigate.space_8"),
    StaticKey::<Commands>::new("murmure.navigate.space_9"),
];

const SHOW_SPACE_1_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Show space 1",
    fr: "Afficher l'espace 1",
};
const SHOW_SPACE_2_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Show space 2",
    fr: "Afficher l'espace 2",
};
const SHOW_SPACE_3_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Show space 3",
    fr: "Afficher l'espace 3",
};
const SHOW_SPACE_4_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Show space 4",
    fr: "Afficher l'espace 4",
};
const SHOW_SPACE_5_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Show space 5",
    fr: "Afficher l'espace 5",
};
const SHOW_SPACE_6_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Show space 6",
    fr: "Afficher l'espace 6",
};
const SHOW_SPACE_7_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Show space 7",
    fr: "Afficher l'espace 7",
};
const SHOW_SPACE_8_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Show space 8",
    fr: "Afficher l'espace 8",
};
const SHOW_SPACE_9_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Show space 9",
    fr: "Afficher l'espace 9",
};

const PALETTE_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Command palette",
    fr: "Palette de commandes",
};

const NEXT_ACTIVITY_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Next channel with activity",
    fr: "Canal actif suivant",
};

const PREVIOUS_ACTIVITY_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Previous channel with activity",
    fr: "Canal actif pr\u{e9}c\u{e9}dent",
};

const MARK_ALL_READ_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Mark everything read",
    fr: "Tout marquer comme lu",
};

pub(crate) const SEARCH_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Search messages",
    fr: "Rechercher dans les messages",
};

const REPLY_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Reply in thread",
    fr: "R\u{e9}pondre dans le fil",
};

const MARK_UNREAD_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Mark unread",
    fr: "Marquer comme non lu",
};

const REACT_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Add reaction",
    fr: "Ajouter une r\u{e9}action",
};

const COPY_TEXT_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Copy text",
    fr: "Copier le texte",
};

const EDIT_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Edit message",
    fr: "Modifier le message",
};

pub(crate) const DELETE_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Delete message",
    fr: "Supprimer le message",
};

const JOIN_CALL_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Join call",
    fr: "Rejoindre l'appel",
};

pub(crate) const KEYS_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Keyboard shortcuts",
    fr: "Raccourcis clavier",
};

/// Every command Murmure contributes, described once.
pub const COMMANDS: &[Command] = &[
    Command {
        id: PALETTE,
        title: PALETTE_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::primary(KeyChar::K)],
        category: GENERAL,
        home: Home::AmbreMenu,
        description: None,
    },
    Command {
        id: NEXT_ACTIVITY,
        title: NEXT_ACTIVITY_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::new(ModifierKeys::ALT_SHIFT, Key::ArrowDown)],
        category: NAVIGATE,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: PREVIOUS_ACTIVITY,
        title: PREVIOUS_ACTIVITY_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::new(ModifierKeys::ALT_SHIFT, Key::ArrowUp)],
        category: NAVIGATE,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: MARK_ALL_READ,
        title: MARK_ALL_READ_TITLE,
        icon: None,
        // Not Shift+Escape: Chrome opens its task manager on it, and the
        // page never sees the key.
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::new(
            ModifierKeys::ALT_SHIFT,
            Key::Char(KeyChar::A),
        )],
        category: UNREAD,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: SEARCH,
        title: SEARCH_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::primary(KeyChar::F)],
        category: SEARCH_CATEGORY,
        home: Home::ContextPanel,
        description: None,
    },
    // No chord: the keymap matches the character a key types, and Ctrl+/
    // needs Shift on a French keyboard. The palette reaches it.
    Command {
        id: KEYS,
        title: KEYS_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: GENERAL,
        home: Home::AvatarMenu,
        description: None,
    },
    // The actions of a message take no chord: a chord needs a message to
    // act on, and the keyboard reaches them through the focused one.
    Command {
        id: JOIN_CALL,
        title: JOIN_CALL_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: MESSAGE,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: REPLY,
        title: REPLY_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: MESSAGE,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: REACT,
        title: REACT_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: MESSAGE,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: MARK_UNREAD,
        title: MARK_UNREAD_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: MESSAGE,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: COPY_TEXT,
        title: COPY_TEXT_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: MESSAGE,
        home: Home::ContextMenu,
        description: None,
    },
    Command {
        id: EDIT,
        title: EDIT_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: MESSAGE,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: DELETE,
        title: DELETE_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: MESSAGE,
        home: Home::ContextPanel,
        description: None,
    },
    // The space of each rank of the switcher, on Alt+Shift and its digit: the browser takes
    // Ctrl and a digit (the Murmure keyboard spec, `MURMURE-171`). The shell reads the digit
    // from the key, so a French keyboard reaches it too.
    Command {
        id: SHOW_SPACE[0],
        title: SHOW_SPACE_1_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::new(
            SPACE_MODIFIERS,
            Key::Char(KeyChar::new('1')),
        )],
        category: NAVIGATE,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: SHOW_SPACE[1],
        title: SHOW_SPACE_2_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::new(
            SPACE_MODIFIERS,
            Key::Char(KeyChar::new('2')),
        )],
        category: NAVIGATE,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: SHOW_SPACE[2],
        title: SHOW_SPACE_3_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::new(
            SPACE_MODIFIERS,
            Key::Char(KeyChar::new('3')),
        )],
        category: NAVIGATE,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: SHOW_SPACE[3],
        title: SHOW_SPACE_4_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::new(
            SPACE_MODIFIERS,
            Key::Char(KeyChar::new('4')),
        )],
        category: NAVIGATE,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: SHOW_SPACE[4],
        title: SHOW_SPACE_5_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::new(
            SPACE_MODIFIERS,
            Key::Char(KeyChar::new('5')),
        )],
        category: NAVIGATE,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: SHOW_SPACE[5],
        title: SHOW_SPACE_6_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::new(
            SPACE_MODIFIERS,
            Key::Char(KeyChar::new('6')),
        )],
        category: NAVIGATE,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: SHOW_SPACE[6],
        title: SHOW_SPACE_7_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::new(
            SPACE_MODIFIERS,
            Key::Char(KeyChar::new('7')),
        )],
        category: NAVIGATE,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: SHOW_SPACE[7],
        title: SHOW_SPACE_8_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::new(
            SPACE_MODIFIERS,
            Key::Char(KeyChar::new('8')),
        )],
        category: NAVIGATE,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: SHOW_SPACE[8],
        title: SHOW_SPACE_9_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::new(
            SPACE_MODIFIERS,
            Key::Char(KeyChar::new('9')),
        )],
        category: NAVIGATE,
        home: Home::ContextPanel,
        description: None,
    },
    // The verbs on the call take no chord: a chord would act on a call the page may not hold.
    START_CALL_COMMAND,
    MUTE_COMMAND,
    UNMUTE_COMMAND,
    CAMERA_ON_COMMAND,
    CAMERA_OFF_COMMAND,
    SHARE_SCREEN_COMMAND,
    STOP_SHARING_COMMAND,
    FILL_COMMAND,
    SHRINK_COMMAND,
    PARTICIPANTS_COMMAND,
    DEVICES_COMMAND,
    PREVIOUS_PAGE_COMMAND,
    NEXT_PAGE_COMMAND,
    BACK_TO_CALL_COMMAND,
    HANG_UP_COMMAND,
    ACCEPT_COMMAND,
    DECLINE_COMMAND,
    PIN_COMMAND,
    UNPIN_COMMAND,
];

/// Bind every chord of the table: the shell routes each one.
pub fn bind_keys(keymap: &mut Keymap) {
    keymap.bind_table(COMMANDS);
}

/// Where a key of the list acts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyPlace {
    /// Anywhere in Murmure: a chord of the command table.
    Anywhere,
    /// The message list of a channel.
    List,
    /// The message list of a thread.
    ThreadList,
    /// The composer of a channel or of a thread.
    Composer,
    /// The composer of a thread alone.
    ThreadComposer,
}

impl KeyPlace {
    /// The words the list shows for the place.
    pub fn words(self) -> &'static str {
        match self {
            Self::Anywhere => ambre_commands::tr!("Anywhere", "Partout"),
            Self::List => ambre_commands::tr!("The message list", "La liste des messages"),
            Self::ThreadList => ambre_commands::tr!("The list of a thread", "La liste d'un fil"),
            Self::Composer => ambre_commands::tr!("The composer", "La zone de saisie"),
            Self::ThreadComposer => {
                ambre_commands::tr!("The composer of a thread", "La zone de saisie d'un fil")
            }
        }
    }
}

/// One key a region takes, which the shell never sees.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegionKey {
    /// The key and its modifiers.
    pub keys: KeyBinding,
    /// What it does.
    pub action: ambre_commands::TitleWords,
    /// Where it acts.
    pub place: KeyPlace,
}

const fn region_key(
    keys: KeyBinding,
    action: ambre_commands::TitleWords,
    place: KeyPlace,
) -> RegionKey {
    RegionKey {
        keys,
        action,
        place,
    }
}

/// The key that, with the primary modifier, opens the emoji picker on the
/// composer (`MURMURE-139`).
pub const EMOJI_KEY: KeyBinding = KeyBinding::primary(KeyChar::new(';'));

/// The keys inside a conversation, one row each (the Murmure keyboard spec).
pub const REGION_KEYS: &[RegionKey] = &[
    region_key(
        KeyBinding::shift(Key::PageUp),
        ambre_commands::words!(
            "Jump to the first unread message",
            "Aller au premier message non lu"
        ),
        KeyPlace::List,
    ),
    region_key(
        KeyBinding::new(ModifierKeys::NONE, Key::Escape),
        ambre_commands::words!("Mark the channel read", "Marquer le canal comme lu"),
        KeyPlace::List,
    ),
    region_key(
        KeyBinding::new(ModifierKeys::NONE, Key::Escape),
        ambre_commands::words!("Close the thread", "Fermer le fil"),
        KeyPlace::ThreadList,
    ),
    region_key(
        KeyBinding::shift(Key::F(FunctionKey::F10)),
        ambre_commands::words!(
            "Open the actions of the focused message",
            "Ouvrir les actions du message s\u{e9}lectionn\u{e9}"
        ),
        KeyPlace::List,
    ),
    region_key(
        KeyBinding::new(ModifierKeys::NONE, Key::Enter),
        ambre_commands::words!("Send", "Envoyer"),
        KeyPlace::Composer,
    ),
    region_key(
        KeyBinding::shift(Key::Enter),
        ambre_commands::words!("Break the line", "Aller \u{e0} la ligne"),
        KeyPlace::Composer,
    ),
    region_key(
        KeyBinding::new(ModifierKeys::NONE, Key::ArrowUp),
        ambre_commands::words!(
            "Edit your last message, from an empty composer",
            "Modifier votre dernier message, depuis une zone de saisie vide"
        ),
        KeyPlace::Composer,
    ),
    region_key(
        KeyBinding::new(ModifierKeys::NONE, Key::Escape),
        ambre_commands::words!("Cancel the edit", "Annuler la modification"),
        KeyPlace::Composer,
    ),
    // Unshifted on a QWERTY and on a French keyboard alike, and a chord no
    // browser services.
    region_key(
        EMOJI_KEY,
        ambre_commands::words!("Insert an emoji", "Ins\u{e9}rer un emoji"),
        KeyPlace::Composer,
    ),
    region_key(
        KeyBinding::new(ModifierKeys::ALT, Key::Enter),
        ambre_commands::words!(
            "Also send the reply to the channel",
            "Envoyer aussi la r\u{e9}ponse dans le canal"
        ),
        KeyPlace::ThreadComposer,
    ),
];

/// One row of the list of keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyRow {
    /// The key and its modifiers.
    pub keys: KeyBinding,
    /// What it does.
    pub action: String,
    /// Where it acts.
    pub place: KeyPlace,
}

/// The list of keys: each chord of the command table, then each key of a
/// conversation (`MURMURE-540`). Both come from their one table.
pub fn key_list(locale: &Locale) -> Vec<KeyRow> {
    let chords = COMMANDS.iter().flat_map(|command| {
        command.keybindings.iter().map(|keys| KeyRow {
            keys: *keys,
            action: command.title.pick(locale).into_string(),
            place: KeyPlace::Anywhere,
        })
    });
    let region = REGION_KEYS.iter().map(|key| KeyRow {
        keys: key.keys,
        action: key.action.pick(locale).into_string(),
        place: key.place,
    });
    chords.chain(region).collect()
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "commands_tests.rs"]
mod tests;
