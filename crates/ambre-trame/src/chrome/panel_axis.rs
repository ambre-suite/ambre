//! The groups of the rows and columns section of the panel: the inserts of
//! an axis and its delete, then the Size group.

use ambre_chrome::cell::LineGroup;
use ambre_chrome::{Field, LengthField};
use ambre_core::{Commands, Doc, Px, StaticKey};
use leptos::prelude::*;

use crate::ui::commands as registry;
use crate::ui::panel;

/// One group of the rows and columns section, drawn by the shared group of
/// the toolkit (`CHROME-643`).
pub(super) fn axis_group(
    group: panel::AxisGroup,
    counted: ambre_chrome::CountedTitleOf,
    on_command: Callback<StaticKey<Commands>>,
) -> AnyView {
    let find = |id| ambre_chrome::commands::find(registry::COMMANDS, id);
    let [(above, above_words), (below, below_words)] = group.inserts;
    let (Some(first), Some(second), Some(delete)) = (find(above), find(below), find(group.delete))
    else {
        return ().into_any();
    };
    view! {
        <LineGroup
            caption=group.caption()
            inserts=[(first, above_words), (second, below_words)]
            delete=delete
            icon_of=crate::chrome::icons::of
            on_command=on_command
            counted=Some(counted)
        />
    }
    .into_any()
}

/// The Size group that ends the rows and columns section: a column width
/// field, then a row height field, in pixels before the zoom (`CHROME-650`).
/// A typed size goes to each line the selection spans (`TRAME-UI-229`,
/// `TRAME-UI-230`). A size outside the range of its axis is refused: the
/// field says why, and nothing is sent (`TRAME-UI-231`).
pub(super) fn size_group(
    selection: RwSignal<panel::PanelSelection>,
    on_size: Callback<crate::message::LineSize>,
) -> AnyView {
    use crate::message::LineSize;
    let field = move |id, read: fn(&panel::PanelSelection) -> _, size: fn(Px<Doc>) -> LineSize| {
        let refusal = RwSignal::new(None::<String>);
        let write = Callback::new(move |px: Px<Doc>| match size(px).checked() {
            Ok(checked) => {
                refusal.set(None);
                on_size.run(checked);
            }
            Err(why) => refusal.set(Some(why.to_string())),
        });
        let property = panel::PROPERTIES.iter().find(|p| p.id == id);
        property.map(|property| {
            view! {
                <LengthField
                    property=property
                    value=Signal::derive(move || selection.with(read))
                    on_write=write
                    refusal=refusal
                />
            }
        })
    };
    view! {
        <Field label=ambre_commands::tr!("Column width")>
            {field(panel::COL_WIDTH, |s| s.width, LineSize::ColWidth)}
        </Field>
        <Field label=ambre_commands::tr!("Row height")>
            {field(panel::ROW_HEIGHT, |s| s.height, LineSize::RowHeight)}
        </Field>
    }
    .into_any()
}
