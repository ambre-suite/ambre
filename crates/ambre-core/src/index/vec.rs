//! A list indexed by a position on an axis, and its impls.

use super::*;

/// A list indexed by a position on the axis `A`.
pub struct IdxVec<A: Axis, T> {
    items: Vec<T>,
    axis: PhantomData<fn() -> A>,
}

impl<A: Axis, T> IdxVec<A, T> {
    /// An empty collection.
    pub const fn new() -> Self {
        Self::from_vec(Vec::new())
    }

    /// The collection of `items`, the first at [`Pos::ZERO`].
    const fn from_vec(items: Vec<T>) -> Self {
        Self {
            items,
            axis: PhantomData,
        }
    }

    /// The number of items.
    pub fn len(&self) -> Len<A> {
        Len::of(self.items.len())
    }

    /// Whether the collection holds no item.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// The item at `pos`, `None` past the end.
    pub fn get(&self, pos: Pos<A>) -> Option<&T> {
        self.items.get(pos.to_index()?)
    }

    /// The item at `pos`, mutable, `None` past the end.
    pub fn get_mut(&mut self, pos: Pos<A>) -> Option<&mut T> {
        self.items.get_mut(pos.to_index()?)
    }

    /// Appends `item`, and returns the position it takes.
    pub fn push(&mut self, item: T) -> Pos<A> {
        let pos = self.len().as_end();
        self.items.push(item);
        pos
    }

    /// Inserts `item` at `pos`, shifting the items after it.
    ///
    /// # Errors
    ///
    /// Returns the item back when `pos` lies past the end.
    pub fn insert(&mut self, pos: Pos<A>, item: T) -> Result<(), T> {
        match pos.to_index() {
            Some(index) if index <= self.items.len() => {
                self.items.insert(index, item);
                Ok(())
            }
            _ => Err(item),
        }
    }

    /// Removes the item at `pos`, `None` past the end.
    pub fn remove(&mut self, pos: Pos<A>) -> Option<T> {
        let index = pos.to_index().filter(|index| *index < self.items.len())?;
        Some(self.items.remove(index))
    }

    /// The items in order.
    pub fn as_slice(&self) -> &[T] {
        &self.items
    }

    /// The items in order.
    pub fn iter(&self) -> std::slice::Iter<'_, T> {
        self.items.iter()
    }

    /// The item at the first position, `None` when the list is empty.
    pub fn first(&self) -> Option<&T> {
        self.items.first()
    }

    /// The items in order, each one writable in place. The positions stay as
    /// they are: nothing is added or removed.
    pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, T> {
        self.items.iter_mut()
    }

    /// Each item beside its position, in order.
    pub fn iter_enumerated(&self) -> impl Iterator<Item = (Pos<A>, &T)> + '_ {
        self.items
            .iter()
            .enumerate()
            .map(|(index, item)| (Pos::from_usize(index), item))
    }

    /// The span of every position the collection holds.
    pub fn positions(&self) -> Span<A> {
        self.len().span()
    }
}

impl<A: Axis, T> Default for IdxVec<A, T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<A: Axis, T> From<Vec<T>> for IdxVec<A, T> {
    fn from(items: Vec<T>) -> Self {
        Self::from_vec(items)
    }
}

impl<A: Axis, T> FromIterator<T> for IdxVec<A, T> {
    fn from_iter<I: IntoIterator<Item = T>>(items: I) -> Self {
        Self::from_vec(items.into_iter().collect())
    }
}

impl<A: Axis, T> Index<Pos<A>> for IdxVec<A, T> {
    type Output = T;

    /// The item at `pos`. It panics past the end, as a slice index does;
    /// `get` is the call that cannot.
    #[expect(
        clippy::indexing_slicing,
        reason = "the operator keeps the slice contract; `get` is the checked call"
    )]
    fn index(&self, pos: Pos<A>) -> &T {
        &self.items[pos.to_usize()]
    }
}

impl<A: Axis, T> IndexMut<Pos<A>> for IdxVec<A, T> {
    /// The item at `pos`, mutable. It panics past the end, as a slice index
    /// does; `get_mut` is the call that cannot.
    #[expect(
        clippy::indexing_slicing,
        reason = "the operator keeps the slice contract; `get_mut` is the checked call"
    )]
    fn index_mut(&mut self, pos: Pos<A>) -> &mut T {
        &mut self.items[pos.to_usize()]
    }
}

impl<A: Axis, T> IntoIterator for IdxVec<A, T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        self.items.into_iter()
    }
}

impl<'a, A: Axis, T> IntoIterator for &'a IdxVec<A, T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.items.iter()
    }
}

impl<'a, A: Axis, T> IntoIterator for &'a mut IdxVec<A, T> {
    type Item = &'a mut T;
    type IntoIter = std::slice::IterMut<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.items.iter_mut()
    }
}

impl<A: Axis, T: Clone> Clone for IdxVec<A, T> {
    fn clone(&self) -> Self {
        Self::from_vec(self.items.clone())
    }
}

impl<A: Axis, T: PartialEq> PartialEq for IdxVec<A, T> {
    fn eq(&self, other: &Self) -> bool {
        self.items == other.items
    }
}

impl<A: Axis, T: Eq> Eq for IdxVec<A, T> {}

impl<A: Axis, T: Hash> Hash for IdxVec<A, T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.items.hash(state);
    }
}

/// The items as a plain sequence: an arena that crosses a wire reads back with
/// each position naming the item it named.
impl<A: Axis, T: Serialize> Serialize for IdxVec<A, T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.items.serialize(serializer)
    }
}

impl<'de, A: Axis, T: Deserialize<'de>> Deserialize<'de> for IdxVec<A, T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Vec::<T>::deserialize(deserializer).map(Self::from_vec)
    }
}

/// `NAME` and the kind, then the items: `RowVec([..])`.
impl<A: Axis, T: fmt::Debug> fmt::Debug for IdxVec<A, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}Vec(", A::NAME.as_str())?;
        f.debug_list().entries(&self.items).finish()?;
        f.write_str(")")
    }
}
