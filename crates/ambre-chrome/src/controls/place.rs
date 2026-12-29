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

/// The space a list keeps to the edge of what the window shows.
const EDGE: Px<Css> = Px::<Css>::new(8.0);

/// A stretch of the height of the viewport.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Stretch {
    pub(super) top: Px<Css>,
    pub(super) bottom: Px<Css>,
}

/// Where a list of `tall` px hangs from a button at `button`, `gap` away from
/// it, in the part of the page `seen`. It opens downward when it fits there,
/// or when there is as much room below as above. Else it opens upward. It is
/// cut to the room of its side, and scrolls.
pub(super) fn hang(button: Stretch, tall: Px<Css>, gap: Px<Css>, seen: Stretch) -> Stretch {
    let below = (seen.bottom - EDGE - button.bottom - gap).max(Px::<Css>::ZERO);
    let above = (button.top - gap - seen.top - EDGE).max(Px::<Css>::ZERO);
    if tall <= below || below >= above {
        let top = button.bottom + gap;
        Stretch {
            top,
            bottom: top + tall.min(below),
        }
    } else {
        let bottom = button.top - gap;
        Stretch {
            top: bottom - tall.min(above),
            bottom,
        }
    }
}

/// The left edge of a list `wide` px across, centred on `middle`. A list that
/// would leave the window moves back in.
pub(super) fn centred(middle: Px<Css>, wide: Px<Css>) -> Px<Css> {
    let across = web_sys::window()
        .and_then(|w| w.document()?.document_element())
        .map_or(0, |page| page.client_width());
    let last = Px::<Css>::new(across as f32) - EDGE - wide;
    (middle - wide / 2.0).min(last).max(EDGE)
}

/// The part of the page a person sees: the window, less what an on-screen
/// keyboard covers.
pub(super) fn seen() -> Stretch {
    let css = |height: f64| Px::<Css>::new(height as f32);
    let window = web_sys::window();
    let visual = window.as_ref().and_then(web_sys::Window::visual_viewport);
    if let Some(visual) = visual {
        let top = css(visual.offset_top());
        return Stretch {
            top,
            bottom: top + css(visual.height()),
        };
    }
    let height = window
        .and_then(|w| w.inner_height().ok())
        .and_then(|height| height.as_f64());
    Stretch {
        top: Px::<Css>::ZERO,
        bottom: css(height.unwrap_or_default()),
    }
}

/// The viewport point that a fixed descendant of `el` measures its `left` and
/// `top` from. That point is the corner of the viewport by default. An
/// ancestor with a transform, a filter, a perspective or a containment holds
/// its fixed descendants, as a floating bar centred by a transform does. The
/// point is then the corner of what that ancestor scrolls.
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
                    x: Px::<Css>::new(
                        (rect.left() + f64::from(node.client_left() - node.scroll_left())) as f32,
                    ),
                    y: Px::<Css>::new(
                        (rect.top() + f64::from(node.client_top() - node.scroll_top())) as f32,
                    ),
                };
            }
        }
        at = node.parent_element();
    }
    Point::default()
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "place_tests.rs"]
mod tests;
