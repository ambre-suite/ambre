// ambre-trame/src/logic/document/comment_keys.rs
// ============================================================================
// The keys of the comment threads of a sheet (`trame-cell-comments`). The
// root `comments_{sheet}` lives in `schema` beside the other sheet roots;
// `schema` re-exports these keys, so a reader names them through it.
// ============================================================================

ambre_core::crdt_names! {
    /// The keys of one thread map of `comments_{sheet}`
    /// (`trame-cell-comments`).
    pub(crate) enum ThreadKey: FieldKey {
        /// The cell key the thread sits on, a String.
        Anchor = "anchor",
        /// Whether the thread is resolved, a `bool`.
        Resolved = "resolved",
        /// The replies, a list of maps keyed by [`ReplyKey`].
        Replies = "replies",
    }
}

ambre_core::crdt_names! {
    /// The keys of one reply map, the five fields a Prose reply holds
    /// beside its id (`TRAME-FEAT-053`).
    pub(crate) enum ReplyKey: FieldKey {
        /// The display name of the writer, or the name an imported file
        /// gave. Shown, and never trusted.
        Author = "author",
        /// The `Id<User>` of the writer, read only where every write binds
        /// to it (`TRAME-FEAT-054`).
        User = "user_id",
        /// The writer's clock, an `i64`.
        Created = "created_at",
        /// The writer's clock at the last correction, an `i64`. Absent until
        /// there is one (`TRAME-FEAT-109`).
        Edited = "edited_at",
        /// The body, a text container.
        Text = "text",
    }
}
