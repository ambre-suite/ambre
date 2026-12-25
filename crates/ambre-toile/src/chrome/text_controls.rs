//! The controls of a text: its switches, its lists, its alignment and its
//! place in height. The panel and the bar over a text under edit share them
//! (`TOILE-UI-514`, `TOILE-UI-516`).

use ambre_chrome::commands::{Reach, Reading};
use ambre_chrome::{
    Availability, Choice, Field, IconButton, JoinedGroup, Pressed, PropertyToggle, Segmented,
};
use ambre_core::cell::CellVAlign;
use ambre_core::{
    Flag as _, OrderedStyle, Properties, Slant, StaticKey, StepDirection, Strikethrough, TextAlign,
    Underline, Weight,
};
use leptos::prelude::*;

use crate::message::{ListKind, TextEdit};
use crate::ui::panel;
use crate::ui::style::{Mix, StyleModel};
use crate::ui::text_shown::TextShown;

/// What the controls of a text read, and where each one writes.
#[derive(Clone, Copy)]
pub(super) struct TextControls {
    pub(super) model: RwSignal<Option<StyleModel>>,
    pub(super) write: Callback<TextEdit>,
}

/// What the two segmented controls write. One type, so the control compiles
/// once.
#[derive(Clone, Copy, PartialEq)]
enum Seat {
    Side(TextAlign),
    Height(CellVAlign),
}

/// How a switch of a text reads on `model`.
fn switched(model: &StyleModel, id: StaticKey<Properties>) -> Pressed {
    let (font, mixed) = (&model.base.font, &model.mixed);
    let (on, mix) = if id == panel::BOLD {
        (font.weight.is_bold(), mixed.bold)
    } else if id == panel::ITALIC {
        (font.italic.as_bool(), mixed.italic)
    } else if id == panel::UNDERLINE {
        (font.underline.as_bool(), mixed.underline)
    } else {
        (font.strikethrough.as_bool(), mixed.strikethrough)
    };
    match mix {
        Mix::Mixed => Pressed::Mixed,
        Mix::Uniform => Pressed::from_bool(on),
    }
}

impl TextControls {
    /// One switch of the letters. A press of a mixed one turns it on for all.
    pub(super) fn switch(self, id: StaticKey<Properties>) -> AnyView {
        let icon = if id == panel::BOLD {
            icondata::LuBold
        } else if id == panel::ITALIC {
            icondata::LuItalic
        } else if id == panel::UNDERLINE {
            icondata::LuUnderline
        } else {
            icondata::LuStrikethrough
        };
        let Self { model, write } = self;
        let state = Signal::derive(move || {
            model.with(|m| m.as_ref().map_or(Pressed::Off, |m| switched(m, id)))
        });
        let toggle = Callback::new(move |()| {
            let on = state.get_untracked() != Pressed::On;
            write.run(if id == panel::BOLD {
                TextEdit::Weight(Weight::from_bool(on))
            } else if id == panel::ITALIC {
                TextEdit::Slant(Slant::from_bool(on))
            } else if id == panel::UNDERLINE {
                TextEdit::Underline(Underline::from_bool(on))
            } else {
                TextEdit::Strike(Strikethrough::from_bool(on))
            });
        });
        view! { <PropertyToggle property=panel::property(id) icon=icon pressed=state on_toggle=toggle /> }
            .into_any()
    }

    fn shown(self) -> Option<TextShown> {
        self.model.with(|m| m.as_ref().and_then(|m| m.text))
    }

    /// The list the paragraphs are in.
    fn list(self) -> Reading<Option<ListKind>> {
        self.shown().map_or(Reading::Uniform(None), |t| t.list)
    }

    /// The toggle of a list of bullets, or of one of numbers whatever its
    /// style. A press of a mixed one makes each paragraph an item.
    pub(super) fn list_switch(self, id: StaticKey<Properties>) -> AnyView {
        let bullets = id == panel::BULLETS;
        let state = Signal::derive(move || match self.list() {
            Reading::Mixed => Pressed::Mixed,
            Reading::Uniform(kind) => Pressed::from_bool(
                kind.is_some_and(|kind| matches!(kind, ListKind::Bullet) == bullets),
            ),
        });
        let (icon, kind) = if bullets {
            (icondata::LuList, ListKind::Bullet)
        } else {
            (
                icondata::LuListOrdered,
                ListKind::Ordered(OrderedStyle::Decimal),
            )
        };
        let toggle = Callback::new(move |()| {
            let on = state.get_untracked() != Pressed::On;
            self.write.run(TextEdit::List(on.then_some(kind)));
        });
        view! { <PropertyToggle property=panel::property(id) icon=icon pressed=state on_toggle=toggle /> }
            .into_any()
    }

    /// One step of the level of the items, out of reach for plain paragraphs.
    fn step(self, id: StaticKey<Properties>) -> AnyView {
        let (icon, step) = if id == panel::LEVEL_IN {
            (icondata::LuIndentIncrease, StepDirection::Forward)
        } else {
            (icondata::LuIndentDecrease, StepDirection::Backward)
        };
        let availability = Signal::derive(move || {
            if self.list() == Reading::Uniform(None) {
                Availability::Disabled
            } else {
                Availability::Enabled
            }
        });
        view! {
            <IconButton
                icon=icon
                label=ambre_commands::shown(&panel::property(id).title)
                reach=Some(Reach::Property(id))
                availability=availability
                on_press=Callback::new(move |()| self.write.run(TextEdit::Level(step)))
            />
        }
        .into_any()
    }

    /// One segmented control over `choices`.
    fn seats(self, id: StaticKey<Properties>, choices: Vec<Choice<Seat>>) -> AnyView {
        let side = id == panel::ALIGN_TEXT;
        let value = Signal::derive(move || {
            let held = self.shown().and_then(|t| {
                if side {
                    t.align.uniform().map(Seat::Side)
                } else {
                    t.place.uniform().map(Seat::Height)
                }
            });
            held.map_or(Reading::Mixed, Reading::Uniform)
        });
        let on_write = Callback::new(move |seat| {
            self.write.run(match seat {
                Seat::Side(side) => TextEdit::Align(side),
                Seat::Height(height) => TextEdit::Place(height),
            });
        });
        view! { <Segmented property=panel::property(id) choices=choices value=value on_write=on_write /> }
            .into_any()
    }

    /// The rows of the panel for the paragraphs and the place of the text
    /// (`TOILE-UI-515`). An element that holds no text shows none.
    pub(super) fn paragraph_rows(self) -> AnyView {
        let holds = Memo::new(move |_| self.shown().is_some());
        let choice = |value, label: &'static str, icon| Choice {
            value,
            label,
            icon: Some(icon),
        };
        let rows = move || {
            let sides = vec![
                choice(
                    Seat::Side(TextAlign::Left),
                    ambre_commands::tr!("Align left"),
                    icondata::LuAlignLeft,
                ),
                choice(
                    Seat::Side(TextAlign::Center),
                    ambre_commands::tr!("Centre"),
                    icondata::LuAlignCenter,
                ),
                choice(
                    Seat::Side(TextAlign::Right),
                    ambre_commands::tr!("Align right"),
                    icondata::LuAlignRight,
                ),
                choice(
                    Seat::Side(TextAlign::Justify),
                    ambre_commands::tr!("Justify"),
                    icondata::LuAlignJustify,
                ),
            ];
            let heights = vec![
                choice(
                    Seat::Height(CellVAlign::Top),
                    ambre_commands::tr!("Align top"),
                    icondata::LuAlignVerticalJustifyStart,
                ),
                choice(
                    Seat::Height(CellVAlign::Middle),
                    ambre_commands::tr!("Align middle"),
                    icondata::LuAlignVerticalJustifyCenter,
                ),
                choice(
                    Seat::Height(CellVAlign::Bottom),
                    ambre_commands::tr!("Align bottom"),
                    icondata::LuAlignVerticalJustifyEnd,
                ),
            ];
            view! {
                <Field label=ambre_commands::tr!("Alignment")>
                    {self.seats(panel::ALIGN_TEXT, sides)}
                </Field>
                <Field label=ambre_commands::tr!("Vertical")>
                    {self.seats(panel::PLACE_TEXT, heights)}
                </Field>
                <Field label=ambre_commands::tr!("Lists")>
                    <JoinedGroup label=ambre_commands::tr!("Lists")>
                        {self.list_switch(panel::BULLETS)}
                        {self.list_switch(panel::NUMBERS)}
                    </JoinedGroup>
                    <JoinedGroup label=ambre_commands::tr!("Indents")>
                        {self.step(panel::LEVEL_OUT)}
                        {self.step(panel::LEVEL_IN)}
                    </JoinedGroup>
                </Field>
            }
        };
        (move || holds.get().then(rows)).into_any()
    }
}
