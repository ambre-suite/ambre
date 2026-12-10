// ambre-toile/src/ui/panel.rs
// ============================================================================
// What the board's context panel shows, and what the context bar repeats
// (`ambre-spec-shell.md` section 2). Pure, so the host tier reads it.
//
// The kind of the selection picks the sections. Nothing selected shows the
// board. Elements show a shape's style and arrangement. An arrow shows a
// connector's style. The bar is a declared list per kind, each entry a control the
// panel shows for that kind (`CHROME-208`).
// ============================================================================

use ambre_commands::{Property, Reach};
use ambre_core::id::{Element, Id};
use ambre_core::{Board, Count, PanelSections, Properties, Px, Radians, StaticKey};

use crate::message::{ElementKind, Elements, ShapeKind, ToileCommand};

use super::menu;
use super::style::{StyleModel, Styled};

/// The board, with nothing selected.
pub const BOARD: StaticKey<PanelSections> = StaticKey::new("toile.board");
/// The frames of the board, with nothing selected.
pub const FRAMES: StaticKey<PanelSections> = StaticKey::new("toile.frames");
/// The place, the size and the rotation of a lone selected shape.
pub const POSITION: StaticKey<PanelSections> = StaticKey::new("toile.position");
/// The fill, the stroke and the opacity of the selected shapes.
pub const SHAPE: StaticKey<PanelSections> = StaticKey::new("toile.shape");
/// The text of the selected shapes.
pub const TEXT: StaticKey<PanelSections> = StaticKey::new("toile.text");
/// The order, the grouping, the lock and the alignment of the selection.
pub const ARRANGE: StaticKey<PanelSections> = StaticKey::new("toile.arrange");
/// The stroke of the selected connector.
pub const CONNECTOR: StaticKey<PanelSections> = StaticKey::new("toile.connector");

/// The fill of a shape.
pub const FILL: StaticKey<Properties> = StaticKey::new("toile.style.fill");
/// The stroke colour of a shape or a connector.
pub const STROKE: StaticKey<Properties> = StaticKey::new("toile.style.stroke");
/// The stroke width of a shape or a connector.
pub const STROKE_WIDTH: StaticKey<Properties> = StaticKey::new("toile.style.stroke_width");
/// The opacity of an element.
pub const OPACITY: StaticKey<Properties> = StaticKey::new("toile.style.opacity");
/// The colour of a text.
pub const TEXT_COLOUR: StaticKey<Properties> = StaticKey::new("toile.style.text_colour");
/// The font family of a text.
pub const FONT: StaticKey<Properties> = StaticKey::new("toile.style.font");
/// The size of a text.
pub const SIZE: StaticKey<Properties> = StaticKey::new("toile.style.size");
/// The weight of a text.
pub const BOLD: StaticKey<Properties> = StaticKey::new("toile.style.bold");
/// The slant of a text.
pub const ITALIC: StaticKey<Properties> = StaticKey::new("toile.style.italic");
/// The underline of a text.
pub const UNDERLINE: StaticKey<Properties> = StaticKey::new("toile.style.underline");
/// The strikethrough of a text.
pub const STRIKETHROUGH: StaticKey<Properties> = StaticKey::new("toile.style.strikethrough");
/// The left edge of a shape, before its rotation.
pub const X: StaticKey<Properties> = StaticKey::new("toile.place.x");
/// The top edge of a shape, before its rotation.
pub const Y: StaticKey<Properties> = StaticKey::new("toile.place.y");
/// The width of a shape.
pub const WIDTH: StaticKey<Properties> = StaticKey::new("toile.place.width");
/// The height of a shape.
pub const HEIGHT: StaticKey<Properties> = StaticKey::new("toile.place.height");
/// The corner radius of a rectangle or a sticky (`CHROME-335`).
pub const CORNERS: StaticKey<Properties> = StaticKey::new("toile.style.corner");
/// The rotation of a shape about its centre.
pub const ROTATION: StaticKey<Properties> = StaticKey::new("toile.place.rotation");

/// Whether the board lands its gestures on the grid (`TOILE-UI-025`).
pub const SNAP: StaticKey<Properties> = StaticKey::new("toile.board.snap");
/// What the board lies on (`TOILE-UI-430`).
pub const BACKGROUND: StaticKey<Properties> = StaticKey::new("toile.board.background");

/// The fills of the Appearance section, as the mockup draws them
/// (`CHROME-335`). The full picker is the Fill entry of the context bar.
pub const FILLS: [(ambre_commands::TitleWords, ambre_core::Rgba); 4] = [
    (
        ambre_commands::words!("Apricot", "Abricot"),
        ambre_core::Rgba::from_bits(0xFBE7_D2FF),
    ),
    (
        ambre_commands::words!("Sky", "Ciel"),
        ambre_core::Rgba::from_bits(0xDBE9_F7FF),
    ),
    (
        ambre_commands::words!("Lemon", "Citron"),
        ambre_core::Rgba::from_bits(0xFFF3_A8FF),
    ),
    (
        ambre_commands::words!("Mint", "Menthe"),
        ambre_core::Rgba::from_bits(0xDFF0_E3FF),
    ),
];

/// Describe one property per line: its id, its title function and its label.
macro_rules! properties {
    ($($title_fn:ident: $id:expr, $label:literal, $fr:literal;)*) => {

        /// Every property the board's panel edits, described once.
        pub const PROPERTIES: &[Property] = &[
            $(Property { id: $id, title: ambre_commands::TitleWords { en: $label, fr: $fr }, icon: None },)*
        ];
    };
}

properties! {
    FILL: FILL, "Fill", "Remplissage";
    STROKE: STROKE, "Stroke", "Contour";
    STROKE_WIDTH: STROKE_WIDTH, "Stroke width", "\u{c9}paisseur du contour";
    OPACITY: OPACITY, "Opacity", "Opacit\u{e9}";
    TEXT_COLOUR: TEXT_COLOUR, "Text colour", "Couleur du texte";
    FONT: FONT, "Font", "Police";
    SIZE: SIZE, "Size", "Taille";
    BOLD: BOLD, "Bold", "Gras";
    ITALIC: ITALIC, "Italic", "Italique";
    UNDERLINE: UNDERLINE, "Underline", "Soulign\u{e9}";
    STRIKETHROUGH: STRIKETHROUGH, "Strikethrough", "Barr\u{e9}";
    X: X, "X", "X";
    Y: Y, "Y", "Y";
    WIDTH: WIDTH, "Width", "Largeur";
    HEIGHT: HEIGHT, "Height", "Hauteur";
    ROTATION: ROTATION, "Rotation", "Rotation";
    CORNERS: CORNERS, "Corners", "Coins";
    SNAP: SNAP, "Snap to grid", "Aimanter \u{e0} la grille";
    BACKGROUND: BACKGROUND, "Background", "Arri\u{e8}re-plan";
}

/// The box and the rotation of a lone selected shape, as the board stores
/// them: the box before the rotation, turned about its centre.
#[derive(Debug, Clone, PartialEq)]
pub struct Placement {
    /// The shape.
    pub id: Id<Element>,
    /// Its box on the board, before the rotation.
    pub frame: kurbo::Rect,
    /// Its rotation about the centre of the box.
    pub rotation: Radians,
}

/// One field of the position section, with the value the user wrote.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlaceField {
    /// The left edge.
    X(Px<Board>),
    /// The top edge.
    Y(Px<Board>),
    /// The width, from the left edge.
    Width(Px<Board>),
    /// The height, from the top edge.
    Height(Px<Board>),
    /// The rotation.
    Rotation(Radians),
}

/// A write of the position section: the shape as the panel showed it, and
/// the one field the user changed.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaceEdit {
    /// The shape before the write.
    pub placement: Placement,
    /// The field the user changed.
    pub field: PlaceField,
}

impl PlaceEdit {
    /// The one command the write sends, so one write is one undo step
    /// (`CHROME-248`). A place moves the box and keeps its size; a size keeps
    /// the top-left corner. `None` for a size of zero or less, which would
    /// flip the box, and for an angle that is no number.
    #[must_use]
    pub fn command(&self) -> Option<ToileCommand> {
        let r = self.placement.frame;
        let id = self.placement.id.clone();
        let new = match self.field {
            PlaceField::X(x) => r.with_origin((x.get(), r.y0)),
            PlaceField::Y(y) => r.with_origin((r.x0, y.get())),
            PlaceField::Width(w) if w.get() > 0.0 => r.with_size((w.get(), r.height())),
            PlaceField::Height(h) if h.get() > 0.0 => r.with_size((r.width(), h.get())),
            PlaceField::Width(_) | PlaceField::Height(_) => return None,
            PlaceField::Rotation(radians) => {
                return radians
                    .is_finite()
                    .then_some(ToileCommand::RotateElement { id, radians });
            }
        };
        Some(ToileCommand::ResizeElement { id, new })
    }
}

/// The title of a property no table describes.
const UNNAMED_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Property",
    fr: "Propri\u{e9}t\u{e9}",
};

/// What [`property`] answers for an id no table describes. Every id the
/// panel names is in the table, which a test holds.
const UNNAMED: Property = Property {
    id: StaticKey::new("toile.unnamed"),
    title: UNNAMED_TITLE,
    icon: None,
};

/// The property of `id`, as the panel's controls take it.
#[must_use]
pub fn property(id: StaticKey<Properties>) -> &'static Property {
    PROPERTIES.iter().find(|p| p.id == id).unwrap_or(&UNNAMED)
}

/// The kind and the text of a selection of one element, which the head of
/// the panel names (`CHROME-333`).
#[derive(Debug, Clone, PartialEq)]
pub struct Lone {
    /// What the element is.
    pub kind: ElementKind,
    /// Its text, trimmed: the body of a note or a text, the title of a frame.
    /// Empty for an element that holds none.
    pub text: String,
}

impl Lone {
    /// The name of the kind of the element, as the head of the panel shows it.
    #[must_use]
    pub fn name(&self) -> &'static str {
        use ambre_commands::tr;
        match self.kind {
            ElementKind::Sticky => tr!("Note", "Note"),
            ElementKind::Shape(ShapeKind::Rect) => tr!("Rectangle", "Rectangle"),
            ElementKind::Shape(ShapeKind::Ellipse) => tr!("Ellipse", "Ellipse"),
            ElementKind::Shape(ShapeKind::Triangle) => tr!("Triangle", "Triangle"),
            ElementKind::Shape(ShapeKind::Line) => tr!("Line", "Ligne"),
            ElementKind::Shape(ShapeKind::Path) => tr!("Path", "Trac\u{e9}"),
            ElementKind::Text => tr!("Text", "Texte"),
            ElementKind::Image => tr!("Picture", "Image"),
            ElementKind::Frame => tr!("Frame", "Cadre"),
            ElementKind::Group => tr!("Group", "Groupe"),
            ElementKind::Drawing => tr!("Drawing", "Dessin"),
            ElementKind::Embed => tr!("Web page", "Page web"),
            ElementKind::DocEmbed => tr!("Document", "Document"),
        }
    }

    /// The line under the name: the text in quotes, or one element when the
    /// element holds no text.
    #[must_use]
    pub fn context(&self) -> String {
        if self.text.is_empty() {
            "1 element".to_owned()
        } else {
            format!("\u{201c}{}\u{201d}", self.text)
        }
    }
}

/// What the selection is, as the panel reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PanelKind {
    /// Nothing is selected: the panel shows the board.
    Board,
    /// Two or more elements, a group or a locked element.
    Shape,
    /// One shape the user can move, which shows its position too.
    Placed,
    /// One arrow.
    Connector,
}

impl PanelKind {
    /// Every kind, for a test that walks them all.
    pub const ALL: [Self; 4] = [Self::Board, Self::Shape, Self::Placed, Self::Connector];

    /// The kind of the selection the style model describes.
    #[must_use]
    pub fn of(model: Option<&StyleModel>) -> Self {
        match model.map(|m| (m.kind, m.placement.is_some())) {
            None => Self::Board,
            Some((Styled::Elements, true)) => Self::Placed,
            Some((Styled::Elements, false)) => Self::Shape,
            Some((Styled::Arrow, _)) => Self::Connector,
        }
    }

    /// The header of the panel for this kind (`CHROME-332`, `CHROME-333`):
    /// the board, the name of the kind of a lone element, or the selection.
    #[must_use]
    pub fn title(self, lone: Option<&Lone>) -> &'static str {
        match (self, lone) {
            (Self::Board, _) => ambre_commands::tr!("Board", "Tableau"),
            (Self::Connector, _) => ambre_commands::tr!("Arrow", "Fl\u{e8}che"),
            (Self::Shape | Self::Placed, Some(lone)) => lone.name(),
            (Self::Shape | Self::Placed, None) => {
                ambre_commands::tr!("Selection", "S\u{e9}lection")
            }
        }
    }

    /// The subtitle of the panel for this kind (`CHROME-241`). It shows the
    /// text of a lone element, or the count of the selection that the Logic
    /// thread last sent. A count not read yet shows nothing.
    #[must_use]
    pub fn subtitle(self, lone: Option<&Lone>, count: Option<Count<Elements>>) -> String {
        match (self, lone) {
            (Self::Board, _) => ambre_commands::NOTHING_SELECTED.to_owned(),
            (Self::Connector, _) => "1 connector".to_owned(),
            (Self::Shape | Self::Placed, Some(lone)) => lone.context(),
            (Self::Shape | Self::Placed, None) => count.map_or_else(String::new, |n| {
                let n = n.get();
                format!("{n} {}", if n == 1 { "element" } else { "elements" })
            }),
        }
    }

    /// The sections the panel shows for this kind, in order.
    #[must_use]
    pub fn sections(self) -> &'static [StaticKey<PanelSections>] {
        match self {
            Self::Board => &[BOARD, FRAMES],
            Self::Shape => &[SHAPE, TEXT, ARRANGE],
            Self::Placed => &[POSITION, SHAPE, TEXT, ARRANGE],
            Self::Connector => &[CONNECTOR],
        }
    }

    /// The entries of the context bar for this kind (`CHROME-208`,
    /// `CHROME-338`). The bar reads the fill, the stroke and the text, then
    /// duplicate, bring to front, the lock and delete.
    #[must_use]
    pub fn bar(self) -> &'static [Reach] {
        match self {
            Self::Shape | Self::Placed => BAR,
            Self::Board | Self::Connector => &[],
        }
    }
}

/// The context bar of a shape, in order. The separator falls after
/// [`BAR_STYLE`] entries (`CHROME-338`).
pub const BAR: &[Reach] = &[
    Reach::Property(FILL),
    Reach::Property(STROKE),
    Reach::Command(menu::EDIT_TEXT),
    Reach::Command(menu::DUPLICATE),
    Reach::Command(menu::BRING_FRONT),
    Reach::Command(menu::LOCK),
    Reach::Command(menu::UNLOCK),
    Reach::Command(menu::DELETE),
];

/// How many entries of [`BAR`] style the selection, before its separator.
pub const BAR_STYLE: usize = 3;

/// The rows of the arrange section that the mockup draws, in its order
/// (`CHROME-337`). Group shows for two elements or more, and the lock shows
/// the side the selection takes.
pub const ARRANGED: [StaticKey<ambre_core::Commands>; 7] = [
    menu::DUPLICATE,
    menu::DELETE,
    menu::BRING_FRONT,
    menu::SEND_BACK,
    menu::GROUP,
    menu::LOCK,
    menu::UNLOCK,
];

/// The further rows of a section, in the order of the menu (`CHROME-209`,
/// `CHROME-341`). Each is a command the context menu reaches for `scope`
/// and the panel shows nowhere else. The clipboard stays the menu's own.
#[must_use]
pub fn further_rows(scope: &menu::CtxScope) -> Vec<StaticKey<ambre_core::Commands>> {
    menu::context_menu_ids(scope)
        .into_iter()
        .flatten()
        .filter(|id| {
            !ambre_commands::shared::BROWSER_SERVICED.contains(id) && !ARRANGED.contains(id)
        })
        .collect()
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "panel_tests.rs"]
mod tests;

/// The unit tests of this module.
#[cfg(test)]
#[path = "panel_menu_tests.rs"]
mod menu_tests;
