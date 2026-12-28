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

/// The point where the open `list` of a trigger hangs, [`below`] it. The list
/// goes over its trigger when the foot of the window would cut it
/// (`CHROME-733`). One too tall for either side keeps its foot in the window.
pub(super) fn beside(trigger: &web_sys::Element, list: &web_sys::HtmlElement) -> Point<Px<Css>> {
    /// The margin of the sheet over a list, `--space-2`.
    const GAP: f64 = 4.0;
    let under = below(trigger);
    let Some(window) = web_sys::window()
        .and_then(|w| w.inner_height().ok())
        .and_then(|h| h.as_f64())
    else {
        return under;
    };
    let height = f64::from(list.offset_height());
    let button = trigger.get_bounding_client_rect();
    let last = window - height - 2.0 * GAP;
    let y = if button.bottom() <= last {
        return under;
    } else if button.top() - height >= 2.0 * GAP {
        button.top() - height - 2.0 * GAP
    } else {
        last.max(0.0)
    };
    Point {
        y: Px::<Css>::new(y as f32),
        ..under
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
