//! The Layout section of the panel (`TOILE-UI-572`): where a frame runs its
//! content, then the size, the two alignments, the gap and the padding.

use ambre_chrome::commands::Reading;
use ambre_chrome::{ChoiceRow, ChoiceView, Field, LengthField, SegmentedRow};
use ambre_core::index::Pos;
use ambre_core::{Board, Properties, Px, StaticKey};
use leptos::prelude::*;

use crate::message::{AutoLayout, Direction, LayoutEdit};
use crate::ui::layout::{FrameLayout, Slack, seats};
use crate::ui::panel::{self, PanelEdit};
use crate::ui::style::StyleModel;

/// What the rows read and write.
#[derive(Clone, Copy)]
struct Rows {
    frame: Memo<Option<FrameLayout>>,
    write: Callback<LayoutEdit>,
}

/// The section of the selected frame.
pub(super) fn section(
    model: RwSignal<Option<StyleModel>>,
    edits: RwSignal<Vec<PanelEdit>>,
) -> AnyView {
    let frame = Memo::new(move |_| model.with(|m| m.as_ref().and_then(|m| m.layout.clone())));
    let write = Callback::new(move |edit| {
        if let Some(id) = frame.with_untracked(|f| f.as_ref().map(|f| f.id.clone())) {
            edits.update(|e| e.push(PanelEdit::Layout(id, edit)));
        }
    });
    let rows = Rows { frame, write };
    // The rows are built again only when the direction names other sides, so a
    // press on a row keeps the focus there.
    let direction = Memo::new(move |_| rows.rule().map(|rule| rule.direction));
    let faces = vec![
        face(ambre_commands::tr!("Free places"), icondata::LuMove),
        face(ambre_commands::tr!("In a row"), icondata::LuColumns3),
        face(ambre_commands::tr!("In a column"), icondata::LuRows3),
        face(
            ambre_commands::tr!("In rows that wrap"),
            icondata::LuWrapText,
        ),
    ];
    view! {
        <div class="ambre-kit-row">{rows.row(panel::LAYOUT, faces)}</div>
        {move || match direction.get() {
            None => view! {
                <p class="toile-hint">{ambre_commands::tr!("Each element stays where it is put.")}</p>
            }
            .into_any(),
            Some(direction) => rows.details(direction),
        }}
    }
    .into_any()
}

fn face(label: &'static str, icon: icondata::Icon) -> ChoiceView {
    ChoiceView::icon(label.to_owned(), icon)
}

impl Rows {
    fn rule(self) -> Option<AutoLayout> {
        self.frame.with(|f| f.as_ref().and_then(|f| f.rule))
    }

    /// The seats of `id` under `faces`, the one the frame holds picked.
    fn row(self, id: StaticKey<Properties>, faces: Vec<ChoiceView>) -> AnyView {
        let seats = seats(id);
        let selected = Signal::derive(move || {
            self.frame.with(|f| {
                let f = f.as_ref()?;
                let at = seats.iter().position(|&seat| f.holds(seat))?;
                Some(Pos::<ChoiceRow>::from_usize(at))
            })
        });
        let pick = Callback::new(move |at: Pos<ChoiceRow>| {
            if let Some(&seat) = at.to_index().and_then(|at| seats.get(at)) {
                self.write.run(seat);
            }
        });
        view! {
            <SegmentedRow
                property=panel::property(id)
                choices=faces
                selected=selected
                hint=Signal::stored(None)
                on_pick=pick
            />
        }
        .into_any()
    }

    /// A length of the rule.
    fn length(
        self,
        id: StaticKey<Properties>,
        read: fn(&AutoLayout) -> Px<Board>,
        make: fn(Px<Board>) -> LayoutEdit,
    ) -> AnyView {
        let value = Signal::derive(move || {
            self.rule()
                .map_or(Reading::Mixed, |rule| Reading::Uniform(read(&rule)))
        });
        view! {
            <Field label=ambre_commands::shown(&panel::property(id).title)>
                <span class="toile-plain">
                    <LengthField
                        property=panel::property(id)
                        value=value
                        on_write=Callback::new(move |v| self.write.run(make(v)))
                    />
                </span>
            </Field>
        }
        .into_any()
    }

    /// The rows of a frame that has a rule.
    fn details(self, direction: Direction) -> AnyView {
        let vertical = direction == Direction::Vertical;
        let sizes = vec![
            ChoiceView::text(ambre_commands::tr!("Fixed")),
            ChoiceView::text(ambre_commands::tr!("Fit")),
            ChoiceView::text(ambre_commands::tr!("Fill")),
        ];
        let across_page = [
            icondata::LuAlignHorizontalJustifyStart,
            icondata::LuAlignHorizontalJustifyCenter,
            icondata::LuAlignHorizontalJustifyEnd,
        ];
        let down_page = [
            icondata::LuAlignVerticalJustifyStart,
            icondata::LuAlignVerticalJustifyCenter,
            icondata::LuAlignVerticalJustifyEnd,
        ];
        let (along, across, spread) = if vertical {
            (
                down_page,
                across_page,
                icondata::LuAlignVerticalSpaceBetween,
            )
        } else {
            (
                across_page,
                down_page,
                icondata::LuAlignHorizontalSpaceBetween,
            )
        };
        let named = |icons: [icondata::Icon; 3]| {
            let names = [
                ambre_commands::tr!("At the start"),
                ambre_commands::tr!("In the middle"),
                ambre_commands::tr!("At the end"),
            ];
            names.into_iter().zip(icons).map(|(n, i)| face(n, i))
        };
        let along: Vec<_> = named(along)
            .chain([face(ambre_commands::tr!("Spread out"), spread)])
            .collect();
        // The size leaves no room to share: the alignment waits, greyed.
        let idle = move || {
            self.frame
                .with(|f| f.as_ref().is_none_or(|f| f.slack() == Slack::None))
        };
        let along_name = if vertical {
            ambre_commands::tr!("Down")
        } else {
            ambre_commands::tr!("Along")
        };
        view! {
            <Field label=ambre_commands::tr!("Size")>{self.row(panel::LAYOUT_SIZE, sizes)}</Field>
            <Field label=along_name>
                <fieldset class="toile-set" prop:disabled=idle>
                    {self.row(panel::LAYOUT_ALONG, along)}
                </fieldset>
            </Field>
            <Field label=ambre_commands::tr!("Across")>
                {self.row(panel::LAYOUT_ACROSS, named(across).collect())}
            </Field>
            {self.length(panel::LAYOUT_GAP, |rule| rule.gap, LayoutEdit::Gap)}
            {self.length(panel::LAYOUT_PADDING, |rule| rule.padding.top, LayoutEdit::Padding)}
        }
        .into_any()
    }
}
