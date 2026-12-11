//! The controls of the board section of the panel: the grounds a board lies
//! on, its grid and its snap.

use super::*;

/// Ask the view for one write of the board section.
pub(super) fn ask(look: RwSignal<crate::ui::grid::BoardLook>, edit: crate::message::BoardEdit) {
    look.update(|l| l.asked = Some(edit));
}

/// The grounds a board lies on, as three swatches: the ground of the theme,
/// white and the dark ink of the mockup. The board's own is pressed, and a
/// press writes another (`CHROME-334`, `TOILE-UI-430`).
pub(super) fn grounds(look: RwSignal<crate::ui::grid::BoardLook>) -> AnyView {
    let swatches = crate::ui::grid::GROUNDS
        .iter()
        .map(|g| {
            let ground = g.ground;
            let name = ambre_commands::shown(&g.name);
            view! {
                <button
                    class="ambre-swatch"
                    data-empty="false"
                    aria-label=name
                    title=name
                    aria-pressed=move || Pressed::from_bool(look.with(|l| l.ground) == ground).aria()
                    style:background-color=css_of(g.swatch)
                    on:mousedown=|ev| ev.prevent_default()
                    on:click=move |_| ask(look, crate::message::BoardEdit::Ground(ground))
                ></button>
            }
        })
        .collect_view();
    view! {
        <span
            class="ambre-kit-colour toile-swatches"
            data-reach=ambre_chrome::commands::Reach::Property(panel::BACKGROUND).marker()
        >
            {swatches}
        </span>
    }
    .into_any()
}

/// The CSS colour of `c`, opaque.
pub(super) fn css_of(c: Rgba) -> String {
    let [r, g, b, _] = c.channels();
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// The grid of this user, named by `unit`, the unit of the board: the dots,
/// or none. A pick of the other choice runs the grid command of the status
/// bar, so both controls show one state (`CHROME-334`, `CHROME-365`).
///
/// The choices are visual, so the button previews `shown`, the grid this user
/// shows now, and each row previews its own (`CHROME-434`).
pub(super) fn grid_select(
    look: RwSignal<crate::ui::grid::BoardLook>,
    on_command: Callback<StaticKey<Commands>>,
    unit: Px<Board>,
    shown: crate::ui::grid::GridShown,
) -> AnyView {
    use crate::ui::grid::GridShown;
    use ambre_core::index::Pos;
    // The unit the board paints on, the base one when its register holds
    // none. A unit is a whole number of pixels in practice; `f32` prints it
    // with no decimal, and Main already formats `f32`.
    let unit = crate::ui::grid::GridUnit::of_register(unit).get().get() as f32;
    let dots = format!("{} \u{b7} {unit} px", ambre_commands::tr!("Dots", "Points"));
    let none = ambre_commands::tr!("None", "Aucune").to_owned();
    let caption = match shown {
        GridShown::Shown => (GRID_DOTS, dots.clone()),
        GridShown::Hidden => (GRID_NONE, none.clone()),
    };
    let choices = vec![
        ChoiceView::icon(dots, GRID_DOTS),
        ChoiceView::icon(none, GRID_NONE),
    ];
    let place = |g: GridShown| match g {
        GridShown::Shown => 0,
        GridShown::Hidden => 1,
    };
    view! {
        <Select
            label=ambre_commands::tr!("Grid", "Grille").to_owned()
            choices=choices
            selected=Signal::derive(move || Some(Pos::<ChoiceRow>::from_usize(place(look.with(|l| l.grid)))))
            on_pick=Callback::new(move |p: Pos<ChoiceRow>| {
                if p.to_usize() != place(look.with_untracked(|l| l.grid)) {
                    on_command.run(crate::ui::menu_bar::GRID);
                }
            })
            reach=ambre_chrome::commands::Reach::Command(crate::ui::menu_bar::GRID)
            caption=Some(caption)
        />
    }
    .into_any()
}

/// The preview of a grid of dots, on the button of the grid list and on its
/// row (`CHROME-434`).
pub(super) const GRID_DOTS: icondata::Icon = icondata::LuGrip;

/// The preview of no grid: the bare ground.
pub(super) const GRID_NONE: icondata::Icon = icondata::LuSquare;

/// The snap of the board, as On or Off; a pick writes it (`CHROME-334`,
/// `TOILE-UI-429`).
pub(super) fn snap_select(look: RwSignal<crate::ui::grid::BoardLook>) -> AnyView {
    use crate::message::GridSnap;
    use ambre_core::index::Pos;
    let values = [GridSnap::Snapped, GridSnap::Free];
    let choices = vec![
        ChoiceView::text(ambre_commands::tr!("On", "Oui")),
        ChoiceView::text(ambre_commands::tr!("Off", "Non")),
    ];
    view! {
        <Select
            label=prop(panel::SNAP).title.pick(&ambre_chrome::language()).into_string()
            choices=choices
            selected=Signal::derive(move || {
                let snap = look.with(|l| l.snap);
                values.iter().position(|v| *v == snap).map(Pos::<ChoiceRow>::from_usize)
            })
            on_pick=Callback::new(move |p: Pos<ChoiceRow>| {
                if let Some(&snap) = values.get(p.to_usize()) {
                    ask(look, crate::message::BoardEdit::Snap(snap));
                }
            })
            reach=ambre_chrome::commands::Reach::Property(panel::SNAP)
        />
    }
    .into_any()
}
