// ambre-trame/src/logic/document/floating_keys.rs
// ============================================================================
// The keys of the objects that float over a sheet (`trame-schema`). The root
// `floating_{sheet}` lives in `schema` beside the other sheet roots; `schema`
// re-exports these keys. A chart holds its settings beside them, under the
// keys of `ambre_chart::ChartKey`.
// ============================================================================

ambre_core::crdt_names! {
    /// The keys of one object map of `floating_{sheet}`.
    pub(crate) enum FloatingKey: FieldKey {
        /// What the object is, a word of [`FloatingWord`].
        Kind = "kind",
        /// The corner of the object: the cell, named by its lines, the inset
        /// and the point it stood at. Postcard-encoded whole.
        Anchor = "anchor",
        /// The width and the height, postcard-encoded whole.
        Size = "size",
        /// How a file of Excel ties it to its cells. Absent, it moves.
        Tie = "tie",
        /// Its place in the stack, an `f64`. Equal ones stand by id.
        Stack = "stack",
        /// The text a screen reader hears, a String.
        Description = "description",
        /// The address of the file of a picture, a String.
        Media = "media",
        /// The range a chart reads, a reference that follows its cells.
        Range = "range",
        /// Which lines are the series. Absent, the columns.
        SeriesIn = "series_in",
        /// Whether the first cell of each series is its name. Absent, it is.
        SeriesNames = "series_names",
        /// Whether the first line beside the series labels the places.
        /// Absent, it does.
        PlaceNames = "place_names",
        /// The order of the series: the uid of each line, one space between
        /// two. A line it lacks follows in the order of the range.
        SeriesOrder = "series_order",
        /// The settings of each series, a map keyed `"{line uid}/{setting}"`.
        Series = "series",
        /// The 3D settings of a chart of a file, postcard-encoded whole.
        Solid = "solid",
    }
}

ambre_core::crdt_names! {
    /// The words the keys of an object hold.
    pub(crate) enum FloatingWord {
        Chart = "chart",
        Picture = "picture",
        MovesAndSizes = "sizes",
        Fixed = "fixed",
        Rows = "rows",
    }
}

/// What ends the key of a series the chart hides.
pub(crate) const HIDDEN_SERIES: &str = "hidden";
