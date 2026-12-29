// ambre-trame/src/logic/document/pivot_keys.rs
// ============================================================================
// The keys of the pivot tables of a sheet (`trame-pivot-tables`). The root
// `pivots_{sheet}` lives in `schema` beside the other sheet roots; `schema`
// re-exports these keys.
// ============================================================================

ambre_core::crdt_names! {
    /// The keys of one table map of `pivots_{sheet}`.
    pub(crate) enum PivotKey: FieldKey {
        /// The range it reads, a reference that names its sheet and follows
        /// its cells. Absent, the table asks for one.
        Source = "source",
        /// Whether the rows filled just under the range count too. Absent,
        /// the range is fixed.
        Grows = "grows",
        /// Its first cell, named by its lines, and the place it was written
        /// at. Postcard-encoded whole.
        Corner = "corner",
        /// The fields, a map keyed `"{column uid}/{part}"`. The value holds
        /// the area, the rank in it and the order, postcard-encoded whole. So
        /// a column stands in one area whatever two peers write.
        Fields = "fields",
        /// The figures, a map keyed by a minted id. The value holds the
        /// column, the figure, the share and the rank, postcard-encoded
        /// whole.
        Values = "values",
        /// The labels left out, a map keyed `"{column uid}/{label}"`. A new
        /// label of the source shows.
        Filters = "filters",
        /// Whether the totals show. Absent, they do.
        Totals = "totals",
    }
}

ambre_core::crdt_names! {
    /// What a field reads of its column, at the end of its key.
    pub(crate) enum PartWord {
        Whole = "whole",
        Year = "year",
        Quarter = "quarter",
        Month = "month",
        Day = "day",
    }
}
