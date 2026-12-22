//! The groups of the rows and columns section of the panel: the inserts of
//! an axis and its delete, then the Size group.

use ambre_chrome::{ActionButton, ActionFace, ActionGroup, Field, LengthField};
use ambre_core::{Commands, Doc, Px, StaticKey};
use leptos::prelude::*;

use crate::ui::commands as registry;
use crate::ui::panel;

/// The trash of a lone delete of the panel, whatever glyph the command
/// draws in the bar and the menu (`CHROME-572`).
fn trash_of(_: &ambre_chrome::commands::Command) -> Option<icondata::Icon> {
    Some(icondata::LuTrash)
}

/// One group of the rows and columns section: its caption above its buttons
/// (`CHROME-420`). Each insert is a text action that leads with the icon of
/// its command and reads its direction (`CHROME-401`, `CHROME-404`). The
/// delete shows its trash alone, and its tooltip names the axis
/// (`CHROME-402`, `CHROME-422`, `CHROME-572`).
pub(super) fn axis_group(
    group: panel::AxisGroup,
    on_command: Callback<StaticKey<Commands>>,
) -> AnyView {
    let find = |id| ambre_chrome::commands::find(registry::COMMANDS, id);
    let inserts = group
        .inserts
        .iter()
        .filter_map(|&(id, words)| find(id).map(|c| (c, words)))
        .map(|(c, words)| {
            view! {
                <ActionButton command=c icon_of=crate::chrome::icons::of on_command=on_command label=Some(words) />
            }
        })
        .collect_view();
    // The panel draws the trash of the mockup's panel, which stands alone.
    // The bar and the menu draw the band of the axis (`CHROME-572`).
    let delete = find(group.delete).map(|c| {
        view! {
            <ActionButton command=c icon_of=trash_of on_command=on_command face=ActionFace::Icon />
        }
    });
    view! { <ActionGroup caption=group.caption()>{inserts}{delete}</ActionGroup> }.into_any()
}

/// The Size group that ends the rows and columns section: a column width
/// field, then a row height field, in pixels before the zoom (`CHROME-650`).
/// A typed size goes to each line the selection spans (`TRAME-UI-221`,
/// `TRAME-UI-222`). A size outside the range of its axis is refused: the
/// field says why, and nothing is sent (`TRAME-UI-223`).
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
        <Field label=ambre_commands::tr!("Column width", "Largeur de colonne")>
            {field(panel::COL_WIDTH, |s| s.width, LineSize::ColWidth)}
        </Field>
        <Field label=ambre_commands::tr!("Row height", "Hauteur de ligne")>
            {field(panel::ROW_HEIGHT, |s| s.height, LineSize::RowHeight)}
        </Field>
    }
    .into_any()
}
