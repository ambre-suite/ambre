//! The commands of the block that holds the focus, which its context menu
//! lists: a table of contents or a picture
//! (`features/ambre-spec-prose-table-of-contents.md section 4`). The
//! panel holds the control of each setting (`CHROME-208`).

use ambre_commands::{Command, Home, Key, KeyBinding, ModifierKeys};
use ambre_core::{Commands, Icons, StaticKey};

/// Go to the levels of the table of contents, in the panel.
pub const CONTENTS_LEVELS: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.contents.levels");
/// Show or hide the numbers of the table of contents.
pub const CONTENTS_NUMBERS: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.contents.numbers");
/// Delete the table of contents.
pub const CONTENTS_DELETE: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.contents.delete");
/// Go to the alternative text of the picture, in the panel.
pub const PICTURE_ALT: StaticKey<Commands> = StaticKey::<Commands>::new("prose.picture.alt");
/// Go to the caption of the picture, in the panel.
pub const PICTURE_CAPTION: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.picture.caption");
/// Put the text beside the selected picture, or back under it.
pub const PICTURE_BESIDE: StaticKey<Commands> = StaticKey::<Commands>::new("prose.picture.beside");
/// Delete the selected picture.
pub const PICTURE_DELETE: StaticKey<Commands> = StaticKey::<Commands>::new("prose.picture.delete");

/// Move the block of the caret, or those of the selection, up one place.
pub const MOVE_UP: StaticKey<Commands> = StaticKey::<Commands>::new("prose.block.up");
/// Move the block of the caret, or those of the selection, down one place.
pub const MOVE_DOWN: StaticKey<Commands> = StaticKey::<Commands>::new("prose.block.down");

/// Delete the block of the caret, or those of the selection.
pub const DELETE_BLOCK: StaticKey<Commands> = StaticKey::<Commands>::new("prose.block.delete");

/// The entries of the menu of a block, which its handle opens
/// (`PROSE-UI-714`).
pub const BLOCK_MENU: [StaticKey<Commands>; 4] = [MOVE_UP, MOVE_DOWN, super::COPY, DELETE_BLOCK];

/// The way `id` moves the blocks, if it moves any (`PROSE-UI-700`).
#[must_use]
pub fn move_step(id: StaticKey<Commands>) -> Option<crate::message::MoveStep> {
    match id {
        MOVE_UP => Some(crate::message::MoveStep::Up),
        MOVE_DOWN => Some(crate::message::MoveStep::Down),
        _ => None,
    }
}

/// The entry of [`MOVE_UP`]. The Actions section of the panel holds it.
pub(super) const MOVE_UP_ENTRY: Command = Command {
    keybindings: &[KeyBinding::new(ModifierKeys::ALT_SHIFT, Key::ArrowUp)],
    home: Home::ContextPanel,
    ..entry(
        MOVE_UP,
        ambre_commands::words!("Move up"),
        StaticKey::<Icons>::new("block-up"),
    )
};
/// The entry of [`MOVE_DOWN`], beside it.
pub(super) const MOVE_DOWN_ENTRY: Command = Command {
    keybindings: &[KeyBinding::new(ModifierKeys::ALT_SHIFT, Key::ArrowDown)],
    home: Home::ContextPanel,
    ..entry(
        MOVE_DOWN,
        ambre_commands::words!("Move down"),
        StaticKey::<Icons>::new("block-down"),
    )
};

/// The entry of [`DELETE_BLOCK`].
pub(super) const DELETE_BLOCK_ENTRY: Command = entry(
    DELETE_BLOCK,
    ambre_commands::words!("Delete block"),
    StaticKey::<Icons>::new("table-remove"),
);

/// A command of a block menu, with its title and its icon.
const fn entry(
    id: StaticKey<Commands>,
    title: ambre_commands::TitleWords,
    icon: StaticKey<Icons>,
) -> Command {
    Command {
        id,
        title,
        icon: Some(icon),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: super::ids::FORMAT,
        home: Home::ContextMenu,
        description: None,
    }
}

/// The entry of [`CONTENTS_LEVELS`].
pub(super) const CONTENTS_LEVELS_ENTRY: Command = entry(
    CONTENTS_LEVELS,
    ambre_commands::words!("Levels of the table of contents"),
    StaticKey::<Icons>::new("contents"),
);
/// The entry of [`CONTENTS_NUMBERS`].
pub(super) const CONTENTS_NUMBERS_ENTRY: Command = entry(
    CONTENTS_NUMBERS,
    ambre_commands::words!("Show or hide the numbers"),
    StaticKey::<Icons>::new("contents-numbers"),
);
/// The entry of [`CONTENTS_DELETE`].
pub(super) const CONTENTS_DELETE_ENTRY: Command = entry(
    CONTENTS_DELETE,
    ambre_commands::words!("Delete table of contents"),
    StaticKey::<Icons>::new("table-remove"),
);

/// The entries of the context menu over a table of contents, after the
/// clipboard (`PROSE-UI-640`).
pub const CONTENTS_MENU: [StaticKey<Commands>; 3] =
    [CONTENTS_LEVELS, CONTENTS_NUMBERS, CONTENTS_DELETE];

/// The entry of [`PICTURE_ALT`].
pub(super) const PICTURE_ALT_ENTRY: Command = entry(
    PICTURE_ALT,
    ambre_commands::words!("Alternative text..."),
    StaticKey::<Icons>::new("picture-alt"),
);
/// The entry of [`PICTURE_CAPTION`].
pub(super) const PICTURE_CAPTION_ENTRY: Command = entry(
    PICTURE_CAPTION,
    ambre_commands::words!("Caption..."),
    StaticKey::<Icons>::new("picture-caption"),
);
/// The entry of [`PICTURE_BESIDE`].
pub(super) const PICTURE_BESIDE_ENTRY: Command = entry(
    PICTURE_BESIDE,
    ambre_commands::words!("Text beside or under"),
    StaticKey::<Icons>::new("picture-beside"),
);
/// The entry of [`PICTURE_DELETE`].
///
/// The view answers the key itself while a picture is selected, so the shell
/// binds none. The row shows it as the clipboard rows show theirs.
pub(super) const PICTURE_DELETE_ENTRY: Command = Command {
    keybindings: &[KeyBinding::new(ModifierKeys::NONE, Key::Delete)],
    ..entry(
        PICTURE_DELETE,
        ambre_commands::words!("Delete picture"),
        StaticKey::<Icons>::new("table-remove"),
    )
};

/// The entries of the context menu over the selected picture, after the
/// clipboard (`PROSE-UI-645`).
pub const PICTURE_MENU: [StaticKey<Commands>; 4] =
    [PICTURE_BESIDE, PICTURE_ALT, PICTURE_CAPTION, PICTURE_DELETE];
