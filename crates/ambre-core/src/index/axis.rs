//! The axis marker, and the capability traits an axis opts in to.

use super::*;

/// The marker of one axis: the rows of a sheet, the pages of a layout.
///
/// The marker is an uninhabited type: it names the axis and holds no value.
/// The trait is open, because the axes live in the crates that index them.
///
/// The marker derives `PartialEq` and `Eq`. A position, a len and a
/// difference derive their equality, since only a derive makes it structural.
/// A constant such as `Pos::<Row>::ZERO` then works as a match pattern. The
/// derive bounds the marker, and this supertrait meets that bound.
pub trait Axis: Eq + Sized + 'static {
    /// The name `Debug` prints before the kind of value: `RowCount(3)`,
    /// `RowPos(3)`. A len prints as the hand-written count type of its axis
    /// printed; a position prints the kind `Pos` after the name.
    const NAME: crate::StaticKey<crate::DebugNames>;
}

/// An axis whose positions a reader sees as numbers: a page, a slide.
///
/// The axis counts from zero, and a reader counts from one. [`Pos::number`]
/// is the one way from the position to that number.
pub trait Numbered: Axis {
    /// The number a reader sees.
    type Number;

    /// The number a reader sees for `pos`.
    fn number_of(pos: Pos<Self>) -> Self::Number;
}

/// An axis whose len a reader sees: [`Len`] of it implements `Display`
/// as the bare number.
pub trait Shown: Axis {}

/// An axis whose positions wrap: past the last comes the first.
///
/// A mention list or a match cursor wraps by design. A page, a row or a line
/// that wraps is a bug, so [`Pos::wrapped`] exists only on an axis that opts
/// in here.
pub trait Circular: Axis {}

/// An axis whose len is a len of axis `B`: the same number of things.
///
/// The impl states the condition under which the two axes count the same
/// thing. [`Len::as_axis`] then crosses from one axis to the other. A
/// position does not cross: the two axes may start at different places, as a
/// window of pages starts at some page of the document. A crossing back is
/// its own impl.
pub trait MeasuresAs<B: Axis>: Axis {}

/// An axis whose positions are the positions of axis `B`, one for one: both
/// start at the same place and count the same thing.
///
/// [`Pos::as_axis`] and [`Span::as_axis`] then cross from one axis to the
/// other, and a len crosses through [`MeasuresAs`]. A crossing back is its
/// own impl.
pub trait MapsTo<B: Axis>: MeasuresAs<B> {}
