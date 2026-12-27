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
/// Delete the selected picture.
pub const PICTURE_DELETE: StaticKey<Commands> = StaticKey::<Commands>::new("prose.picture.delete");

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
pub const PICTURE_MENU: [StaticKey<Commands>; 3] = [PICTURE_ALT, PICTURE_CAPTION, PICTURE_DELETE];
