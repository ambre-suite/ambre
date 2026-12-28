// ambre-trame/src/ui/cond_format_form_state.rs
// ============================================================================
// The form state of the conditional formats of the context panel
// (`features/ambre-spec-trame-cell-styles.md` section 3, `CHROME-693`).
//
// The section lists the formats in the order they draw in. A press opens one
// in its place, in the form that adds one. Two arrows move it. The view is
// `chrome::cond_format_panel`.
// ============================================================================

use ambre_bus::CellRect;
use ambre_core::Id;
use ambre_core::Rgb;
use ambre_core::id::{CondFormat, Sheet};

use super::data_forms::a1;
use super::data_tools::{
    Colours, Condition, STYLE_PRESETS, Stop, StyleChoice, build_condition, condition, preset_of,
};
use super::typed_range::typed_range;
use crate::message::{CondFormatEntry, CondFormatKind, CondStyle, RuleSide, TrameCommand, Weight};

/// What the section decides from.
#[derive(Clone, Default, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub struct State {
    sheet: Option<Id<Sheet>>,
    listed: Vec<CondFormatEntry>,
    draft: Option<Draft>,
}

/// The format being written.
#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub struct Draft {
    /// The format it changes, `None` for a new one.
    pub id: Option<Id<CondFormat>>,
    pub cells: String,
    pub condition: Condition,
    /// The values the condition reads, as many as it takes.
    pub values: [String; 2],
    pub choice: StyleChoice,
    /// What the controls of Custom hold.
    pub custom: CondStyle,
    /// The colours of a scale and of a bar.
    pub colours: Colours,
    pub refused: Refused,
}

/// Why the last Save wrote nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// Nobody pressed Save on the form as it is.
    No,
    /// The text of the cells names none.
    Cells,
    /// A value the condition reads is blank.
    Values,
    /// The number of cells a ranking marks does not read (`TRAME-UI-348`).
    Ranks,
    /// The percentage a ranking marks does not read (`TRAME-UI-348`).
    Share,
    /// The custom style sets nothing (`TRAME-UI-243`).
    Style,
}

/// Where an arrow moves a format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toward {
    First,
    Last,
}

/// Which of the two values a text is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operand {
    First,
    Second,
}

/// What happened to the section.
#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub enum Msg {
    /// The Logic thread answered the formats of a sheet.
    Listed(Option<Id<Sheet>>, Vec<CondFormatEntry>),
    /// A new format over this range.
    AddPressed(CellRect),
    EditPressed(Id<CondFormat>),
    RemovePressed(Id<CondFormat>),
    MovePressed(Id<CondFormat>, Toward),
    CellsTyped(String),
    ConditionPicked(Condition),
    ValueTyped(Operand, String),
    StylePicked(StyleChoice),
    FillPicked(Option<Rgb>),
    TextPicked(Option<Rgb>),
    BoldToggled,
    /// A colour of a scale or of a bar, `None` for the usual one.
    ColourPicked(Stop, Option<Rgb>),
    SavePressed,
    CancelPressed,
}

/// One row of the section.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Row {
    Line(Id<CondFormat>),
    /// The form, in the place of the format it changes, else last.
    Form,
}

/// One format, as the section lists it.
#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub struct Line {
    pub entry: CondFormatEntry,
    pub place: Place,
}

/// Where a format stands among the ones listed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// No other format is listed.
    Alone,
    /// It wins over the others.
    First,
    Between,
    Last,
}

impl State {
    /// Take `msg` in, and answer the command it asks for.
    pub fn update(&mut self, msg: Msg) -> Option<TrameCommand> {
        match msg {
            // The list follows the selection, so a draft may change a format
            // it no longer holds. The draft stays (`CHROME-695`), and the
            // engine knows whether the format is still there (`TRAME-422`).
            Msg::Listed(sheet, listed) => {
                if self.sheet != sheet {
                    self.draft = None;
                }
                self.sheet = sheet;
                self.listed = listed;
            }
            Msg::AddPressed(range) => {
                self.draft = Some(Draft {
                    id: None,
                    cells: a1(range),
                    condition: Condition::GreaterThan,
                    values: Default::default(),
                    choice: STYLE_PRESETS
                        .first()
                        .map_or(StyleChoice::Custom, |p| StyleChoice::Preset(*p)),
                    custom: PLAIN,
                    colours: Colours::default(),
                    refused: Refused::No,
                });
            }
            Msg::EditPressed(id) => {
                let entry = self.listed.iter().find(|e| e.id == id)?;
                self.draft = Some(filled(entry));
            }
            Msg::RemovePressed(id) => {
                return Some(TrameCommand::RemoveCondFormat {
                    sheet_id: self.sheet.clone()?,
                    id,
                });
            }
            Msg::MovePressed(id, toward) => return self.moved(id, toward),
            Msg::CellsTyped(cells) => self.edit()?.cells = cells,
            Msg::ConditionPicked(condition) => self.edit()?.condition = condition,
            Msg::ValueTyped(which, text) => {
                let [first, second] = &mut self.edit()?.values;
                match which {
                    Operand::First => *first = text,
                    Operand::Second => *second = text,
                }
            }
            Msg::StylePicked(choice) => self.edit()?.choice = choice,
            Msg::FillPicked(fill) => self.edit()?.custom.bg = fill,
            Msg::TextPicked(text) => self.edit()?.custom.fg = text,
            Msg::BoldToggled => {
                let custom = &mut self.edit()?.custom;
                custom.bold = match custom.bold {
                    Weight::Regular => Weight::Bold,
                    Weight::Bold => Weight::Regular,
                };
            }
            Msg::ColourPicked(stop, colour) => {
                let colour = colour.unwrap_or_else(|| Colours::default().at(stop));
                self.edit()?.colours.set(stop, colour);
            }
            Msg::SavePressed => return self.save(),
            Msg::CancelPressed => self.draft = None,
        }
        None
    }

    /// The draft, about to change, so its last refusal no longer holds.
    fn edit(&mut self) -> Option<&mut Draft> {
        let draft = self.draft.as_mut()?;
        draft.refused = Refused::No;
        Some(draft)
    }

    /// The command that moves the format `id` past its neighbour of the list,
    /// so an arrow always changes what the user sees.
    fn moved(&self, id: Id<CondFormat>, toward: Toward) -> Option<TrameCommand> {
        let at = self.listed.iter().position(|e| e.id == id)?;
        let (side, other) = match toward {
            Toward::First => (RuleSide::Before, at.checked_sub(1)?),
            Toward::Last => (RuleSide::After, at.checked_add(1)?),
        };
        Some(TrameCommand::MoveCondFormat {
            sheet_id: self.sheet.clone()?,
            id,
            side,
            other: self.listed.get(other)?.id.clone(),
        })
    }

    /// The command that writes the draft, which then closes. A form that does
    /// not read stays open and says why.
    fn save(&mut self) -> Option<TrameCommand> {
        let sheet_id = self.sheet.clone()?;
        let draft = self.draft.as_mut()?;
        let (range, rule, style) = match read(draft) {
            Ok(read) => read,
            Err(refused) => {
                draft.refused = refused;
                return None;
            }
        };
        Some(match self.draft.take()?.id {
            Some(id) => TrameCommand::UpdateCondFormat {
                sheet_id,
                id,
                range,
                rule,
                style,
            },
            None => TrameCommand::AddCondFormat {
                sheet_id,
                range,
                rule,
                style,
            },
        })
    }

    /// The format being written, if any.
    #[must_use]
    pub const fn draft(&self) -> Option<&Draft> {
        self.draft.as_ref()
    }

    /// The rows of the section, the form in the place of the format it changes.
    #[must_use]
    pub fn rows(&self) -> Vec<Row> {
        let open = self.draft.as_ref().and_then(|d| d.id.as_ref());
        let mut rows: Vec<Row> = self
            .listed
            .iter()
            .map(|entry| match open {
                Some(id) if *id == entry.id => Row::Form,
                _ => Row::Line(entry.id.clone()),
            })
            .collect();
        if self.draft.is_some() && !rows.contains(&Row::Form) {
            rows.push(Row::Form);
        }
        rows
    }

    /// The line of the format `id`, `None` once the list lost it.
    #[must_use]
    pub fn line(&self, id: &Id<CondFormat>) -> Option<Line> {
        let at = self.listed.iter().position(|e| e.id == *id)?;
        let entry = self.listed.get(at)?;
        let last = self.listed.len().checked_sub(1)?;
        Some(Line {
            entry: entry.clone(),
            place: match at {
                _ if last == 0 => Place::Alone,
                0 => Place::First,
                at if at == last => Place::Last,
                _ => Place::Between,
            },
        })
    }
}

/// The style of Custom before the user picks one.
const PLAIN: CondStyle = CondStyle {
    fg: None,
    bg: None,
    bold: Weight::Regular,
};

/// What `draft` writes, or why it does not read.
fn read(draft: &Draft) -> Result<(CellRect, CondFormatKind, CondStyle), Refused> {
    let missing = match draft.condition {
        Condition::Highest | Condition::Lowest => Refused::Ranks,
        Condition::HighestPercent | Condition::LowestPercent => Refused::Share,
        _ => Refused::Values,
    };
    let range = typed_range(&draft.cells).ok_or(Refused::Cells)?;
    let rule = build_condition(draft.condition, &draft.values, &draft.colours).ok_or(missing)?;
    // A scale and a bar draw their colours, and no style.
    let style = if draft.condition.stops().is_empty() {
        draft.choice.style(draft.custom).ok_or(Refused::Style)?
    } else {
        PLAIN
    };
    Ok((range, rule, style))
}

/// The form of a stored format.
fn filled(entry: &CondFormatEntry) -> Draft {
    let values = match &entry.rule {
        CondFormatKind::GreaterThan(value)
        | CondFormatKind::LessThan(value)
        | CondFormatKind::Equal(value)
        | CondFormatKind::Contains(value)
        | CondFormatKind::StartsWith(value) => [value.clone(), String::new()],
        CondFormatKind::Between { low, high } => [low.clone(), high.clone()],
        CondFormatKind::Formula(text) => [text.as_str().to_owned(), String::new()],
        CondFormatKind::TopN(count) | CondFormatKind::BottomN(count) => {
            [count.get().to_string(), String::new()]
        }
        CondFormatKind::TopNPercent(share) | CondFormatKind::BottomNPercent(share) => {
            [share.get().to_string(), String::new()]
        }
        CondFormatKind::IsEmpty
        | CondFormatKind::IsNotEmpty
        | CondFormatKind::IsError
        | CondFormatKind::ColorScale2 { .. }
        | CondFormatKind::ColorScale3 { .. }
        | CondFormatKind::DataBar { .. } => Default::default(),
    };
    let colours = Colours::of(&entry.rule);
    // A scale or a bar stores no style, so another condition starts from the
    // style of a new format.
    let first = STYLE_PRESETS.first().filter(|_| entry.style == PLAIN);
    Draft {
        id: Some(entry.id.clone()),
        cells: a1(entry.range),
        condition: condition(&entry.rule),
        values,
        choice: preset_of(entry.style)
            .and_then(|at| STYLE_PRESETS.get(at))
            .or(first)
            .map_or(StyleChoice::Custom, |p| StyleChoice::Preset(*p)),
        custom: entry.style,
        colours,
        refused: Refused::No,
    }
}

#[cfg(test)]
#[path = "cond_format_form_state_tests.rs"]
pub(super) mod tests;
