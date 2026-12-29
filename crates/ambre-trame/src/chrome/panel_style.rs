// ambre-trame/src/chrome/panel_style.rs
// ============================================================================
// The number format and the fill of the cells. The sheet's panel and the
// range bar share them: one copy of each view serves both (`CHROME-246`).
// ============================================================================

use crate::message::{CellFormat, StylePatch};
use ambre_chrome::commands::Reach;
use ambre_chrome::{ChoiceRow, ChoiceView, Select};
use ambre_core::Rgb;
use ambre_core::index::Pos;
use leptos::prelude::*;

use super::color::theme_bg_default;
use super::number_pattern_panel::PatternForm;
use super::panel::{label, reach};
use super::popovers::{ColorPopover, NUMBER_FORMATS};
use super::style::StyleState;
use crate::ui::number_pattern_form_state::OwnForm;
use crate::ui::panel;

/// The number format list of the cells, which the panel and the range bar
/// share: one copy of the view serves both (`CHROME-246`). The panel shows
/// the current format; the bar names the list, as the mockup's `Format`
/// button does (`caption`). The panel's list ends on a pattern of one's own,
/// whose form is `own`; the bar has no room for a form (`TRAME-UI-385`).
pub(super) fn number_format(
    style: StyleState,
    on_style: Callback<StylePatch>,
    caption: Option<(icondata::Icon, String)>,
    own: Option<PatternForm>,
) -> AnyView {
    let selected = Signal::derive(move || {
        if own.is_some_and(|own| own.shows() == OwnForm::Shown) {
            return Some(Pos::<ChoiceRow>::from_usize(NUMBER_FORMATS.len()));
        }
        let format = style.format.get();
        NUMBER_FORMATS
            .iter()
            .position(|(f, _)| *f == format)
            .map(Pos::<ChoiceRow>::from_usize)
    });
    let pick = Callback::new(move |p: Pos<ChoiceRow>| {
        let family = p.to_index().and_then(|i| NUMBER_FORMATS.get(i));
        let family = family.map(|(f, _)| f.clone());
        match (own, family) {
            (Some(own), family) => own.pick(family),
            (None, Some(family)) => on_style.run(StylePatch {
                format: Some(family),
                ..Default::default()
            }),
            (None, None) => {}
        }
    });
    // The currency names the symbol of the workbook's locale, so a new
    // locale rebuilds the list (`CHROME-381`).
    (move || {
        let currency = style.currency.get();
        let choices = NUMBER_FORMATS
            .iter()
            .map(|(f, l)| {
                let name = ambre_commands::shown(l);
                ChoiceView::text(match f {
                    CellFormat::Currency => format!("{name} \u{b7} {currency}"),
                    _ => name.to_owned(),
                })
            })
            .chain(own.map(|_| ChoiceView::text(ambre_commands::tr!("Your own pattern"))))
            .collect::<Vec<_>>();
        view! {
            <Select
                label=label(panel::NUMBER_FORMAT)
                choices=choices
                selected=selected
                on_pick=pick
                placeholder=ambre_commands::tr!("Custom")
                reach=Reach::Property(panel::NUMBER_FORMAT)
                caption=caption.clone()
            />
        }
    })
    .into_any()
}

/// The fill of the cells, which the panel and the range bar share.
pub(super) fn fill(
    style: StyleState,
    theme: RwSignal<ambre_canvas::Theme>,
    on_style: Callback<StylePatch>,
) -> AnyView {
    view! {
        <span class="ambre-kit-control" data-reach=reach(panel::FILL)>
            <ColorPopover
                title=label(panel::FILL)
                icon=icondata::LuPaintBucket
                current=style.bg
                default=Signal::derive(move || theme_bg_default(theme.get()))
                reset_label=ambre_commands::tr!("No fill (transparent)")
                on_pick=Callback::new(move |bg: Option<Rgb>| {
                    on_style.run(StylePatch { bg: Some(bg), ..Default::default() })
                })
            />
        </span>
    }
    .into_any()
}
