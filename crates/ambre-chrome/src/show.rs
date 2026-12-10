// ambre-chrome/src/show.rs
// ============================================================================
// The conditional view of the suite, in place of the `Show` of leptos
// (`ambre-spec-budgets.md` section 5, the Main instance).
//
// The `Show` of leptos is generic over its condition and its children, so
// each call site compiles its own build, rebuild and drop code. This `Show`
// takes an erased condition and erased children. Main then holds one copy of
// its render code, and each call site keeps the code of its content alone.
// The props and the behaviour are those of the leptos `Show`. A file that
// imports this `Show` by name shadows the one of the leptos prelude.
// ============================================================================

use leptos::prelude::*;

/// Shows `children` while `when` reads true, and `fallback` otherwise.
///
/// A memo holds the condition, so the content rebuilds only when the
/// condition flips, never on each change that leaves it as it was.
#[component]
pub fn Show(
    /// The content while the condition holds.
    children: ChildrenFn,
    /// The condition, a closure the view reruns when a signal it reads changes.
    #[prop(into)]
    when: Callback<(), bool>,
    /// The content while the condition fails, nothing by default.
    #[prop(optional, into)]
    fallback: ViewFn,
) -> impl IntoView {
    let shown = Memo::new(move |_| when.run(()));
    move || {
        if shown.get() {
            children()
        } else {
            fallback.run()
        }
    }
}
