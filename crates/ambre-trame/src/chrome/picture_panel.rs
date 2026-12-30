//! The section of the panel over a selected picture, wasm-only
//! (`features/ambre-spec-trame-sheet-pictures.md` section 4).

use ambre_chrome::{ActionButton, ActionFace, ActionFlow, PanelSection};
use ambre_core::{Commands, Doc, Px, StaticKey};
use leptos::prelude::*;

use super::DataSignals;
use crate::message::TrameCommand;
use crate::ui::commands as registry;
use crate::ui::picture_panel::{
    ObjectPanel, PICTURE, PICTURE_ACTS, PICTURE_DESCRIPTION, PicturePanel,
};
use ambre_chart_panel::view::text_field;

/// Whether the selected object is a picture.
pub(super) fn picture_selected(data: DataSignals) -> Memo<bool> {
    Memo::new(move |_| {
        data.object
            .with(|object| object.as_ref().and_then(ObjectPanel::picture).is_some())
    })
}

/// The one section over the selected picture.
pub(super) fn picture_sections(
    data: DataSignals,
    on_data: Callback<TrameCommand>,
    on_command: Callback<StaticKey<Commands>>,
) -> Vec<PanelSection> {
    vec![PanelSection::new(
        PICTURE,
        ambre_commands::tr!("Picture"),
        icondata::LuImage,
        move || picture_section(data, on_data, on_command).into_any(),
    )]
}

/// A side of the picture, which its corners change.
fn side(name: &'static str, shown: impl Fn() -> Px<Doc> + Send + Sync + 'static) -> impl IntoView {
    view! {
        <label class="ambre-trame-side">
            <span aria-hidden="true">{name}</span>
            <input
                class="ambre-kit-text"
                type="text"
                aria-label=name
                readonly=true
                prop:value=move || format!("{:.0} px", shown().get())
            />
        </label>
    }
}

fn picture_section(
    data: DataSignals,
    on_data: Callback<TrameCommand>,
    on_command: Callback<StaticKey<Commands>>,
) -> impl IntoView {
    let picture = Memo::new(move |_| {
        data.object
            .with(|object| object.as_ref().and_then(ObjectPanel::picture).cloned())
    });
    let size = Memo::new(move |_| {
        picture.with(|picture| {
            picture
                .as_ref()
                .map(|picture| picture.size)
                .unwrap_or_default()
        })
    });
    let said = Memo::new(move |_| {
        let words = |picture: &PicturePanel| picture.description.clone();
        picture.with(|picture| picture.as_ref().map(words).unwrap_or_default())
    });
    let acts = PICTURE_ACTS
        .iter()
        .filter_map(|&id| ambre_chrome::commands::find(registry::COMMANDS, id));
    view! {
        <div class="ambre-trame-sides">
            {side(ambre_commands::tr!("Width"), move || size.get().width)}
            {side(ambre_commands::tr!("Height"), move || size.get().height)}
        </div>
        {text_field(
            ambre_commands::tr!("Description"),
            PICTURE_DESCRIPTION,
            move || said.get(),
            Signal::derive(String::new),
            move |text| {
                let picture = picture.get_untracked();
                if let Some(picture) = picture {
                    on_data.run(picture.describe(&text));
                }
            },
        )}
        <p class="ambre-trame-protect-note">
            {ambre_commands::tr!("Drag it, or drag its corner: it keeps its shape. It follows the rows and columns under it. A screen reader reads the description.")}
        </p>
        <ActionFlow>
            {acts.map(|command| {
                // One press of the last act loses the picture, so it says so.
                let face = if command.id == registry::DELETE_PICTURE {
                    ActionFace::Text
                } else {
                    ActionFace::Icon
                };
                view! {
                    <ActionButton command icon_of=super::icons::of on_command face />
                }
            }).collect_view()}
        </ActionFlow>
    }
}
