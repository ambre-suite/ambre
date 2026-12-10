use super::*;
use ambre_core::Doc;

/// A release shows no frame rate, and a development build shows it
/// (`CHROME-238`).
#[test]
fn only_a_development_build_shows_the_diagnostics() {
    assert!(!Build::Release.shows_diagnostics());
    #[cfg(debug_assertions)]
    assert!(Build::Debug.shows_diagnostics());
}

/// A zoom factor is built inside its range, so a reader can divide by it
/// (`UI-THREAD-060`).
#[test]
fn a_zoom_factor_is_clamped_where_it_is_built() {
    assert_eq!(Scale::<Doc, View>::within(5.0, 0.5, 2.0).get(), 2.0);
    assert_eq!(Scale::<Doc, View>::within(0.1, 0.5, 2.0).get(), 0.5);
    assert_eq!(Scale::<Doc, View>::within(f64::NAN, 0.5, 2.0).get(), 1.0);
    assert_eq!(
        Scale::<Doc, View>::within(f64::INFINITY, 0.5, 2.0).get(),
        2.0
    );
    assert!(Scale::<Doc, View>::within(0.0, -1.0, f64::INFINITY).get() > 0.0);
}
