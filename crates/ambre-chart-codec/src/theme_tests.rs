//! The accents of the written theme.

use ambre_chart::ChartInks;
use ambre_core::Payload;
use ambre_opc::dom::{self, Element, Ns};

use super::{SLOTS, THEME};

/// `CHART-053`: each accent is the colour the painter gives its place.
#[test]
fn the_accents_of_the_theme_are_the_colours_of_a_chart() {
    let root = dom::parse(&Payload::new(THEME.as_bytes().to_vec())).expect("a theme that reads");
    let accents: Vec<String> = root
        .path(Ns::A, &["themeElements", "clrScheme"])
        .into_iter()
        .flat_map(Element::elements)
        .filter(|slot| slot.name().starts_with("accent"))
        .filter_map(|slot| slot.child(Ns::A, "srgbClr")?.attr("val"))
        .map(str::to_owned)
        .collect();
    let drawn = ChartInks::LIGHT.series.map(|colour| {
        let [r, g, b, _] = colour.to_rgba8().to_u8_array();
        format!("{r:02X}{g:02X}{b:02X}")
    });
    assert_eq!(accents, drawn);
    let slots = SLOTS.map(|slot| {
        let [r, g, b] = slot.channels();
        format!("{r:02X}{g:02X}{b:02X}")
    });
    assert_eq!(slots, drawn);
}
