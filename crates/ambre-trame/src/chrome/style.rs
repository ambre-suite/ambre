// ambre-trame/src/chrome/style.rs
// ============================================================================
// The reactive chrome state the toolbars subscribe to. `Toggles` is the history
// enabled state, resolved from the command store, and `StyleState` is the active
// cell's resolved rich style. The inbound `StyleApplied` mirror rides along. Both
// are `Copy` signal bundles that may live inside the `<Router>` subtree.
// ============================================================================

use crate::message::{BorderLine, CellFormat, CellHAlign, CellVAlign, TrameEvent};
use ambre_bus::{Embed, UiEvent};
use ambre_chrome::{Availability, CommandStates};
use ambre_core::Rgb;
use leptos::prelude::*;

use super::commands::{REDO, UNDO};

/// A style attribute a toolbar toggle flips: the variant a click sets.
pub(crate) trait Flip {
    /// The other variant.
    fn flipped(self) -> Self;
}

impl Flip for ambre_core::Weight {
    fn flipped(self) -> Self {
        match self {
            Self::Regular => Self::Bold,
            Self::Bold => Self::Regular,
        }
    }
}

impl Flip for ambre_core::Slant {
    fn flipped(self) -> Self {
        match self {
            Self::Upright => Self::Italic,
            Self::Italic => Self::Upright,
        }
    }
}

impl Flip for ambre_core::Underline {
    fn flipped(self) -> Self {
        match self {
            Self::Plain => Self::Underlined,
            Self::Underlined => Self::Plain,
        }
    }
}

impl Flip for ambre_core::Strikethrough {
    fn flipped(self) -> Self {
        match self {
            Self::Plain => Self::Struck,
            Self::Struck => Self::Plain,
        }
    }
}

/// The Send toggle signals the Trame chrome components subscribe to, resolved
/// once from the launcher's `CommandStates` store. Plain `RwSignal`s, so this is
/// `Copy` and `Send` and may live inside the `<Router>` subtree. The `!Send`
/// store itself, by contrast, is kept outside the reactive tree by the launcher.
#[derive(Clone, Copy)]
pub struct Toggles {
    /// Undo/Redo availability (Loro `UndoManager` stacks), driving the matching
    /// buttons' `disabled` state. Fed by [`TrameEvent::UndoState`] via
    /// [`super::mirror_event`].
    pub undo_enabled: RwSignal<Availability>,
    pub redo_enabled: RwSignal<Availability>,
}

impl Toggles {
    /// Resolve the history-enabled signals from a store built over
    /// [`super::COMMANDS`]. Bold/italic now live in [`StyleState`] (the single
    /// style event), not the command store. A command missing from the store
    /// reads as disabled.
    pub fn from_store(store: &CommandStates) -> Self {
        let enabled = |id| {
            store
                .enabled_signal(id)
                .unwrap_or_else(|| RwSignal::new(Availability::Disabled))
        };
        Self {
            undo_enabled: enabled(UNDO),
            redo_enabled: enabled(REDO),
        }
    }
}

/// The active cell's resolved rich style, mirrored into `Copy` signals so the
/// formatting toolbar's selects/swatches/toggles reflect the selection. Fed by
/// [`TrameEvent::StyleApplied`] via [`apply_style_event`] -- this is the single
/// style event, so bold/italic live here too. Lives in the `<Router>` subtree.
#[derive(Clone, Copy)]
pub struct StyleState {
    pub bold: RwSignal<ambre_core::Weight>,
    pub italic: RwSignal<ambre_core::Slant>,
    pub underline: RwSignal<ambre_core::Underline>,
    pub strikethrough: RwSignal<ambre_core::Strikethrough>,
    pub wrap: RwSignal<ambre_core::Wrapping>,
    pub h_align: RwSignal<CellHAlign>,
    pub v_align: RwSignal<CellVAlign>,
    /// What the active cell's value is. Lets the alignment control resolve
    /// [`CellHAlign::Auto`] the way the renderer does (numbers right, text left)
    /// so an `Auto` cell shows its de-facto alignment.
    pub numeric: RwSignal<crate::message::CellValueKind>,
    pub format: RwSignal<CellFormat>,
    /// The grouping the active cell renders a number with, `None` for a
    /// family that never groups (`TRAME-331`).
    pub grouping: RwSignal<Option<crate::message::Grouping>>,
    /// Borders popover picker state: the stroke style and colour the next preset
    /// click applies. Seeded (best-effort) from the active cell's first present
    /// edge so reopening the popover shows the cell's current pen.
    pub border_line: RwSignal<BorderLine>,
    pub border_color: RwSignal<Option<Rgb>>,
    pub fg: RwSignal<Option<Rgb>>,
    pub bg: RwSignal<Option<Rgb>>,
    pub font: RwSignal<Option<ambre_core::FontFamily>>,
    pub size: RwSignal<Option<ambre_core::FontSize>>,
    /// Whether the active cell is part of a merge, driving the toolbar's
    /// merge/unmerge toggle pressed state.
    pub merged: RwSignal<crate::message::Merge>,
    /// The marks a number pattern is typed with, those of the workbook
    /// (`TRAME-436`).
    pub marks: RwSignal<crate::message::PatternMarks>,
    /// The symbol of the workbook's currency, which the format list names
    /// beside `Currency` (`CHROME-381`).
    pub currency: RwSignal<&'static str>,
    /// The link the active cell stores, which the link field of the panel
    /// shows (`TRAME-UI-227`).
    pub link: RwSignal<Option<ambre_core::LinkUrl>>,
}

impl Default for StyleState {
    fn default() -> Self {
        Self::new()
    }
}

impl StyleState {
    /// Build a fresh state with every control at its default value.
    pub fn new() -> Self {
        Self {
            bold: RwSignal::new(ambre_core::Weight::Regular),
            italic: RwSignal::new(ambre_core::Slant::Upright),
            underline: RwSignal::new(ambre_core::Underline::Plain),
            strikethrough: RwSignal::new(ambre_core::Strikethrough::Plain),
            wrap: RwSignal::new(ambre_core::Wrapping::Overflow),
            h_align: RwSignal::new(CellHAlign::Auto),
            v_align: RwSignal::new(CellVAlign::Bottom),
            numeric: RwSignal::new(crate::message::CellValueKind::Text),
            format: RwSignal::new(CellFormat::General),
            grouping: RwSignal::new(None),
            border_line: RwSignal::new(BorderLine::Solid),
            border_color: RwSignal::new(None),
            fg: RwSignal::new(None),
            bg: RwSignal::new(None),
            font: RwSignal::new(None),
            size: RwSignal::new(None),
            merged: RwSignal::new(crate::message::Merge::default()),
            marks: RwSignal::new(crate::message::PatternMarks::default()),
            currency: RwSignal::new(ambre_client_core::EURO),
            link: RwSignal::new(None),
        }
    }
}

/// Mirror a [`TrameEvent::StyleApplied`] into the toolbar's [`StyleState`],
/// and the currency and the marks of a [`TrameEvent::LocaleState`]. A no-op for any other
/// event; the launcher calls it for every event it relays.
pub fn apply_style_event<S: Embed<TrameEvent>, P: ambre_bus::ChannelPlane>(
    s: &StyleState,
    ev: &UiEvent<S, P>,
) {
    if let Some(TrameEvent::LocaleState { document, .. }) = ev.viewport_event() {
        s.currency.set(document.currency_symbol());
        s.marks
            .set(crate::message::PatternMarks::of(&document.forms()));
    }
    if let Some(TrameEvent::StyleApplied {
        style,
        bold,
        italic,
        merged,
        numeric,
        link,
        ..
    }) = ev.viewport_event()
    {
        s.link.set(link.as_deref().cloned());
        s.bold.set(*bold);
        s.italic.set(*italic);
        s.merged.set(*merged);
        s.underline.set(style.underline);
        s.strikethrough.set(style.strikethrough);
        s.wrap.set(style.wrap);
        s.h_align.set(style.h_align);
        s.v_align.set(style.v_align);
        s.numeric.set(*numeric);
        s.format.set(style.format.clone());
        s.grouping.set(style.shown_grouping());
        // The borders pen (line style + colour) is user-owned and sticky: it is
        // NOT reseeded from the selected cell. Seeding it here would clobber an
        // explicit pick every time the selection emits `StyleApplied`, making the
        // line-style picker revert to the cell's current edge
        // (`trame-cell-styles`).
        s.fg.set(style.fg);
        s.bg.set(style.bg);
        s.font.set(style.font.clone());
        s.size.set(style.size);
    }
}
