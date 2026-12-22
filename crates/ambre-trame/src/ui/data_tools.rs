// ambre-trame/src/ui/data_tools.rs
// ============================================================================
// What the context panel shows of the data rules. Pure, so the host tier
// reads it.
//
// It covers the validation and the conditional formats of the selection,
// the "+" row and the filter views.
//
// A section of data shows only when the selection holds a rule, as Google
// Sheets shows its side panels. The "+" row before the sheet section opens
// the missing ones empty, and a new selection closes them again. The rule
// itself lives in the document; the panel reads it from the `DataRules`
// answer of the Logic thread (`TRAME-FEAT-117`, `TRAME-FEAT-118`).
// ============================================================================

use ambre_commands::TitleWords;
use ambre_core::{Commands, PanelSections, Rgb, StaticKey};

use super::commands as cmd;
use super::panel;
use crate::message::{
    CondFormatEntry, CondFormatKind, CondStyle, ListArrow, RuleScope, ValidationEntry,
    ValidationKind, Weight,
};

pub use super::panel::{COND_FORMATS, VALIDATION};

ambre_core::define_flag! {
    /// Whether the active cell holds a comment thread, which shows the
    /// comments section (`CHROME-436`).
    pub enum ThreadHere {
        /// The cell holds no thread.
        Absent,
        /// The cell holds a thread, open or resolved.
        Present,
    }
}

/// What the Logic thread last answered of the data rules over the
/// selection, and the scope the panel asked for.
#[derive(Debug, Clone, Default)]
pub struct SelectionRules {
    /// The validation whose range meets the selection.
    pub validation: Option<ValidationEntry>,
    /// The conditional formats of `scope`.
    pub cond_formats: Vec<CondFormatEntry>,
    /// Whether the active cell shows the arrow of a list.
    pub list_arrow: ListArrow,
    /// The rules the conditional section lists: of the selection or of the
    /// sheet.
    pub scope: RuleScope,
    /// The sheet the rules are of, once the Logic thread answered.
    pub sheet_id: Option<ambre_core::Id<ambre_core::id::Sheet>>,
    /// The live rectangle of the selection, which a new rule covers.
    pub selection: Option<ambre_bus::CellRect>,
}

/// The sections the panel shows, in the order of [`panel::SECTIONS`]
/// (`CHROME-436`, `TRAME-UI-249`).
///
/// `opened` holds the sections the "+" row or the cell menu opened empty
/// since the selection last changed. The validation section shows over a
/// rule or when opened. The conditional section shows over a format or
/// when opened. It also stays while it lists the rules of the sheet, so its
/// scope can be switched back. The comments show over a thread or when
/// opened.
pub fn sections(
    rules: &SelectionRules,
    thread: ThreadHere,
    opened: &[StaticKey<PanelSections>],
) -> Vec<StaticKey<PanelSections>> {
    panel::SECTIONS
        .into_iter()
        .filter(|&key| {
            opened.contains(&key)
                || match key {
                    VALIDATION => rules.validation.is_some(),
                    COND_FORMATS => {
                        !rules.cond_formats.is_empty() || rules.scope == RuleScope::Sheet
                    }
                    panel::COMMENTS => thread == ThreadHere::Present,
                    _ => true,
                }
        })
        .collect()
}

/// The entries of the "+" row: one per section of [`ADDABLE`] the panel
/// does not show (`TRAME-UI-250`). Each is also an entry of the cell menu.
pub fn add_offers(shown: &[StaticKey<PanelSections>]) -> Vec<StaticKey<Commands>> {
    ADDABLE
        .into_iter()
        .filter(|(section, _)| !shown.contains(section))
        .map(|(_, command)| command)
        .collect()
}

/// The sections the "+" row opens empty, each with its command, in the
/// order the panel lays them.
pub const ADDABLE: [(StaticKey<PanelSections>, StaticKey<Commands>); 3] = [
    (VALIDATION, cmd::DATA_VALIDATION),
    (COND_FORMATS, cmd::COND_FORMAT),
    (panel::COMMENTS, cmd::COMMENT),
];

/// The section a command of the "+" row or of the cell menu opens.
pub fn section_of(command: StaticKey<Commands>) -> Option<StaticKey<PanelSections>> {
    ADDABLE
        .into_iter()
        .find(|&(_, c)| c == command)
        .map(|(section, _)| section)
}

pub use crate::message::RuleKind;

/// The kinds of validation, and their labels, in the order of the list
/// (`TRAME-UI-251`).
pub const RULE_KINDS: [(RuleKind, TitleWords); 6] = [
    (
        RuleKind::List,
        TitleWords {
            en: "List of values",
            fr: "Liste de valeurs",
        },
    ),
    (
        RuleKind::ListRange,
        TitleWords {
            en: "List from a range",
            fr: "Liste issue d'une plage",
        },
    ),
    (
        RuleKind::Number,
        TitleWords {
            en: "Number between",
            fr: "Nombre compris entre",
        },
    ),
    (
        RuleKind::Whole,
        TitleWords {
            en: "Whole number between",
            fr: "Nombre entier compris entre",
        },
    ),
    (
        RuleKind::TextLength,
        TitleWords {
            en: "Text length between",
            fr: "Longueur du texte comprise entre",
        },
    ),
    (
        RuleKind::Date,
        TitleWords {
            en: "Date between",
            fr: "Date comprise entre",
        },
    ),
];

/// The kind the list shows for a stored rule. A pattern and a formula are
/// refused at the store, so no stored rule lacks one.
pub fn rule_kind(kind: &ValidationKind) -> Option<RuleKind> {
    Some(match kind {
        ValidationKind::List(_) => RuleKind::List,
        ValidationKind::ListRange { .. } => RuleKind::ListRange,
        ValidationKind::NumberRange { .. } => RuleKind::Number,
        ValidationKind::NumberInteger { .. } => RuleKind::Whole,
        ValidationKind::TextLength { .. } => RuleKind::TextLength,
        ValidationKind::DateRange { .. } => RuleKind::Date,
        _ => return None,
    })
}

/// A condition the panel offers for a new conditional format, in the order
/// of its list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Condition {
    /// A number greater than the value.
    GreaterThan,
    /// A number less than the value.
    LessThan,
    /// A number between two values.
    Between,
    /// A value equal to the value.
    Equal,
    /// A text that contains the value.
    Contains,
    /// A text that starts with the value.
    StartsWith,
    /// An empty cell.
    IsEmpty,
    /// A cell that holds a value.
    IsNotEmpty,
    /// A cell that holds an error.
    IsError,
    /// A formula that holds true for the cell.
    Formula,
}

/// The conditions, and their labels, in the order of the list
/// (`TRAME-UI-252`). A colour scale, a data bar and a top rank come from
/// an Excel file. They show in the list of rules; the panel creates none.
pub const CONDITIONS: [(Condition, TitleWords); 10] = [
    (
        Condition::GreaterThan,
        TitleWords {
            en: "Greater than",
            fr: "Supérieur à",
        },
    ),
    (
        Condition::LessThan,
        TitleWords {
            en: "Less than",
            fr: "Inférieur à",
        },
    ),
    (
        Condition::Between,
        TitleWords {
            en: "Between",
            fr: "Compris entre",
        },
    ),
    (
        Condition::Equal,
        TitleWords {
            en: "Equal to",
            fr: "Égal à",
        },
    ),
    (
        Condition::Contains,
        TitleWords {
            en: "Text contains",
            fr: "Le texte contient",
        },
    ),
    (
        Condition::StartsWith,
        TitleWords {
            en: "Text starts with",
            fr: "Le texte commence par",
        },
    ),
    (
        Condition::IsEmpty,
        TitleWords {
            en: "Is empty",
            fr: "Est vide",
        },
    ),
    (
        Condition::IsNotEmpty,
        TitleWords {
            en: "Is not empty",
            fr: "N'est pas vide",
        },
    ),
    (
        Condition::IsError,
        TitleWords {
            en: "Is an error",
            fr: "Est une erreur",
        },
    ),
    (
        Condition::Formula,
        TitleWords {
            en: "Formula is",
            fr: "La formule est",
        },
    ),
];

impl Condition {
    /// How many values the condition reads: none, one or two.
    pub fn operands(self) -> usize {
        match self {
            Self::IsEmpty | Self::IsNotEmpty | Self::IsError => 0,
            Self::Between => 2,
            _ => 1,
        }
    }
}

/// The condition the list shows for a stored rule, or `None` for a rule the
/// panel cannot create (a scale, a bar, a rank).
pub fn condition(kind: &CondFormatKind) -> Option<Condition> {
    Some(match kind {
        CondFormatKind::GreaterThan(_) => Condition::GreaterThan,
        CondFormatKind::LessThan(_) => Condition::LessThan,
        CondFormatKind::Between { .. } => Condition::Between,
        CondFormatKind::Equal(_) => Condition::Equal,
        CondFormatKind::Contains(_) => Condition::Contains,
        CondFormatKind::StartsWith(_) => Condition::StartsWith,
        CondFormatKind::IsEmpty => Condition::IsEmpty,
        CondFormatKind::IsNotEmpty => Condition::IsNotEmpty,
        CondFormatKind::IsError => Condition::IsError,
        CondFormatKind::Formula(_) => Condition::Formula,
        _ => return None,
    })
}

/// The rule a condition and its typed values make, or `None` when a value
/// is missing. A formula is read as typed, its leading `=` included.
pub fn build_condition(condition: Condition, values: &[String]) -> Option<CondFormatKind> {
    let value = |at: usize| values.get(at).filter(|v| !v.trim().is_empty()).cloned();
    Some(match condition {
        Condition::GreaterThan => CondFormatKind::GreaterThan(value(0)?),
        Condition::LessThan => CondFormatKind::LessThan(value(0)?),
        Condition::Between => CondFormatKind::Between {
            low: value(0)?,
            high: value(1)?,
        },
        Condition::Equal => CondFormatKind::Equal(value(0)?),
        Condition::Contains => CondFormatKind::Contains(value(0)?),
        Condition::StartsWith => CondFormatKind::StartsWith(value(0)?),
        Condition::IsEmpty => CondFormatKind::IsEmpty,
        Condition::IsNotEmpty => CondFormatKind::IsNotEmpty,
        Condition::IsError => CondFormatKind::IsError,
        Condition::Formula => CondFormatKind::Formula(crate::message::CellText::<
            crate::message::SourceForm,
        >::new(value(0)?)),
    })
}

/// A style the panel offers before Custom, with its label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StylePreset {
    /// What the list shows.
    pub label: TitleWords,
    /// The style it writes.
    pub style: CondStyle,
}

/// Excel's presets, with its colours, so a workbook round-trips them
/// (`TRAME-UI-253`). The labels name no shade: a dark theme draws the text
/// light, and "dark red text" would then be false. Custom follows them in the
/// list and shows the fill, the text colour and the bold.
pub const STYLE_PRESETS: [StylePreset; 5] = [
    preset(
        TitleWords {
            en: "Red fill, red text",
            fr: "Fond rouge, texte rouge",
        },
        Some(Rgb::from_bits(0x9C_00_06)),
        Some(Rgb::from_bits(0xFF_C7_CE)),
        Weight::Regular,
    ),
    preset(
        TitleWords {
            en: "Yellow fill, yellow text",
            fr: "Fond jaune, texte jaune",
        },
        Some(Rgb::from_bits(0x9C_57_00)),
        Some(Rgb::from_bits(0xFF_EB_9C)),
        Weight::Regular,
    ),
    preset(
        TitleWords {
            en: "Green fill, green text",
            fr: "Fond vert, texte vert",
        },
        Some(Rgb::from_bits(0x00_61_00)),
        Some(Rgb::from_bits(0xC6_EF_CE)),
        Weight::Regular,
    ),
    preset(
        TitleWords {
            en: "Red text",
            fr: "Texte rouge",
        },
        Some(Rgb::from_bits(0x9C_00_06)),
        None,
        Weight::Regular,
    ),
    preset(
        TitleWords {
            en: "Bold",
            fr: "Gras",
        },
        None,
        None,
        Weight::Bold,
    ),
];

/// The preset a stored style matches, or `None` for a custom one.
pub fn preset_of(style: CondStyle) -> Option<usize> {
    STYLE_PRESETS.iter().position(|p| p.style == style)
}

/// A row of the style list of a new format: a preset, or Custom, whose
/// fill, text colour and weight the user picks (`TRAME-UI-258`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StyleChoice {
    /// One of Excel's presets.
    Preset(StylePreset),
    /// The style the custom controls hold.
    Custom,
}

impl StyleChoice {
    /// The rows of the style list: the presets, then Custom.
    pub fn all() -> impl Iterator<Item = Self> {
        STYLE_PRESETS
            .iter()
            .copied()
            .map(Self::Preset)
            .chain(std::iter::once(Self::Custom))
    }

    /// What the list shows for this row.
    pub fn label(self) -> TitleWords {
        match self {
            Self::Preset(p) => p.label,
            Self::Custom => TitleWords {
                en: "Custom",
                fr: "Personnalisé",
            },
        }
    }

    /// The style a new format takes from this row. A custom style that sets
    /// no field draws the cell as it is. So it gives no style, and the form
    /// writes no rule (`TRAME-UI-259`).
    pub fn style(self, custom: CondStyle) -> Option<CondStyle> {
        match self {
            Self::Preset(p) => Some(p.style),
            Self::Custom => {
                (custom.fg.is_some() || custom.bg.is_some() || custom.bold == Weight::Bold)
                    .then_some(custom)
            }
        }
    }
}

/// The commands of the filter views under the filter controls
/// (`TRAME-UI-254`). A sheet filtered for everyone offers to save its
/// filter as a view; an open view offers to close it.
pub fn filter_view_commands(filter: cmd::SheetFilter, view: ViewOpen) -> Vec<StaticKey<Commands>> {
    let mut shown = Vec::new();
    if view == ViewOpen::Open {
        shown.push(cmd::FILTER_VIEW_LEAVE);
    }
    if filter.is_filtered() {
        shown.push(cmd::FILTER_VIEW_SAVE);
    }
    shown
}

/// Whether the user has a filter view open on the active sheet.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ViewOpen {
    /// The sheet shows the filter everyone shares.
    #[default]
    Closed,
    /// The sheet shows a view of this user alone.
    Open,
}

/// A preset, as a constant.
const fn preset(label: TitleWords, fg: Option<Rgb>, bg: Option<Rgb>, bold: Weight) -> StylePreset {
    StylePreset {
        label,
        style: CondStyle { fg, bg, bold },
    }
}

/// The unit tests of the data tools module.
#[cfg(test)]
#[path = "data_tools_tests.rs"]
mod tests;
