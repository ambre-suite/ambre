//! The controls of a text: its switches, its lists, its alignment and its
//! place in height. The panel and the bar over a text under edit share them
//! (`TOILE-UI-514`, `TOILE-UI-516`). What each one reads and writes is
//! `ui::text_press`; this module only draws.

use ambre_chrome::commands::Reach;
use ambre_chrome::{
    Availability, ChoiceRow, ChoiceView, Field, IconButton, JoinedGroup, Openness, Pressed,
    SegmentedRow, Show, mixed_word,
};
use ambre_core::index::Pos;
use ambre_core::{Properties, StaticKey};
use leptos::html;
use leptos::prelude::*;

use crate::message::TextEdit;
use crate::ui::panel::{self, PanelEdit};
use crate::ui::style::StyleModel;
use crate::ui::text_press::{Held, availability, changes, held, seated};

/// The switches of the letters, in the order of the panel.
pub(super) const MARKS: [StaticKey<Properties>; 4] = [
    panel::BOLD,
    panel::ITALIC,
    panel::UNDERLINE,
    panel::STRIKETHROUGH,
];

/// What the controls of a text read, and where each one writes.
#[derive(Clone, Copy)]
pub(super) struct TextControls {
    pub(super) model: RwSignal<Option<StyleModel>>,
    pub(super) write: Callback<TextEdit>,
    /// Takes a press on a switch, which no view decides (`TOILE-UI-608`).
    pub(super) switch: Callback<TextEdit>,
}

impl TextControls {
    /// The controls over what `model` shows, whose writes go to `edits`. Each
    /// goes to the text `model` shows at the press (`TOILE-UI-540`).
    pub(super) fn over(
        model: RwSignal<Option<StyleModel>>,
        edits: RwSignal<Vec<PanelEdit>>,
    ) -> Self {
        let sink = move |of: fn(&StyleModel, TextEdit) -> PanelEdit| {
            Callback::new(move |edit| {
                if let Some(edit) = model.with_untracked(|m| m.as_ref().map(|m| of(m, edit))) {
                    edits.update(|e| e.push(edit));
                }
            })
        };
        Self {
            model,
            write: sink(StyleModel::text_look),
            switch: sink(StyleModel::text_switch),
        }
    }
}

/// The glyph of the button of `id`.
fn glyph(id: StaticKey<Properties>) -> icondata::Icon {
    let glyphs = [
        (panel::BOLD, icondata::LuBold),
        (panel::ITALIC, icondata::LuItalic),
        (panel::UNDERLINE, icondata::LuUnderline),
        (panel::STRIKETHROUGH, icondata::LuStrikethrough),
        (panel::BULLETS, icondata::LuList),
        (panel::NUMBERS, icondata::LuListOrdered),
        (panel::LEVEL_OUT, icondata::LuIndentDecrease),
    ];
    glyphs
        .into_iter()
        .find(|(of, _)| *of == id)
        .map_or(icondata::LuIndentIncrease, |(_, icon)| icon)
}

impl TextControls {
    /// The button of `id`: a switch, or a step of the level, which holds no
    /// state to show.
    pub(super) fn button(self, id: StaticKey<Properties>) -> AnyView {
        let Self { model, .. } = self;
        let Some(change) = changes(id).first() else {
            return ().into_any();
        };
        let steps = matches!(change, TextEdit::Level(_));
        let sink = if steps { self.write } else { self.switch };
        let pressed = (!steps).then(|| {
            Signal::derive(move || {
                model.with(|m| match m.as_ref().map(|m| held(m, change)) {
                    Some(Held::All) => Pressed::On,
                    Some(Held::Part) => Pressed::Mixed,
                    Some(Held::Nowhere) | None => Pressed::Off,
                })
            })
        });
        let reachable = self.reachable(change);
        view! {
            <IconButton
                icon=glyph(id)
                label=ambre_commands::shown(&panel::property(id).title)
                reach=Some(Reach::Property(id))
                pressed=pressed
                availability=reachable
                on_press=Callback::new(move |()| sink.run(change.clone()))
            />
        }
        .into_any()
    }

    /// Whether a press on `change` can act on the text shown.
    fn reachable(self, change: &'static TextEdit) -> Signal<Availability> {
        let model = self.model;
        Signal::derive(move || {
            model.with(|m| {
                m.as_ref()
                    .map_or(Availability::Disabled, |m| availability(m, change))
            })
        })
    }

    /// The buttons of `ids`, in order.
    pub(super) fn buttons(self, ids: &[StaticKey<Properties>]) -> Vec<AnyView> {
        ids.iter().map(|&id| self.button(id)).collect()
    }

    /// A row of one seat per change of `id`, under `faces`.
    fn seats(self, id: StaticKey<Properties>, faces: Vec<ChoiceView>) -> AnyView {
        let Self { model, write, .. } = self;
        let seats = changes(id);
        // The first seat the text holds at least in part tells which.
        let shown = move || {
            model.with(|m| {
                let m = m.as_ref()?;
                seats
                    .iter()
                    .enumerate()
                    .find_map(|(at, seat)| match seated(m, seat) {
                        Held::Nowhere => None,
                        held => Some((Pos::<ChoiceRow>::from_usize(at), held)),
                    })
            })
        };
        let selected = Signal::derive(move || {
            shown()
                .filter(|(_, held)| *held == Held::All)
                .map(|(at, _)| at)
        });
        let hint = Signal::derive(move || {
            shown()
                .filter(|(_, held)| *held == Held::Part)
                .map(|_| mixed_word())
        });
        let pick = Callback::new(move |at: Pos<ChoiceRow>| {
            if let Some(seat) = at.to_index().and_then(|at| seats.get(at)) {
                write.run(seat.clone());
            }
        });
        view! { <SegmentedRow property=panel::property(id) choices=faces selected=selected hint=hint on_pick=pick /> }
            .into_any()
    }

    /// The arrow beside Numbers, which opens the five ways to count
    /// (`TOILE-UI-580`). A pick closes the list.
    fn numbering(self) -> AnyView {
        let open = RwSignal::new(Openness::Closed);
        let root = NodeRef::<html::Span>::new();
        ambre_chrome::close_outside(open, root);
        let close = move || open.set(Openness::Closed);
        let picks = Self {
            write: Callback::new(move |edit| {
                self.write.run(edit);
                close();
            }),
            ..self
        };
        let reachable = changes(panel::NUMBERS)
            .first()
            .map_or(Signal::stored(Availability::Disabled), |change| {
                self.reachable(change)
            });
        let faces = || {
            ["1 2 3", "a b c", "i ii iii", "A B C", "I II III"]
                .map(ChoiceView::text)
                .to_vec()
        };
        view! {
            <span
                class="ambre-color toile-numbering"
                node_ref=root
                on:keydown=move |ev| {
                    if ambre_chrome::typed_key(&ev) == "Escape" && open.get_untracked() == Openness::Open {
                        ev.stop_propagation();
                        close();
                    }
                }
                data-reach=ambre_commands::Reach::Property(panel::NUMBERING).marker()
            >
                <IconButton
                    icon=icondata::LuChevronDown
                    label=ambre_commands::shown(&panel::property(panel::NUMBERING).title)
                    expanded=Some(open.into())
                    availability=reachable
                    on_press=Callback::new(move |()| open.update(|o| *o = o.toggled()))
                />
                <Show when=move || open.get() == Openness::Open fallback=|| ()>
                    <div class="ambre-color-popover">{picks.seats(panel::NUMBERING, faces())}</div>
                </Show>
            </span>
        }
        .into_any()
    }

    /// The rows of the panel for the paragraphs and the place of the text
    /// (`TOILE-UI-515`). An element that holds no text shows none.
    pub(super) fn paragraph_rows(self) -> AnyView {
        let holds = Memo::new(move |_| {
            self.model
                .with(|m| m.as_ref().is_some_and(|m| m.text.is_some()))
        });
        (move || holds.get().then(|| self.rows().into_any())).into_any()
    }

    fn rows(self) -> Vec<AnyView> {
        let face = |label: &'static str, icon| ChoiceView::icon(label.to_owned(), icon);
        let sides = vec![
            face(ambre_commands::tr!("Align left"), icondata::LuAlignLeft),
            face(ambre_commands::tr!("Centre"), icondata::LuAlignCenter),
            face(ambre_commands::tr!("Align right"), icondata::LuAlignRight),
            face(ambre_commands::tr!("Justify"), icondata::LuAlignJustify),
        ];
        let heights = vec![
            face(
                ambre_commands::tr!("Align top"),
                icondata::LuAlignVerticalJustifyStart,
            ),
            face(
                ambre_commands::tr!("Align middle"),
                icondata::LuAlignVerticalJustifyCenter,
            ),
            face(
                ambre_commands::tr!("Align bottom"),
                icondata::LuAlignVerticalJustifyEnd,
            ),
        ];
        let group = |label: &'static str, ids| {
            let buttons = self.buttons(ids);
            view! { <JoinedGroup label=label>{buttons}</JoinedGroup> }.into_any()
        };
        let row = |label: &'static str, controls: Vec<AnyView>| {
            view! { <Field label=label>{controls}</Field> }.into_any()
        };
        vec![
            row(
                ambre_commands::tr!("Alignment"),
                vec![self.seats(panel::ALIGN_TEXT, sides)],
            ),
            row(
                ambre_commands::tr!("Vertical"),
                vec![self.seats(panel::PLACE_TEXT, heights)],
            ),
            row(
                ambre_commands::tr!("Lists"),
                vec![
                    group(
                        ambre_commands::tr!("Lists"),
                        &[panel::BULLETS, panel::NUMBERS],
                    ),
                    self.numbering(),
                    group(
                        ambre_commands::tr!("Indents"),
                        &[panel::LEVEL_OUT, panel::LEVEL_IN],
                    ),
                ],
            ),
        ]
    }
}
