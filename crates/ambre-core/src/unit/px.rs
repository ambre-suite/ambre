//! A length in one pixel space, the arithmetic its space allows, and its
//! crossings to the other spaces. The speed of a move on the view lives here
//! too, since a length and a speed each build the other.

use super::*;

/// CSS pixels per millimetre: a CSS pixel is 1/96 inch, an inch is 25.4 mm.
pub const PX_PER_MM: f32 = 96.0 / 25.4;

/// A length, or a coordinate, in the pixel space `S` names.
///
/// The space fixes the number the length holds (`Space::Repr`), so a space
/// never holds two kinds of number. Two lengths of one space add, subtract,
/// and, for a float space, divide into a bare ratio. A float length scales
/// by a bare number of its own float. A product of two lengths does not
/// compile. A length of one space meets a length of another only through a
/// [`Scale`] or a named method.
///
/// `new` wraps the number, and `get` unwraps it for a foreign API. No rule
/// bounds a length, so the type has no fallible constructor. The serde form
/// is the bare number, as `#[serde(transparent)]` writes it.
pub struct Px<S: Space>(S::Repr, PhantomData<fn() -> S>);

impl<S: Space> Px<S> {
    /// The length of zero.
    pub const ZERO: Self = Self(<S::Repr as Scalar>::ZERO, PhantomData);

    /// The length of `value` pixels.
    #[must_use]
    pub const fn new(value: S::Repr) -> Self {
        Self(value, PhantomData)
    }

    /// The number of pixels, for a foreign API that takes the number.
    #[must_use]
    pub const fn get(self) -> S::Repr {
        self.0
    }

    /// The smaller of the two lengths.
    #[must_use]
    pub fn min(self, other: Self) -> Self {
        Self::new(self.0.lesser(other.0))
    }

    /// The larger of the two lengths.
    #[must_use]
    pub fn max(self, other: Self) -> Self {
        Self::new(self.0.greater(other.0))
    }

    /// The length clamped into `lo ..= hi`, never a panic: a NaN reads as
    /// `lo`, and `hi` wins when the bounds cross.
    #[must_use]
    pub fn clamp(self, lo: Self, hi: Self) -> Self {
        Self::new(self.0.greater(lo.0).lesser(hi.0))
    }
}

impl<S: Space> Px<S>
where
    S::Repr: Float,
{
    /// The length without its sign.
    #[must_use]
    pub fn abs(self) -> Self {
        Self::new(self.0.magnitude())
    }

    /// The length rounded to a whole number of pixels.
    #[must_use]
    pub fn round(self) -> Self {
        Self::new(self.0.nearest())
    }

    /// The length rounded down to a whole number of pixels.
    #[must_use]
    pub fn floor(self) -> Self {
        Self::new(self.0.rounded_down())
    }

    /// Whether the length is a finite number.
    #[must_use]
    pub fn is_finite(self) -> bool {
        self.0.finite()
    }
}

impl<S: Space<Repr = i32>> Px<S> {
    /// The length without its sign, in the unsigned integer a texture
    /// coordinate takes.
    #[must_use]
    pub const fn unsigned_abs(self) -> u32 {
        self.0.unsigned_abs()
    }
}

// Every impl below is written by hand. A derive would bound the marker by
// a trait the marker has no use for.
impl<S: Space> Clone for Px<S> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<S: Space> Copy for Px<S> {}

impl<S: Space> Default for Px<S> {
    fn default() -> Self {
        Self::ZERO
    }
}

impl<S: Space> PartialEq for Px<S> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl<S: Space> Eq for Px<S> where S::Repr: Eq {}

impl<S: Space> PartialOrd for Px<S> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        self.0.partial_cmp(&other.0)
    }
}

impl<S: Space> Ord for Px<S>
where
    S::Repr: Ord,
{
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.cmp(&other.0)
    }
}

impl<S: Space> std::hash::Hash for Px<S>
where
    S::Repr: std::hash::Hash,
{
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

/// The space and the number, as `Px<Doc>(12.0)`.
impl<S: Space> std::fmt::Debug for Px<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Px<{}>({:?})", S::NAME.as_str(), self.0)
    }
}

/// The bare number, as an error message prints a dimension.
impl<S: Space> std::fmt::Display for Px<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

/// The bare number, as `#[serde(transparent)]` writes it.
impl<S: Space> Serialize for Px<S> {
    fn serialize<W: Serializer>(&self, serializer: W) -> Result<W::Ok, W::Error> {
        self.0.serialize(serializer)
    }
}

/// The bare number, as `#[serde(transparent)]` reads it.
impl<'de, S: Space> Deserialize<'de> for Px<S> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        S::Repr::deserialize(deserializer).map(Self::new)
    }
}

impl<S: Space> Add for Px<S> {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self::new(self.0 + other.0)
    }
}

impl<S: Space> Sub for Px<S> {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Self::new(self.0 - other.0)
    }
}

impl<S: Space> AddAssign for Px<S> {
    fn add_assign(&mut self, other: Self) {
        self.0 += other.0;
    }
}

impl<S: Space> SubAssign for Px<S> {
    fn sub_assign(&mut self, other: Self) {
        self.0 -= other.0;
    }
}

impl<S: Space> Neg for Px<S>
where
    S::Repr: Neg<Output = S::Repr>,
{
    type Output = Self;
    fn neg(self) -> Self {
        Self::new(-self.0)
    }
}

// rustc refuses a `Mul<S::Repr>` beside `Mul<Scale<..>>` (E0119), so the
// bare factor is written once per float.

/// The length scaled by a bare number.
impl<S: Space<Repr = f32>> Mul<f32> for Px<S> {
    type Output = Self;
    fn mul(self, factor: f32) -> Self {
        Self::new(self.0 * factor)
    }
}

/// The length divided by a bare number.
impl<S: Space<Repr = f32>> Div<f32> for Px<S> {
    type Output = Self;
    fn div(self, divisor: f32) -> Self {
        Self::new(self.0 / divisor)
    }
}

/// The length scaled by a bare number.
impl<S: Space<Repr = f64>> Mul<f64> for Px<S> {
    type Output = Self;
    fn mul(self, factor: f64) -> Self {
        Self::new(self.0 * factor)
    }
}

/// The length divided by a bare number.
impl<S: Space<Repr = f64>> Div<f64> for Px<S> {
    type Output = Self;
    fn div(self, divisor: f64) -> Self {
        Self::new(self.0 / divisor)
    }
}

/// The ratio of two lengths, a bare number.
impl<S: Space> Div for Px<S>
where
    S::Repr: Float,
{
    type Output = S::Repr;
    fn div(self, other: Self) -> S::Repr {
        self.0 / other.0
    }
}

/// The length carried into the space `B` by `scale`.
impl<A: ScalesTo<B>, B: Space> Mul<Scale<A, B>> for Px<A>
where
    A::Repr: Rescale<B::Repr>,
{
    type Output = Px<B>;
    fn mul(self, scale: Scale<A, B>) -> Px<B> {
        Px::new(self.0.scaled(scale.get()))
    }
}

/// The length carried back into the space `A`, before `scale`.
impl<A: ScalesTo<B>, B: Space> Div<Scale<A, B>> for Px<B>
where
    B::Repr: Rescale<A::Repr>,
{
    type Output = Px<A>;
    fn div(self, scale: Scale<A, B>) -> Px<A> {
        Px::new(self.0.unscaled(scale.get()))
    }
}

impl<S: Space> std::iter::Sum for Px<S> {
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        Self::new(iter.map(|length| length.0).sum())
    }
}

impl Px<StoredBoard> {
    /// The coordinate in the `f64` a board is measured in. Every `f32` has an
    /// exact `f64`, so nothing is lost.
    #[must_use]
    pub fn widened(self) -> Px<Board> {
        Px::new(f64::from(self.0))
    }
}

impl Px<Board> {
    /// The length on a drawing surface under the board camera's `zoom`,
    /// in the surface's `f64`, so a padding keeps its precision.
    #[must_use]
    pub fn zoomed_on_surface(self, zoom: Scale<Board, View>) -> Px<Surface> {
        Px::new(self.0 * zoom.get())
    }
}

impl Px<Doc> {
    /// The length on the view at `zoom`.
    #[must_use]
    pub fn zoomed(self, zoom: Scale<Doc, View>) -> Px<View> {
        self * zoom
    }

    /// The length on a drawing surface at `zoom`, scaled in the surface's
    /// `f64` so a sheet far down keeps its precision.
    #[must_use]
    pub fn zoomed_on_surface(self, zoom: Scale<Doc, View>) -> Px<Surface> {
        Px::new(self.0.scaled(zoom.get()))
    }

    /// The length in points.
    #[must_use]
    pub fn to_pt(self) -> PrintLength<Pt> {
        PrintLength::new(self.0 / Pt::DOC_PX)
    }
}

impl Px<View> {
    /// The length in the document, before `zoom`.
    #[must_use]
    pub fn unzoomed(self, zoom: Scale<Doc, View>) -> Px<Doc> {
        self / zoom
    }

    /// The coordinate on the page, for a canvas whose corner sits at
    /// `canvas_origin`. A view pixel is a CSS pixel in size, so only the
    /// origin moves.
    #[must_use]
    pub fn on_page(self, canvas_origin: Px<Css>) -> Px<Css> {
        Px::new(canvas_origin.0 + self.0)
    }

    /// The same length in CSS pixels. A view pixel is a CSS pixel in size, so
    /// a length carries over as it is. A coordinate goes through
    /// [`Self::on_page`] instead.
    #[must_use]
    pub const fn css_length(self) -> Px<Css> {
        Px::new(self.0)
    }

    /// The coordinate on the surface, for a view whose top-left corner sits at
    /// `view_origin` on it: the inverse of [`Px::in_view`].
    #[must_use]
    pub fn on_surface(self, view_origin: Px<Surface>) -> Px<Surface> {
        Px::new(view_origin.0 + f64::from(self.0))
    }

    /// The same length in surface pixels. A view pixel is a surface pixel in
    /// size, and every `f32` has an exact `f64`, so nothing is lost. A
    /// coordinate goes through [`Self::on_surface`] instead.
    #[must_use]
    pub const fn surface_length(self) -> Px<Surface> {
        Px::new(self.0 as f64)
    }

    /// The speed of a move of this length over `span`.
    #[must_use]
    pub fn per(self, span: TimeSpan<FracMs>) -> ViewSpeed {
        ViewSpeed(self.0 / span.get() as f32)
    }
}

impl Px<Css> {
    /// The coordinate on a canvas whose corner sits at `canvas_origin`: the
    /// inverse of [`Px::on_page`].
    #[must_use]
    pub fn in_canvas(self, canvas_origin: Px<Css>) -> Px<View> {
        Px::new(self.0 - canvas_origin.0)
    }

    /// The same length on the view, such as a wheel delta. A view pixel is a
    /// CSS pixel in size (`CANVAS-032`), so a length crosses one for one. A
    /// coordinate takes [`Px::in_canvas`] instead.
    #[must_use]
    pub const fn view_length(self) -> Px<View> {
        Px::new(self.0)
    }
}

impl Px<CanvasCss> {
    /// The same length in surface pixels. A CSS pixel is a surface pixel in
    /// size (`CANVAS-032`), and every `u32` has an exact `f64`, so nothing is
    /// lost.
    #[must_use]
    pub fn surface_length(self) -> Px<Surface> {
        Px::new(f64::from(self.0))
    }
}

impl Px<Surface> {
    /// The coordinate on the view, for a view whose top-left corner sits at
    /// `view_origin` on the surface.
    #[must_use]
    pub fn in_view(self, view_origin: Px<Surface>) -> Px<View> {
        Px::new((self.0 - view_origin.0) as f32)
    }

    /// The same length in view pixels. A surface pixel is a view pixel in size,
    /// so a length carries over as it is. A coordinate goes through
    /// [`Self::in_view`] instead.
    #[must_use]
    pub const fn view_length(self) -> Px<View> {
        Px::new(self.0 as f32)
    }
}

impl Vector<Px<View>> {
    /// The length of the displacement.
    #[must_use]
    pub fn length(self) -> Px<View> {
        Px::new(self.dx.0.hypot(self.dy.0))
    }
}

/// A speed along one axis of the zoomed view, in view pixels per
/// millisecond: what a flick or a glide moves at.
///
/// [`Px::per`] writes one from a move and a span, and [`ViewSpeed::over`]
/// turns it back into a move. The serde form is the bare `f32`.
#[derive(Debug, Clone, Copy, Default, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ViewSpeed(f32);

impl ViewSpeed {
    /// The speed of zero.
    pub const ZERO: Self = Self(0.0);

    /// The speed of `value` view pixels per millisecond.
    #[must_use]
    pub const fn new(value: f32) -> Self {
        Self(value)
    }

    /// The number of view pixels per millisecond, for a foreign API that
    /// takes the float.
    #[must_use]
    pub const fn get(self) -> f32 {
        self.0
    }

    /// The speed without its sign.
    #[must_use]
    pub fn abs(self) -> Self {
        Self(self.0.abs())
    }

    /// The length a move at this speed covers over `span`.
    #[must_use]
    pub fn over(self, span: TimeSpan<FracMs>) -> Px<View> {
        Px::new(self.0 * span.get() as f32)
    }
}

impl Add for ViewSpeed {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self(self.0 + other.0)
    }
}

impl Sub for ViewSpeed {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Self(self.0 - other.0)
    }
}

impl Neg for ViewSpeed {
    type Output = Self;
    fn neg(self) -> Self {
        Self(-self.0)
    }
}

/// The speed scaled by a bare number: a decay, a blend weight.
impl Mul<f32> for ViewSpeed {
    type Output = Self;
    fn mul(self, factor: f32) -> Self {
        Self(self.0 * factor)
    }
}

impl Vector<ViewSpeed> {
    /// The speed along the direction of travel.
    #[must_use]
    pub fn magnitude(self) -> ViewSpeed {
        ViewSpeed(self.dx.0.hypot(self.dy.0))
    }
}
