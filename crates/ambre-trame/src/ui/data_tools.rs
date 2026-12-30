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
// answer of the Logic thread (`TRAME-FEAT-093`, `TRAME-FEAT-094`).
// ============================================================================

use ambre_commands::TitleWords;
use ambre_core::{Bounded, Commands, Count, PanelSections, Rgb, StaticKey};

use super::commands as cmd;
use super::names::NameList;
use super::panel;
use crate::message::{
    CondFormatEntry, CondFormatKind, CondStyle, ListArrow, Percent, Ranks, RuleScope,
    SheetProtections, TidyTool, ValidationEntry, ValidationKind, Weight,
};

pub use super::panel::{COND_FORMATS, NAMES, PROTECTIONS, VALIDATION};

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
    /// The protections of the sheet, and the members they may name.
    pub protections: SheetProtections,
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
/// (`CHROME-436`, `TRAME-UI-233`).
///
/// The pivot table is first, over one or while the user makes one.
///
/// `opened` holds the sections the "+" row or the cell menu opened empty
/// since the selection last changed. The validation section shows over a
/// rule or when opened. The conditional section shows over a format or
/// when opened. It also stays while it lists the rules of the sheet, so its
/// scope can be switched back. The protections show over a protected cell, and
/// the names over a named one, or when opened. The comments show over a thread or when
/// opened.
pub fn sections(
    rules: &SelectionRules,
    names: &NameList,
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
                    PROTECTIONS => rules.selection.is_some_and(|selection| {
                        rules
                            .protections
                            .entries
                            .iter()
                            .any(|p| p.range.overlaps(selection))
                    }),
                    NAMES => rules
                        .sheet_id
                        .as_ref()
                        .zip(rules.selection)
                        .is_some_and(|(sheet, selection)| names.meets(sheet, selection)),
                    panel::PIVOT | panel::DUPLICATES | panel::SPLIT => false,
                    panel::COMMENTS => thread == ThreadHere::Present,
                    _ => true,
                }
        })
        .collect()
}

/// The entries of the "+" row. A chart of the selection and a picture come
/// first, and always (`TRAME-UI-378`). Then comes one per section of [`ADDABLE`] the panel
/// does not show (`TRAME-UI-234`). Each is also an entry of the cell menu.
pub fn add_offers(shown: &[StaticKey<PanelSections>]) -> Vec<StaticKey<Commands>> {
    let sections = ADDABLE
        .into_iter()
        .filter(|(section, _)| !shown.contains(section))
        .map(|(_, command)| command);
    [cmd::INSERT_CHART, cmd::INSERT_PICTURE]
        .into_iter()
        .chain(sections)
        .collect()
}

/// The sections the "+" row opens empty, each with its command, in the
/// order the panel lays them.
pub const ADDABLE: [(StaticKey<PanelSections>, StaticKey<Commands>); 7] = [
    (VALIDATION, cmd::DATA_VALIDATION),
    (COND_FORMATS, cmd::COND_FORMAT),
    (PROTECTIONS, cmd::PROTECT),
    (NAMES, cmd::NAME_CELLS),
    (panel::DUPLICATES, cmd::REMOVE_DUPLICATES),
    (panel::SPLIT, cmd::SPLIT_TEXT),
    (panel::COMMENTS, cmd::COMMENT),
];

/// The section a command of the "+" row or of the cell menu opens.
pub fn section_of(command: StaticKey<Commands>) -> Option<StaticKey<PanelSections>> {
    ADDABLE
        .into_iter()
        .find(|&(_, c)| c == command)
        .map(|(section, _)| section)
}

/// The tool of `trame-tidy` whose section `command` opens.
pub fn tool_of(command: StaticKey<Commands>) -> Option<TidyTool> {
    match command {
        cmd::REMOVE_DUPLICATES => Some(TidyTool::Duplicates),
        cmd::SPLIT_TEXT => Some(TidyTool::Split),
        _ => None,
    }
}

pub use crate::message::RuleKind;

/// The kinds of validation, and their labels, in the order of the list
/// (`TRAME-UI-235`).
pub const RULE_KINDS: [(RuleKind, TitleWords); 6] = [
    (RuleKind::List, ambre_commands::words!("List of values")),
    (
        RuleKind::ListRange,
        ambre_commands::words!("List from a range"),
    ),
    (RuleKind::Number, ambre_commands::words!("Number between")),
    (
        RuleKind::Whole,
        ambre_commands::words!("Whole number between"),
    ),
    (
        RuleKind::TextLength,
        ambre_commands::words!("Text length between"),
    ),
    (RuleKind::Date, ambre_commands::words!("Date between")),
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
    /// The colour of the number's place, between two colours.
    ScaleTwo,
    /// The same, with a third colour on the median.
    ScaleThree,
    /// A bar in the cell, as long as its number.
    Bar,
    /// One of the highest numbers of the range.
    Highest,
    /// One of the lowest numbers of the range.
    Lowest,
    /// One of the highest numbers, counted in percent of the range.
    HighestPercent,
    /// One of the lowest numbers, counted in percent of the range.
    LowestPercent,
}

/// The conditions, and their labels, in the order of the list
/// (`TRAME-UI-236`).
pub const CONDITIONS: [(Condition, TitleWords); 17] = [
    (
        Condition::GreaterThan,
        ambre_commands::words!("Greater than"),
    ),
    (Condition::LessThan, ambre_commands::words!("Less than")),
    (Condition::Between, ambre_commands::words!("Between")),
    (Condition::Equal, ambre_commands::words!("Equal to")),
    (Condition::Contains, ambre_commands::words!("Text contains")),
    (
        Condition::StartsWith,
        ambre_commands::words!("Text starts with"),
    ),
    (Condition::IsEmpty, ambre_commands::words!("Is empty")),
    (
        Condition::IsNotEmpty,
        ambre_commands::words!("Is not empty"),
    ),
    (Condition::IsError, ambre_commands::words!("Is an error")),
    (Condition::Formula, ambre_commands::words!("Formula is")),
    (
        Condition::ScaleTwo,
        ambre_commands::words!("Scale of two colours"),
    ),
    (
        Condition::ScaleThree,
        ambre_commands::words!("Scale of three colours"),
    ),
    (Condition::Bar, ambre_commands::words!("Bars")),
    (Condition::Highest, ambre_commands::words!("Highest values")),
    (Condition::Lowest, ambre_commands::words!("Lowest values")),
    (
        Condition::HighestPercent,
        ambre_commands::words!("Highest values, in percent"),
    ),
    (
        Condition::LowestPercent,
        ambre_commands::words!("Lowest values, in percent"),
    ),
];

impl Condition {
    /// How many values the condition reads: none, one or two.
    pub fn operands(self) -> usize {
        match self {
            Self::IsEmpty
            | Self::IsNotEmpty
            | Self::IsError
            | Self::ScaleTwo
            | Self::ScaleThree
            | Self::Bar => 0,
            Self::Between => 2,
            _ => 1,
        }
    }

    /// The colours the condition draws with, in the order the form lays them.
    /// None for a condition that draws a style (`TRAME-UI-345`).
    #[must_use]
    pub const fn stops(self) -> &'static [Stop] {
        match self {
            Self::ScaleTwo => &[Stop::Lowest, Stop::Highest],
            Self::ScaleThree => &[Stop::Lowest, Stop::Middle, Stop::Highest],
            Self::Bar => &[Stop::Bar],
            _ => &[],
        }
    }
}

/// One colour of a scale or of a bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    /// On the lowest number.
    Lowest,
    /// On the median.
    Middle,
    /// On the highest number.
    Highest,
    /// The bar itself.
    Bar,
}

impl Stop {
    /// The name of its field.
    #[must_use]
    pub fn label(self) -> TitleWords {
        match self {
            Self::Lowest => ambre_commands::words!("Lowest"),
            Self::Middle => ambre_commands::words!("Middle"),
            Self::Highest => ambre_commands::words!("Highest"),
            Self::Bar => ambre_commands::words!("Colour"),
        }
    }
}

/// The colours the form holds for a scale and for a bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Colours {
    lowest: Rgb,
    middle: Rgb,
    highest: Rgb,
    bar: Rgb,
}

/// The red, yellow and green of the mockup, pale enough for the ink of a number.
/// A bar takes the green.
impl Default for Colours {
    fn default() -> Self {
        Self {
            lowest: Rgb::from_bits(0xF3_B7_A8),
            middle: Rgb::from_bits(0xF6_EE_B8),
            highest: Rgb::from_bits(0xA9_D8_B5),
            bar: Rgb::from_bits(0xA9_D8_B5),
        }
    }
}

impl Colours {
    /// The colours `rule` draws with, the default ones for the rest.
    #[must_use]
    pub fn of(rule: &CondFormatKind) -> Self {
        let mut colours = Self::default();
        match rule {
            CondFormatKind::ColorScale2 {
                min_color,
                max_color,
            } => {
                colours.lowest = *min_color;
                colours.highest = *max_color;
            }
            CondFormatKind::ColorScale3 {
                min_color,
                mid_color,
                max_color,
            } => {
                colours.lowest = *min_color;
                colours.middle = *mid_color;
                colours.highest = *max_color;
            }
            CondFormatKind::DataBar { color } => colours.bar = *color,
            _ => {}
        }
        colours
    }

    /// The colour of `stop`.
    #[must_use]
    pub const fn at(&self, stop: Stop) -> Rgb {
        match stop {
            Stop::Lowest => self.lowest,
            Stop::Middle => self.middle,
            Stop::Highest => self.highest,
            Stop::Bar => self.bar,
        }
    }

    /// Set the colour of `stop`.
    pub const fn set(&mut self, stop: Stop, colour: Rgb) {
        match stop {
            Stop::Lowest => self.lowest = colour,
            Stop::Middle => self.middle = colour,
            Stop::Highest => self.highest = colour,
            Stop::Bar => self.bar = colour,
        }
    }
}

/// The condition the list shows for a stored rule.
pub fn condition(kind: &CondFormatKind) -> Condition {
    match kind {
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
        CondFormatKind::ColorScale2 { .. } => Condition::ScaleTwo,
        CondFormatKind::ColorScale3 { .. } => Condition::ScaleThree,
        CondFormatKind::DataBar { .. } => Condition::Bar,
        CondFormatKind::TopN(_) => Condition::Highest,
        CondFormatKind::BottomN(_) => Condition::Lowest,
        CondFormatKind::TopNPercent(_) => Condition::HighestPercent,
        CondFormatKind::BottomNPercent(_) => Condition::LowestPercent,
    }
}

/// The number of cells a ranking marks, as typed. `None` for a text that is
/// not a whole number above zero.
fn ranks(text: &str) -> Option<Count<Ranks>> {
    let count: u32 = text.trim().parse().ok()?;
    (count > 0).then(|| Count::new(count))
}

/// The share a ranking marks, as typed, with a comma or a point. `None` for a
/// text that is no number above zero and at most a hundred.
fn share(text: &str) -> Option<Bounded<Percent>> {
    let text = text.trim().trim_end_matches('%').trim_end();
    let share: f32 = text.replace(',', ".").parse().ok()?;
    Bounded::<Percent>::new(share).filter(|_| share > 0.0)
}

/// The rule a condition, its typed values and its colours make, or `None` when
/// a value is missing or does not read. A formula is read as typed, its leading
/// `=` included.
pub fn build_condition(
    condition: Condition,
    values: &[String],
    colours: &Colours,
) -> Option<CondFormatKind> {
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
        Condition::ScaleTwo => CondFormatKind::ColorScale2 {
            min_color: colours.lowest,
            max_color: colours.highest,
        },
        Condition::ScaleThree => CondFormatKind::ColorScale3 {
            min_color: colours.lowest,
            mid_color: colours.middle,
            max_color: colours.highest,
        },
        Condition::Bar => CondFormatKind::DataBar { color: colours.bar },
        Condition::Highest => CondFormatKind::TopN(ranks(&value(0)?)?),
        Condition::Lowest => CondFormatKind::BottomN(ranks(&value(0)?)?),
        Condition::HighestPercent => CondFormatKind::TopNPercent(share(&value(0)?)?),
        Condition::LowestPercent => CondFormatKind::BottomNPercent(share(&value(0)?)?),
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
/// (`TRAME-UI-237`). The labels name no shade: a dark theme draws the text
/// light, and "dark red text" would then be false. Custom follows them in the
/// list and shows the fill, the text colour and the bold.
pub const STYLE_PRESETS: [StylePreset; 5] = [
    preset(
        ambre_commands::words!("Red fill, red text"),
        Some(Rgb::from_bits(0x9C_00_06)),
        Some(Rgb::from_bits(0xFF_C7_CE)),
        Weight::Regular,
    ),
    preset(
        ambre_commands::words!("Yellow fill, yellow text"),
        Some(Rgb::from_bits(0x9C_57_00)),
        Some(Rgb::from_bits(0xFF_EB_9C)),
        Weight::Regular,
    ),
    preset(
        ambre_commands::words!("Green fill, green text"),
        Some(Rgb::from_bits(0x00_61_00)),
        Some(Rgb::from_bits(0xC6_EF_CE)),
        Weight::Regular,
    ),
    preset(
        ambre_commands::words!("Red text"),
        Some(Rgb::from_bits(0x9C_00_06)),
        None,
        Weight::Regular,
    ),
    preset(ambre_commands::words!("Bold"), None, None, Weight::Bold),
];

/// The preset a stored style matches, or `None` for a custom one.
pub fn preset_of(style: CondStyle) -> Option<usize> {
    STYLE_PRESETS.iter().position(|p| p.style == style)
}

/// A row of the style list of a new format: a preset, or Custom, whose
/// fill, text colour and weight the user picks (`TRAME-UI-242`).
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
            Self::Custom => ambre_commands::words!("Custom"),
        }
    }

    /// The style a new format takes from this row. A custom style that sets
    /// no field draws the cell as it is. So it gives no style, and the form
    /// writes no rule (`TRAME-UI-243`).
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
/// (`TRAME-UI-238`). A sheet filtered for everyone offers to save its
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
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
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
