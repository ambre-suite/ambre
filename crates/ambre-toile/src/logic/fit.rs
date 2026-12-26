//! The box a drawing fills (`toile-elements`).

use kurbo::{Affine, Rect};

/// What brings content drawn in `from` into the box `to`. `None` when it lies
/// there already.
///
/// The document stores an outline, or the samples of a stroke, where the user
/// drew them. A move or a resize writes the box alone, so the content follows
/// its box when it is read. A side with no length has no scale: it moves.
pub(crate) fn refit(from: Rect, to: Rect) -> Option<Affine> {
    const NEAR: f64 = 1e-6;
    let near = |a: f64, b: f64| (a - b).abs() <= NEAR;
    if near(from.x0, to.x0) && near(from.y0, to.y0) && near(from.x1, to.x1) && near(from.y1, to.y1)
    {
        return None;
    }
    let scale = |from: f64, to: f64| {
        let scale = to / from;
        if from > NEAR && scale.is_finite() {
            scale
        } else {
            1.0
        }
    };
    let (x, y) = (
        scale(from.width(), to.width()),
        scale(from.height(), to.height()),
    );
    let fit = Affine::translate(to.origin().to_vec2())
        * Affine::scale_non_uniform(x, y)
        * Affine::translate(-from.origin().to_vec2());
    fit.is_finite().then_some(fit)
}
