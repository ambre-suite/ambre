//! The chart on show, and the controls every section shares.

use ambre_chart::ChartSetting;
use ambre_chrome::commands::Reach;
use ambre_chrome::{ChoiceRow, ChoiceView, Field, SegmentBar, Switch};
use ambre_core::index::Pos;
use ambre_core::{Properties, StaticKey};
use leptos::prelude::*;

use crate::{ChartAct, ChartFacts, ChartIds, Named};

/// The chart on show, and where an act of the user goes.
#[derive(Clone, Copy)]
pub struct Wires {
    pub facts: Signal<Option<ChartFacts>>,
    pub theme: RwSignal<ambre_canvas::Theme>,
    pub on_act: Callback<ChartAct>,
    pub ids: &'static ChartIds,
}

impl Wires {
    /// A value of the chart, once more only when it changed.
    pub(super) fn read<T: Clone + PartialEq + Send + Sync + 'static>(
        self,
        of: impl Fn(&ChartFacts) -> T + Send + Sync + 'static,
    ) -> Memo<Option<T>> {
        Memo::new(move |_| self.facts.with(|chart| chart.as_ref().map(&of)))
    }

    /// Send what `act` makes of the chart, if it makes one.
    pub(super) fn send(self, act: impl FnOnce(&ChartFacts) -> Option<ChartAct>) {
        let act = self
            .facts
            .with_untracked(|chart| chart.as_ref().and_then(act));
        if let Some(act) = act {
            self.on_act.run(act);
        }
    }

    pub(super) fn set(self, setting: ChartSetting) {
        self.on_act.run(ChartAct::Set(vec![setting]));
    }

    /// The words of the property `id`.
    pub(super) fn words(self, id: StaticKey<Properties>) -> &'static str {
        self.ids.words(id)
    }
}

/// The marker a control writes for the property `id`.
pub(super) fn reach(id: StaticKey<Properties>) -> String {
    Reach::Property(id).marker()
}

/// The place of the value `held` in `all`.
pub(super) fn place_in<T: PartialEq>(all: &[T], held: &T) -> Option<Pos<ChoiceRow>> {
    all.iter()
        .position(|one| one == held)
        .map(Pos::<ChoiceRow>::from_usize)
}

/// A row of exclusive choices over one setting of the chart.
pub(super) fn choices<T: Named + Send + Sync>(
    wires: Wires,
    id: StaticKey<Properties>,
    held: fn(&ChartFacts) -> T,
    setting: fn(T) -> ChartSetting,
) -> impl IntoView {
    let now = wires.read(held);
    view! {
        <Field label=wires.words(id)>
            <SegmentBar
                label=wires.words(id).to_owned()
                choices=T::ALL.iter().map(|one| ChoiceView::text(one.name())).collect()
                selected=Signal::derive(move || now.get().and_then(|now| place_in(T::ALL, &now)))
                on_pick=Callback::new(move |at: Pos<ChoiceRow>| {
                    if let Some(one) = at.to_index().and_then(|at| T::ALL.get(at)) {
                        wires.set(setting(*one));
                    }
                })
                reach=Reach::Property(id)
            />
        </Field>
    }
}

/// A line that turns one setting on or off.
pub(super) fn switch(
    wires: Wires,
    id: StaticKey<Properties>,
    on: impl Fn() -> bool + Send + Sync + 'static,
    turn: impl Fn(bool) + Send + Sync + 'static,
) -> impl IntoView {
    wires.ids.property(id).map(|property| {
        view! { <Switch property=property on=Signal::derive(on) on_turn=Callback::new(turn) /> }
    })
}

/// A field whose text is one setting, written when the user leaves it.
pub(super) fn text_field(
    name: &'static str,
    id: StaticKey<Properties>,
    shown: impl Fn() -> String + Send + Sync + 'static,
    placeholder: Signal<String>,
    write: impl Fn(String) + Send + Sync + 'static,
) -> impl IntoView {
    view! {
        <Field label=name>
            <input
                class="ambre-kit-text"
                type="text"
                aria-label=name
                data-reach=reach(id)
                placeholder=move || placeholder.get()
                prop:value=shown
                on:change=move |ev| write(event_target_value(&ev))
            />
        </Field>
    }
}

/// A line of words under a control.
pub(super) fn note(words: impl IntoView + 'static) -> impl IntoView {
    view! { <p class="ambre-chart-note">{words}</p> }
}
