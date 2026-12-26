//! The styles a chart document names.

use std::collections::BTreeMap;

use ambre_core::{Bounded, Bounds, Rgb};
use ambre_opc::dom::{Element, Ns};

/// The automatic styles of a document, by their name.
pub(super) struct Styles<'e> {
    styles: BTreeMap<&'e str, &'e Element>,
    formats: BTreeMap<&'e str, &'e Element>,
}

impl<'e> Styles<'e> {
    pub(super) fn of(root: &'e Element) -> Self {
        let mut found = Self {
            styles: BTreeMap::new(),
            formats: BTreeMap::new(),
        };
        let automatic = root.child(Ns::Office, "automatic-styles");
        for element in automatic.into_iter().flat_map(Element::elements) {
            let Some(name) = element.attr_in(Ns::Style, "name") else {
                continue;
            };
            match element.ns {
                Ns::Style => found.styles.insert(name, element),
                Ns::Number => found.formats.insert(name, element),
                _ => None,
            };
        }
        found
    }

    /// The style `element` names. One it lacks sets nothing.
    pub(super) fn named(&self, element: &'e Element) -> Style<'e> {
        let name = element.attr_in(Ns::Chart, "style-name");
        let style = name.and_then(|name| self.styles.get(name)).copied();
        let format = style
            .and_then(|style| style.attr_in(Ns::Style, "data-style-name"))
            .and_then(|name| self.formats.get(name));
        Style {
            chart: style.and_then(|style| style.child(Ns::Style, "chart-properties")),
            graphic: style.and_then(|style| style.child(Ns::Style, "graphic-properties")),
            format: format.copied(),
        }
    }
}

/// One style.
#[derive(Clone, Copy)]
pub(super) struct Style<'e> {
    chart: Option<&'e Element>,
    graphic: Option<&'e Element>,
    format: Option<&'e Element>,
}

impl<'e> Style<'e> {
    /// The word the `chart:` property `name` holds.
    pub(super) fn word(self, name: &str) -> Option<&'e str> {
        self.chart?.attr_in(Ns::Chart, name)
    }

    /// Whether the `chart:` property `name` is set.
    pub(super) fn is_set(self, name: &str) -> bool {
        self.word(name) == Some("true")
    }

    /// The number the `chart:` property `name` holds.
    pub(super) fn number<B: Bounds<Repr = f64>>(self, name: &str) -> Option<Bounded<B>> {
        self.word(name)?.parse().ok().and_then(Bounded::new)
    }

    pub(super) fn drawn(self, name: &str) -> Option<&'e str> {
        self.graphic?.attr_in(Ns::Draw, name)
    }

    pub(super) fn fill(self) -> Option<Rgb> {
        self.drawn("fill-color").and_then(rgb)
    }

    pub(super) fn stroke(self) -> Option<Rgb> {
        self.graphic?.attr_in(Ns::Svg, "stroke-color").and_then(rgb)
    }

    /// Whether the style writes its numbers in a form of its own, and not in
    /// that of the cells.
    pub(super) fn has_own_format(self) -> bool {
        let Some(format) = self.format else {
            return false;
        };
        if self.is_set("link-data-style-to-source") {
            return false;
        }
        let general = format.child(Ns::Number, "number").is_some_and(|number| {
            let of = |name| number.attr_in(Ns::Number, name);
            of("decimal-places").is_none() && of("grouping") != Some("true")
        });
        !(format.is(Ns::Number, "number-style") && general)
    }
}

/// `#4f81bd` as a colour.
fn rgb(text: &str) -> Option<Rgb> {
    let hex = text.strip_prefix('#').filter(|hex| hex.len() == 6)?;
    u32::from_str_radix(hex, 16).ok().map(Rgb::from_bits)
}
