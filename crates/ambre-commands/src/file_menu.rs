//! The File menu every application lays out, and its check against a command
//! table.

use super::*;
use ambre_core::{Commands, StaticKey};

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
    /// The command that opens the find panel, which the menu lists on a phone
    /// alone: a phone has no chord (`CHROME-703`).
    pub find: StaticKey<Commands>,
    /// The rows of the Export submenu, in order (`CHROME-300`, `CHROME-301`).
    pub exports: &'static [ExportRow],
    /// The commands on the file that no entry shows: the `.ambre` save and
    /// the import of one format. The palette reaches each (`CHROME-307`).
    pub palette_only: &'static [StaticKey<Commands>],
    /// The commands on the view the menu lists right after Print.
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
