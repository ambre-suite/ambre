//! The errors a write of the document meets, and the refusal cause each
//! one reads as on the bus.

/// Why a write to the document did not land.
#[derive(Debug)]
pub(crate) enum WriteError {
    /// The CRDT engine refused the write.
    Engine(loro::LoroError),
    /// The engine gave up diffing a whole body's new text.
    TextUpdate(loro::UpdateTimeoutError),
    /// A part of the document the write needs was not there, or could not be
    /// made. The cause names it, and its sentence reads in the log and the
    /// refusal alike.
    Refused(RefusalCause),
    /// A write that names its author, made before the session named its user.
    NoIdentity,
}

/// Which part of the document a refused write needed: one variant per cause,
/// so a caller and a test match the cause, never its sentence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RefusalCause {
    /// A comment entry carries no reply list.
    NoReplyList,
    /// A row appended to a table holds no cell.
    AppendedRowEmpty,
    /// A block's attribute map refused a child container.
    AttrMapRefused,
    /// A band block got no name.
    BandBlockUnnamed,
    /// A band register refused its alignment.
    BandAlignRefused,
    /// A band register refused a setting.
    BandSettingRefused,
    /// A block refused its attribute map.
    BlockAttrsRefused,
    /// A block left the tree before its attributes landed.
    BlockVanished,
    /// The document holds no defaults register, or it refused a font.
    DefaultsRefused,
    /// An export the Logic thread writes reached the document.
    FileByLogic,
    /// A new block left the tree before its style landed.
    NewBlockVanished,
    /// A note block is not in the tree.
    NoteBlockMissing,
    /// A table's region map refused a child container.
    RegionMapRefused,
    /// A reply holds no text container.
    ReplyEmpty,
    /// A table carries no column width list.
    NoWidthList,
    /// The tree refused a band block.
    TreeRefusedBandBlock,
    /// The tree refused a block.
    TreeRefusedBlock,
    /// The tree refused a table cell.
    TreeRefusedCell,
    /// The tree refused a note block.
    TreeRefusedNoteBlock,
    /// The tree refused a table row.
    TreeRefusedRow,
    /// A table's width list refused a child container.
    WidthListRefused,
    /// A paragraph length to write is not a finite number.
    NonFiniteLength,
    /// A tab stop outside the column, or one past the most a paragraph holds.
    TabStopRefused,
    /// A drop cap outside its range (`PROSE-FEAT-381`).
    DropCapRefused,
    /// A page that leaves no room for text (`PROSE-160`).
    PageWithoutContent,
    /// A named style under one of the nine built-in names, or under none
    /// (`PROSE-093`).
    BuiltInStyleName,
}

impl RefusalCause {
    /// The sentence the log and the refusal carry.
    pub(crate) const fn sentence(self) -> &'static str {
        match self {
            Self::NoReplyList => "no reply list",
            Self::AppendedRowEmpty => "the appended row holds no cell",
            Self::AttrMapRefused => "the attribute map refused a container",
            Self::BandBlockUnnamed => "the band block could not be named",
            Self::BandAlignRefused => "the band register refused the alignment",
            Self::BandSettingRefused => "the band register refused the setting",
            Self::BlockAttrsRefused => "the block refused its attribute map",
            Self::BlockVanished => "the block vanished before its attributes landed",
            Self::FileByLogic => "the file is written by the Logic thread, not by the document",
            Self::NewBlockVanished => "the new block vanished before its style landed",
            Self::NoteBlockMissing => "the note block is not in the tree",
            Self::RegionMapRefused => "the region map refused a container",
            Self::ReplyEmpty => "the reply holds no text",
            Self::NoWidthList => "the table carries no width list",
            Self::TreeRefusedBandBlock => "the tree refused a band block",
            Self::DefaultsRefused => "the defaults register refused a font",
            Self::TreeRefusedBlock => "the tree refused a block",
            Self::TreeRefusedCell => "the tree refused a cell",
            Self::TreeRefusedNoteBlock => "the tree refused a note block",
            Self::TreeRefusedRow => "the tree refused a row",
            Self::WidthListRefused => "the width list refused a container",
            Self::NonFiniteLength => "a paragraph length is not a finite number",
            Self::TabStopRefused => {
                "a tab stop outside the column or past the most a paragraph holds"
            }
            Self::DropCapRefused => "a drop cap outside 2 to 5 lines or 0 to 72 points",
            Self::PageWithoutContent => "a page that leaves no room for text",
            Self::BuiltInStyleName => "a named style takes a built-in name or no name",
        }
    }
}

impl std::fmt::Display for RefusalCause {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.sentence())
    }
}

impl From<loro::LoroError> for WriteError {
    fn from(error: loro::LoroError) -> Self {
        Self::Engine(error)
    }
}

impl From<loro::UpdateTimeoutError> for WriteError {
    fn from(error: loro::UpdateTimeoutError) -> Self {
        Self::TextUpdate(error)
    }
}

impl std::fmt::Display for WriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            // The engine's refusal reads as it always has: its debug form.
            Self::Engine(error) => write!(f, "{error:?}"),
            Self::TextUpdate(error) => write!(f, "{error:?}"),
            Self::Refused(cause) => cause.fmt(f),
            Self::NoIdentity => f.write_str("the session has no user"),
        }
    }
}

impl std::error::Error for WriteError {}

/// The refusal a command whose write did not land answers with.
impl From<WriteError> for crate::message::ProseRefusal {
    fn from(error: WriteError) -> Self {
        match error {
            WriteError::NoIdentity => Self::NoIdentity,
            // The author's input, not the engine, is at fault: the refusal
            // says so in the author's terms.
            WriteError::Refused(RefusalCause::NonFiniteLength) => Self::NonFiniteLength,
            WriteError::Refused(RefusalCause::TabStopRefused) => Self::TabStopRefused,
            WriteError::Refused(RefusalCause::DropCapRefused) => Self::DropCapRefused,
            WriteError::Refused(RefusalCause::PageWithoutContent) => Self::PageWithoutContent,
            WriteError::Engine(_) | WriteError::TextUpdate(_) | WriteError::Refused(_) => {
                tracing::warn!("Prose: the engine refused a write: {error}");
                Self::WriteFailed
            }
        }
    }
}
