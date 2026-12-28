//! The ends and the step of one axis, as the user types them
//! (`features/ambre-spec-trame-sheet-charts.md` section 4).

use ambre_chart::{AxisLook, AxisRole, AxisSetting, ChartSetting};
use ambre_client_core::{CellFloat, Grouping, NumberForms};
use ambre_core::Bounded;
use ambre_core::id::{Floating, Id};

/// A field of the form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Lowest,
    Highest,
    Step,
}

impl End {
    pub const ALL: [Self; 3] = [Self::Lowest, Self::Highest, Self::Step];

    const fn held(self, look: &AxisLook) -> Option<Bounded<CellFloat>> {
        match self {
            Self::Lowest => look.lowest,
            Self::Highest => look.highest,
            Self::Step => look.step,
        }
    }
}

/// Why a field writes nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Refused {
    #[default]
    No,
    /// The text is no number.
    Number(End),
    /// The lowest end is not under the highest one.
    Ends(End),
    /// The step is not above zero.
    Step,
}

impl Refused {
    /// The field at fault.
    #[must_use]
    pub const fn at(self) -> Option<End> {
        match self {
            Self::No => None,
            Self::Number(end) | Self::Ends(end) => Some(end),
            Self::Step => Some(End::Step),
        }
    }
}

/// The axis the document holds, for a chart of `forms`.
#[derive(Clone, Debug, PartialEq)]
pub struct Heard {
    pub chart: Id<Floating>,
    pub look: AxisLook,
    pub forms: NumberForms,
}

impl Heard {
    fn text(&self, end: End) -> String {
        end.held(&self.look).map_or_else(String::new, |value| {
            self.forms
                .localize(&value.get().to_string(), Grouping::Ungrouped)
        })
    }
}

/// The three fields, and what the document last said of them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    heard: Option<Heard>,
    lowest: String,
    highest: String,
    step: String,
    refused: Refused,
}

/// What happened to the form.
#[derive(Clone, Debug)]
pub enum Msg {
    /// The document says what the axis holds.
    Listed(Heard),
    Typed(End, String),
    /// The user left a field, or pressed Enter in it.
    Left(End),
}

impl State {
    #[must_use]
    pub fn text(&self, end: End) -> &str {
        match end {
            End::Lowest => &self.lowest,
            End::Highest => &self.highest,
            End::Step => &self.step,
        }
    }

    #[must_use]
    pub const fn refused(&self) -> Refused {
        self.refused
    }

    fn put(&mut self, end: End, text: String) {
        *match end {
            End::Lowest => &mut self.lowest,
            End::Highest => &mut self.highest,
            End::Step => &mut self.step,
        } = text;
    }

    /// Apply `msg`. The setting to write for the axis `role`, if one changed.
    pub fn update(&mut self, role: AxisRole, msg: Msg) -> Option<ChartSetting> {
        match msg {
            Msg::Listed(heard) => {
                let same = self.heard.as_ref().is_some_and(|h| h.chart == heard.chart);
                for end in End::ALL {
                    let now = heard.text(end);
                    let before = self.heard.as_ref().map(|h| h.text(end));
                    // A field the user is filling keeps its text.
                    if !same || before.as_ref() != Some(&now) {
                        self.put(end, now);
                        if self.refused.at() == Some(end) {
                            self.refused = Refused::No;
                        }
                    }
                }
                if !same {
                    self.refused = Refused::No;
                }
                self.heard = Some(heard);
                None
            }
            Msg::Typed(end, text) => {
                self.put(end, text);
                None
            }
            Msg::Left(end) => match self.read(end) {
                Ok(setting) => {
                    if self.refused.at() == Some(end) || matches!(self.refused, Refused::Ends(_)) {
                        self.refused = Refused::No;
                    }
                    setting.map(|setting| ChartSetting::Axis(role, setting))
                }
                Err(refused) => {
                    self.refused = refused;
                    None
                }
            },
        }
    }

    /// The setting the text of `end` asks for, `None` when the axis holds it.
    fn read(&self, end: End) -> Result<Option<AxisSetting>, Refused> {
        let Some(heard) = &self.heard else {
            return Ok(None);
        };
        let value = match self.text(end).trim() {
            "" => None,
            text => Some(
                heard
                    .forms
                    .canonical(text)
                    .and_then(|text| text.parse::<f64>().ok())
                    .and_then(Bounded::<CellFloat>::new)
                    .ok_or(Refused::Number(end))?,
            ),
        };
        let (lowest, highest) = match end {
            End::Lowest => (value, heard.look.highest),
            End::Highest => (heard.look.lowest, value),
            End::Step => {
                if value.is_some_and(|step| step.get() <= 0.0) {
                    return Err(Refused::Step);
                }
                (None, None)
            }
        };
        if let (Some(lowest), Some(highest)) = (lowest, highest)
            && lowest.get() >= highest.get()
        {
            return Err(Refused::Ends(end));
        }
        if value == end.held(&heard.look) {
            return Ok(None);
        }
        Ok(Some(match end {
            End::Lowest => AxisSetting::Lowest(value),
            End::Highest => AxisSetting::Highest(value),
            End::Step => AxisSetting::Step(value),
        }))
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[path = "chart_axis_form_state_tests.rs"]
mod tests;
