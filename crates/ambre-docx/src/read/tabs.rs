//! The tab stops of a paragraph and of its styles.

use ambre_core::{PrintLength, Pt};

use crate::model::{MAX_TAB_STOPS, TabAlignment, TabLeader, TabStop};
use crate::read::values::twips;
use crate::xml::{Element, Ns};

/// One `w:tab` of a `w:tabs`: a stop it sets, or the position of a stop a
/// style set that it clears.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum TabEntry {
    Set(TabStop),
    Clear(PrintLength<Pt>),
}

/// The entries of the `w:tabs` of a paragraph's properties, in file order.
/// A bar tab draws a rule, not a stop, and is left out.
pub(super) fn read_tabs(properties: Option<&Element>) -> Vec<TabEntry> {
    let Some(tabs) = properties.and_then(|p| p.child(Ns::W, "tabs")) else {
        return Vec::new();
    };
    tabs.elements()
        .filter(|e| e.is(Ns::W, "tab"))
        .filter_map(|tab| {
            let position = twips(tab.w_attr("pos"))?;
            let alignment = match tab.w_attr("val")? {
                "clear" => return Some(TabEntry::Clear(position)),
                "left" | "start" | "num" => TabAlignment::Left,
                "center" => TabAlignment::Center,
                "right" | "end" => TabAlignment::Right,
                "decimal" => TabAlignment::Decimal,
                _ => return None,
            };
            let leader = match tab.w_attr("leader") {
                Some("dot" | "middleDot") => TabLeader::Dotted,
                Some("hyphen") => TabLeader::Dashed,
                Some("underscore" | "heavy") => TabLeader::Line,
                _ => TabLeader::None,
            };
            Some(TabEntry::Set(TabStop {
                position,
                alignment,
                leader,
            }))
        })
        .collect()
}

/// The stops a paragraph lays out with. The entries of its style chain
/// come first, the root style first, then its own. Each one sets or clears
/// the stop at its position. At most [`MAX_TAB_STOPS`], by position.
pub(super) fn merged<'a>(layers: impl Iterator<Item = &'a [TabEntry]>) -> Vec<TabStop> {
    let mut stops: Vec<TabStop> = Vec::new();
    for entry in layers.flatten() {
        let (position, stop) = match *entry {
            TabEntry::Set(stop) => (stop.position, Some(stop)),
            TabEntry::Clear(position) => (position, None),
        };
        stops.retain(|kept| kept.key() != TabStop::key_of(position));
        stops.extend(stop);
    }
    stops.sort_by_key(TabStop::key);
    stops.truncate(MAX_TAB_STOPS);
    stops
}

/// The tests of the tab stop merge.
#[cfg(test)]
#[path = "tabs_tests.rs"]
mod tests;
