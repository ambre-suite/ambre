//! The names the view checks read: the types, the fields, the signals and
//! the accepted sites each check knows by name.

/// The file of the drawing trait (`CANVAS-056`).
pub(super) const DRAW_TRAIT_FILE: &str = "crates/ambre-draw/src/surface.rs";

/// The types a drawing primitive takes: geometry and paint. A colour is the
/// `AlphaColor` of the `Srgb` space, and a length is a `Px` of the `Surface`
/// (`CANVAS-056`).
pub(super) const PRIMITIVE_TYPES: &[&str] = &[
    "Rect",
    "Line",
    "AlphaColor",
    "Srgb",
    "Px",
    "Surface",
    "Affine",
    "BezPath",
    "Stroke",
    "Brush",
    "ParleyBrush",
    "GlyphRun",
    // The text a glyph run was shaped from: document content, as the run
    // is, and what the PDF surface writes each glyph's characters from
    // (`PDF-005`).
    "LayoutText",
    "ImageSource",
    // The paints a `Brush` holds by default: an image and a gradient.
    "ImageBrush",
    "ImageData",
    "Gradient",
    // A picture still in its file, which a print surface embeds as it is
    // and a screen surface ignores: a paint, as `ImageData` is (`CANVAS-026`).
    "EncodedImage",
];

/// The parameter names under which a bare number is geometry (`CANVAS-056`).
pub(super) const NUMBER_NAMES: &[&str] = &["width"];

/// The structs holding the shell's signals: the launcher's wiring and each
/// application's relay (`UI-THREAD-059`, `UI-THREAD-060`).
pub(super) const SIGNAL_HOLDERS: &[(&str, &str)] = &[
    ("crates/ambre-app/src/wiring.rs", "Wiring"),
    ("crates/ambre-trame/src/chrome/relay.rs", "TrameRelay"),
    ("crates/ambre-toile/src/chrome/relay.rs", "ToileRelay"),
];

/// A view's own state: the structs of each application's view and render
/// code (`UI-THREAD-059`, `UI-THREAD-003`).
pub(super) const VIEW_STATE: &[&str] = &[
    "crates/ambre-trame/src/ui/",
    "crates/ambre-trame/src/render/",
    "crates/ambre-toile/src/ui/",
    "crates/ambre-prose/src/ui/",
];

/// Each application's relay, which writes signals off its events
/// (`UI-THREAD-003`).
pub(super) const EVENT_RELAYS: &[&str] = &[
    "crates/ambre-trame/src/chrome/relay.rs",
    "crates/ambre-toile/src/chrome/relay.rs",
];

/// The application events a relay and a view both read (`UI-THREAD-003`).
pub(super) const RELAYED_EVENTS: &[&str] = &["TrameEvent", "ToileEvent"];

/// A flag that asks for a repaint holds no state the event carries
/// (`UI-THREAD-003`).
pub(super) const REPAINT_FLAGS: &[&str] = &["needs_full", "data_dirty"];

/// A wrapper holds its payload's state, so a type is read through it.
pub(super) const TYPE_WRAPPERS: &[&str] = &[
    "Option", "Vec", "VecDeque", "Box", "Rc", "Arc", "RefCell", "Cell", "Cow",
];

/// A signal whose payload a reviewer accepts as a primitive, and why
/// (`UI-THREAD-060`). Free text has no unit and no closed set, so a type of
/// its own would name nothing.
pub(super) const BARE_PAYLOAD_ACCEPTED: &[(&str, &str)] = &[
    (
        "crates/ambre-app/src/wiring.rs:Wiring.username",
        "free text: the display name the server reports",
    ),
    (
        "crates/ambre-app/src/wiring.rs:Wiring.formula_ref",
        "free text: the reference label the formula bar shows",
    ),
    (
        "crates/ambre-app/src/wiring.rs:Wiring.formula_text",
        "free text: the cell's raw text, as typed",
    ),
    (
        "crates/ambre-app/src/wiring.rs:Wiring.filter_values",
        "free text: the column's distinct display values",
    ),
    (
        "crates/ambre-trame/src/chrome/relay.rs:TrameRelay.filter_values",
        "free text: the column's distinct display values",
    ),
    (
        "crates/ambre-app/src/wiring.rs:Wiring.presenter_notes",
        "free text: the speaker notes of the slide",
    ),
    (
        "crates/ambre-toile/src/chrome/relay.rs:ToileRelay.presenter_notes",
        "free text: the speaker notes of the slide",
    ),
];

/// A view field a reviewer accepts beside a signal of its type, and why
/// (`UI-THREAD-059`).
pub(super) const ONE_COPY_ACCEPTED: &[(&str, &str)] = &[
    (
        "crates/ambre-trame/src/ui/view/state.rs:TrameView.menu_scope",
        "the host build holds no signal; the scope is written here and into the signal in one call",
    ),
    (
        "crates/ambre-trame/src/ui/view/formula_bar.rs:FormulaBar.action",
        "the host build holds no signal; the frame copies the signal into it and clears the signal once served",
    ),
    (
        "crates/ambre-toile/src/ui/tool/machine.rs:ToolMachine.tool",
        "the host build holds no signal; the frame reads the signal into it and publishes it back",
    ),
    (
        "crates/ambre-toile/src/ui/style.rs:StyleModel.base",
        "the selection's common style, which the inspector shows; the restyle signal carries an edit",
    ),
    (
        "crates/ambre-toile/src/ui/text_shown.rs:StyleFold.base",
        "the accumulator of one fold over the selection, dropped once it fills the model above",
    ),
    (
        "crates/ambre-toile/src/ui/view/state.rs:ToileView.present",
        "the host build holds no signal; one PresentModeChanged event writes it here and into the signal",
    ),
    (
        "crates/ambre-toile/src/ui/view/state.rs:ToileView.show_at",
        "the host build holds no signal; one SlideChanged event writes it here and the relay writes the signal",
    ),
    (
        "crates/ambre-toile/src/ui/viewport.rs:ViewportTransform.zoom",
        "the camera the frame draws at; the frame reads a chip pick from the zoom signal and publishes the camera back",
    ),
    (
        "crates/ambre-toile/src/ui/view/state.rs:ToileView.zoom_published",
        "the zoom the frame last published, which tells a chip pick in the signal from the frame's own write",
    ),
    (
        "crates/ambre-toile/src/ui/present.rs:Transition.cam_to_zoom",
        "the zoom a slide glide ends on, not the zoom the board shows",
    ),
    (
        "crates/ambre-trame/src/ui/grid/state.rs:TrameUiState.zoom",
        "the host build holds no signal; the frame reads a chip pick from the signal and publishes its clamp back",
    ),
    (
        "crates/ambre-trame/src/render/layout.rs:GridLayout.zoom",
        "a copy the walk borrows for one paint, built from the grid state and dropped with the frame",
    ),
    (
        "crates/ambre-prose/src/ui/column.rs:Viewport.zoom",
        "Prose trades no zoom signal: the zoom signal is the canvas apps' status chip",
    ),
];

/// The modules a walk may reach, per application crate, and why each holds
/// no screen state (`CANVAS-074`). A module is the one that declares the
/// item, so a re-export reaches what it names. A module not listed is
/// refused, so a new reach is a reviewed line here.
pub(super) const WALK_REACH: &[(&str, &str, &str)] = &[
    (
        "ambre-toile",
        "crate::logic::fit",
        "what brings an outline into its box, read from the two boxes alone",
    ),
    (
        "ambre-toile",
        "crate::message::flow_shape",
        "the outline of a flow shape, read from its box alone",
    ),
    (
        "ambre-toile",
        "crate::ui::walk::body",
        "the runs, the markers and the place of a body, read from the element alone",
    ),
    (
        "ambre-toile",
        "crate::ui::walk::chart",
        "the layouts of the charts of the view, handed over ready, and their inks",
    ),
    (
        "ambre-toile",
        "crate::ui::walk::ground",
        "the ink of the ground a board lies on, read from the palette and the ground alone",
    ),
    (
        "ambre-toile",
        "crate::ui::walk::ink",
        "the ink of a body on its card or fill, read from the colours alone",
    ),
    (
        "ambre-toile",
        "crate::ui::walk::note",
        "the shadow and the fitted body size of a note, in board units",
    ),
    (
        "ambre-prose",
        "crate::logic::layout::run",
        "the shaped runs the page lays out",
    ),
    (
        "ambre-prose",
        "crate::logic::layout::tabs",
        "the leaders the tabs of a shaped run draw, read off the run alone",
    ),
    (
        "ambre-prose",
        "crate::ui::cache",
        "the run cache, keyed by block and holding no camera",
    ),
    (
        "ambre-prose",
        "crate::ui::walk_run",
        "the glyphs of one run, drawn from the run and its place on the page alone",
    ),
    (
        "ambre-prose",
        "crate::ui::highlight",
        "the highlight types the block paints carry",
    ),
    (
        "ambre-prose",
        "crate::message::picture",
        "the decoded or printed picture a block draws, shared and read-only",
    ),
    (
        "ambre-trame",
        "crate::logic::document::dimensions",
        "the sheet's dimensions",
    ),
    (
        "ambre-trame",
        "crate::logic::hash",
        "the hash table type, which holds no state of its own",
    ),
    (
        "ambre-trame",
        "crate::render",
        "the sheet's layout and cell drawing, in sheet coordinates",
    ),
    (
        "ambre-trame",
        "crate::render::layout",
        "the sheet's layout in sheet coordinates, borrowed for one paint",
    ),
    (
        "ambre-trame",
        "crate::render::cells",
        "the cell drawing, in sheet coordinates",
    ),
    (
        "ambre-trame",
        "crate::render::content",
        "the cell content a paint draws, in sheet coordinates",
    ),
    (
        "ambre-trame",
        "crate::render::grid",
        "the grid lines, in sheet coordinates",
    ),
    (
        "ambre-trame",
        "crate::render::merges",
        "the merged ranges a paint spans, in sheet coordinates",
    ),
    (
        "ambre-toile",
        "crate::logic::animate",
        "the presented element's animated state",
    ),
    (
        "ambre-toile",
        "crate::message::display",
        "the culled display list the Logic thread sends, in board units",
    ),
    (
        "ambre-toile",
        "crate::message::element",
        "the kind of an element the display list carries, which names the host of its body",
    ),
    (
        "ambre-toile",
        "crate::message::style",
        "the style register of an element the display list carries, in board units",
    ),
    (
        "ambre-toile",
        "crate::ui::label",
        "the label geometry, in board units",
    ),
    (
        "ambre-toile",
        "crate::ui::walk::paths",
        "the path geometry of the walk, in board units, beside the walk in its module",
    ),
];
