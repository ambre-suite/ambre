// ambre-chrome/src/for_each.rs
// ============================================================================
// The keyed list of the suite, in place of the `For` of leptos
// (`ambre-spec-budgets.md` section 5, the Main instance).
//
// The `For` of leptos is generic over its items, its key and its row view. So
// each call site compiles its own diff, build, rebuild and drop code. This
// `For` erases the three before the list. Each row carries its key behind a
// trait object and its item in a box, and each row view is an `AnyView`. Main
// then holds one copy of the keyed list, and each call site keeps the code of
// its row alone.
//
// The props and the behaviour are those of the leptos `For`: two rows match
// when their keys are equal, as the key type defines it. A file that imports
// this `For` by name shadows the one of the leptos prelude.
// ============================================================================

use std::any::Any;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use leptos::prelude::*;

/// Shows one row per item of `each`, and keeps the view of a row while its key
/// stays in the list.
///
/// Each run of `each` boxes its items, one allocation per row. The lists of
/// the chrome hold tens of rows and change on a user action, never per frame.
#[component]
pub fn For<IF, I, T, EF, N, KF, K>(
    /// Items over which the component iterates.
    each: IF,
    /// The key of an item. A row keeps its view while its key stays.
    key: KF,
    /// The view of one item.
    children: EF,
) -> impl IntoView
where
    IF: Fn() -> I + Send + 'static,
    I: IntoIterator<Item = T> + Send + 'static,
    EF: Fn(T) -> N + Send + Sync + Clone + 'static,
    N: IntoView + 'static,
    KF: Fn(&T) -> K + Send + Clone + 'static,
    K: Eq + Hash + Send + Sync + 'static,
    T: Send + 'static,
{
    let rows = move || {
        each()
            .into_iter()
            .map(|item| Row {
                key: RowKey(Arc::new(key(&item))),
                item: Box::new(item),
            })
            .collect::<Vec<_>>()
    };
    // Each item of the list is a `T` that this call site boxed, so the
    // downcast holds. A failed one shows an empty row and never panics.
    let views: RowView = Arc::new(move |item| match item.downcast::<T>() {
        Ok(item) => children(*item).into_any(),
        Err(_) => ().into_any(),
    });
    keyed_rows(Box::new(rows), views)
}

/// The one keyed list that every call site shares.
fn keyed_rows(rows: Box<dyn Fn() -> Vec<Row> + Send>, views: RowView) -> impl IntoView {
    leptos::prelude::For(
        leptos::prelude::ForProps::builder()
            .each(rows)
            .key(|row: &Row| row.key.clone())
            .children(move |row: Row| views(row.item))
            .build(),
    )
}

/// The view of one erased item. The list clones it into each row.
type RowView = Arc<dyn Fn(Box<dyn Any + Send>) -> AnyView + Send + Sync>;

/// One item and its key, both erased.
struct Row {
    key: RowKey,
    item: Box<dyn Any + Send>,
}

/// The key of a row, whatever the key type of the call site.
#[derive(Clone)]
struct RowKey(Arc<dyn KeyOf>);

impl PartialEq for RowKey {
    fn eq(&self, other: &Self) -> bool {
        self.0.is_same(other.0.as_any())
    }
}

impl Eq for RowKey {}

impl Hash for RowKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.hash_into(state);
    }
}

/// The equality and the hash of a key type, behind a trait object.
trait KeyOf: Send + Sync {
    fn as_any(&self) -> &dyn Any;
    /// Whether `other` is a key of the same type, equal to this one.
    fn is_same(&self, other: &dyn Any) -> bool;
    fn hash_into(&self, state: &mut dyn Hasher);
}

impl<K: Eq + Hash + Send + Sync + 'static> KeyOf for K {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn is_same(&self, other: &dyn Any) -> bool {
        other.downcast_ref::<K>().is_some_and(|other| other == self)
    }

    fn hash_into(&self, mut state: &mut dyn Hasher) {
        self.hash(&mut state);
    }
}
