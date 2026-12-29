//! What a bar or a menu reaches, a command or a property, and the checks of
//! each against its tables.

use super::*;
use ambre_core::{Commands, Icons, Properties, StaticKey};
use std::hash::Hash;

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
/// whose home is the context panel. A command of the creation bar joins them
/// when it makes its object from the selection, such as a chart of a range.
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
            .filter_map(|&entry| panel_defect(entry, commands, properties))
            .filter(|d| !matches!(d, ReachDefect::NotPanelHomed(_, Home::CreationBar))),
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
