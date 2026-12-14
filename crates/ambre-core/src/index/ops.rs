//! The operators a position, a len and a delta allow, and the `Display` of a
//! len.

use super::*;

impl<A: Axis> Add<Len<A>> for Pos<A> {
    type Output = Pos<A>;

    fn add(self, len: Len<A>) -> Pos<A> {
        Pos::new(self.raw.saturating_add(len.raw))
    }
}

impl<A: Axis> AddAssign<Len<A>> for Pos<A> {
    fn add_assign(&mut self, len: Len<A>) {
        *self = *self + len;
    }
}

impl<A: Axis> Sub<Len<A>> for Pos<A> {
    type Output = Pos<A>;

    fn sub(self, len: Len<A>) -> Pos<A> {
        self.saturating_sub(len)
    }
}

impl<A: Axis> SubAssign<Len<A>> for Pos<A> {
    fn sub_assign(&mut self, len: Len<A>) {
        *self = *self - len;
    }
}

impl<A: Axis> Add<Delta<A>> for Pos<A> {
    type Output = Pos<A>;

    fn add(self, delta: Delta<A>) -> Pos<A> {
        self.saturating_offset(delta)
    }
}

impl<A: Axis> AddAssign<Delta<A>> for Pos<A> {
    fn add_assign(&mut self, delta: Delta<A>) {
        *self = *self + delta;
    }
}

impl<A: Axis> Sub for Pos<A> {
    type Output = Delta<A>;

    fn sub(self, other: Pos<A>) -> Delta<A> {
        Delta::new(self.widen() - other.widen())
    }
}

impl<A: Axis> Add for Len<A> {
    type Output = Len<A>;

    fn add(self, other: Len<A>) -> Len<A> {
        Len::new(self.raw.saturating_add(other.raw))
    }
}

impl<A: Axis> AddAssign for Len<A> {
    fn add_assign(&mut self, other: Len<A>) {
        *self = *self + other;
    }
}

impl<A: Axis> Add for Delta<A> {
    type Output = Delta<A>;

    fn add(self, other: Delta<A>) -> Delta<A> {
        Delta::new(self.raw.saturating_add(other.raw))
    }
}

impl<A: Axis> Sum for Delta<A> {
    fn sum<I: Iterator<Item = Delta<A>>>(iter: I) -> Delta<A> {
        iter.fold(Self::ZERO, |sum, delta| sum + delta)
    }
}

impl<A: Shown> fmt::Display for Len<A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.raw.fmt(f)
    }
}
