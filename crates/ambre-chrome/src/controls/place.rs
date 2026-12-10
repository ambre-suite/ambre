//! A tooltip and an open list hang on a fixed surface, so they escape the
//! scroll of the panel. These measure the point they hang from.

use ambre_core::{Css, Point, Px};

/// The point under a control's box where its tooltip or its list hangs, in
/// the viewport. A fixed surface escapes the scroll of the panel.
pub(super) fn below(el: &web_sys::Element) -> Point<Px<Css>> {
    let rect = el.get_bounding_client_rect();
    Point {
        x: Px::<Css>::new((rect.left() + rect.width() / 2.0) as f32),
        y: Px::<Css>::new(rect.bottom() as f32),
    }
}

/// The viewport point that a fixed descendant of `el` measures its `left` and
/// `top` from. That point is the corner of the viewport by default. An
/// ancestor with a transform, a filter, a perspective or a containment holds
/// its fixed descendants, as a floating bar centred by a transform does. The
/// point is then the corner of that ancestor.
pub(super) fn fixed_origin(el: &web_sys::Element) -> Point<Px<Css>> {
    let Some(window) = web_sys::window() else {
        return Point::default();
    };
    let mut at = Some(el.clone());
    while let Some(node) = at {
        if let Ok(Some(style)) = window.get_computed_style(&node) {
            let set = |name| {
                let value = style.get_property_value(name).unwrap_or_default();
                !value.is_empty() && value != "none" && value != "auto" && value != "normal"
            };
            let will_change = style.get_property_value("will-change").unwrap_or_default();
            let contain = style.get_property_value("contain").unwrap_or_default();
            let holds = set("transform")
                || set("filter")
                || set("backdrop-filter")
                || set("perspective")
                || will_change.contains("transform")
                || will_change.contains("filter")
                || ["paint", "layout", "strict", "content"]
                    .iter()
                    .any(|word| contain.contains(word));
            if holds {
                let rect = node.get_bounding_client_rect();
                return Point {
                    x: Px::<Css>::new((rect.left() + f64::from(node.client_left())) as f32),
                    y: Px::<Css>::new((rect.top() + f64::from(node.client_top())) as f32),
                };
            }
        }
        at = node.parent_element();
    }
    Point::default()
}
