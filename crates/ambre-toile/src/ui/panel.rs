// ambre-toile/src/ui/panel.rs
// ============================================================================
// What the board's context panel shows, and what the context bar repeats
// (`ambre-spec-shell.md` section 2). Pure, so the host tier reads it.
//
// The kind of the selection picks the sections. Nothing selected shows the
// board. One element shows a shape's style and arrangement, and its position
// when the user can move it. Two elements or more align instead.
//
// An arrow shows a connector's style. The bar is a declared list per kind, each entry a control the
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
/// The alignment and the distribution of two elements or more (`CHROME-430`).
pub const ALIGN: StaticKey<PanelSections> = StaticKey::new("toile.align");
/// The order, the lock, the deletion, the copy and the grouping of the
/// selection.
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
    /// Its text, trimmed: the body of a note or a text, the label of a shape
    /// (`TOILE-309`), the title of a frame. Empty for an element that holds
    /// none.
    pub text: String,
}

impl Lone {
    /// The name of the kind of the element, as the head of the panel shows it.
    #[must_use]
    pub fn name(&self) -> &'static str {
        kind_name(self.kind)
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

/// The name of an element kind, as the head of the panel shows it.
#[must_use]
pub fn kind_name(kind: ElementKind) -> &'static str {
    use ambre_commands::tr;
    match kind {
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

/// The count of a selection, as the panel spells it.
fn elements(n: Count<Elements>) -> String {
    let n = n.get();
    format!("{n} {}", if n == 1 { "element" } else { "elements" })
}

/// What the selection is, as the panel reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PanelKind {
    /// Nothing is selected: the panel shows the board.
    Board,
    /// One element the user cannot move: a group or a locked element.
    Shape,
    /// One shape the user can move, which shows its position too.
    Placed,
    /// Two elements or more, which align and show no position
    /// (`CHROME-430`, `CHROME-432`).
    Several,
    /// One arrow.
    Connector,
}

impl PanelKind {
    /// Every kind, for a test that walks them all.
    pub const ALL: [Self; 5] = [
        Self::Board,
        Self::Shape,
        Self::Placed,
        Self::Several,
        Self::Connector,
    ];

    /// The kind of the selection the style model describes.
    #[must_use]
    pub fn of(model: Option<&StyleModel>) -> Self {
        match model.map(|m| (m.kind, m.placement.is_some(), m.lone.is_some())) {
            None => Self::Board,
            Some((Styled::Elements, true, _)) => Self::Placed,
            Some((Styled::Elements, false, true)) => Self::Shape,
            Some((Styled::Elements, false, false)) => Self::Several,
            Some((Styled::Arrow, _, _)) => Self::Connector,
        }
    }

    /// The header of the panel for this kind (`CHROME-332`, `CHROME-333`,
    /// `CHROME-435`). It names the board, the kind of a lone element, or the
    /// count of a selection of several. `kinds` lists the kind of each
    /// selected element; `count` is the count the Logic thread last sent,
    /// which stands in while `kinds` is empty.
    #[must_use]
    pub fn title(
        self,
        lone: Option<&Lone>,
        kinds: &[ElementKind],
        count: Option<Count<Elements>>,
    ) -> String {
        let n = (!kinds.is_empty())
            .then(|| Count::<Elements>::of(kinds.len()))
            .or(count);
        match (self, lone, n) {
            (Self::Board, _, _) => ambre_commands::tr!("Board", "Tableau").to_owned(),
            (Self::Connector, _, _) => ambre_commands::tr!("Arrow", "Fl\u{e8}che").to_owned(),
            (Self::Shape | Self::Placed, Some(lone), _) => lone.name().to_owned(),
            (Self::Several, _, Some(n)) => elements(n),
            (Self::Shape | Self::Placed | Self::Several, _, _) => {
                ambre_commands::tr!("Selection", "S\u{e9}lection").to_owned()
            }
        }
    }

    /// The subtitle of the panel for this kind (`CHROME-241`). It shows the
    /// text of a lone element, or the kinds of a selection of several
    /// (`CHROME-435`). Otherwise it shows the count that the Logic thread
    /// last sent. A count not read yet shows nothing.
    #[must_use]
    pub fn subtitle(
        self,
        lone: Option<&Lone>,
        kinds: &[ElementKind],
        count: Option<Count<Elements>>,
    ) -> String {
        match (self, lone) {
            (Self::Board, _) => ambre_commands::NOTHING_SELECTED.to_owned(),
            (Self::Connector, _) => "1 connector".to_owned(),
            (Self::Shape | Self::Placed, Some(lone)) => lone.context(),
            (Self::Several, _) if !kinds.is_empty() => kinds
                .iter()
                .map(|&k| kind_name(k))
                .collect::<Vec<_>>()
                .join(", "),
            (Self::Shape | Self::Placed | Self::Several, _) => {
                count.map_or_else(String::new, elements)
            }
        }
    }

    /// The sections the panel shows for this kind, in order.
    #[must_use]
    pub fn sections(self) -> &'static [StaticKey<PanelSections>] {
        match self {
            Self::Board => &[BOARD, FRAMES],
            Self::Shape => &[SHAPE, TEXT, ARRANGE],
            Self::Placed => &[SHAPE, TEXT, ARRANGE, POSITION],
            Self::Several => &[SHAPE, TEXT, ALIGN, ARRANGE],
            Self::Connector => &[CONNECTOR],
        }
    }

    /// The entries of the context bar for this kind (`CHROME-208`,
    /// `CHROME-338`). The bar reads the fill, the stroke and the text, then
    /// duplicate, bring to front, the lock and delete. Two elements or more
    /// drop the text, which the panel opens for one element alone
    /// (`CHROME-433`, `CHROME-451`).
    #[must_use]
    pub fn bar(self) -> &'static [Reach] {
        match self {
            Self::Shape | Self::Placed => BAR,
            Self::Several => BAR_SEVERAL,
            Self::Board | Self::Connector => &[],
        }
    }

    /// How many entries of [`Self::bar`] style the selection, before its
    /// separator.
    #[must_use]
    pub fn bar_style(self) -> usize {
        match self {
            Self::Shape | Self::Placed => BAR_STYLE,
            Self::Several => BAR_STYLE - 1,
            Self::Board | Self::Connector => 0,
        }
    }

    /// Whether the text section ends on the row that opens the text
    /// (`CHROME-340`, `CHROME-433`).
    #[must_use]
    pub fn opens_text(self) -> bool {
        matches!(self, Self::Shape | Self::Placed)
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

/// The context bar of two elements or more: [`BAR`] with no text
/// (`CHROME-451`).
pub const BAR_SEVERAL: &[Reach] = &[
    Reach::Property(FILL),
    Reach::Property(STROKE),
    Reach::Command(menu::DUPLICATE),
    Reach::Command(menu::BRING_FRONT),
    Reach::Command(menu::LOCK),
    Reach::Command(menu::UNLOCK),
    Reach::Command(menu::DELETE),
];

/// How many entries of [`BAR`] style the selection, before its separator.
pub const BAR_STYLE: usize = 3;

/// The bar of four stacking orders that opens the arrange section, as icons
/// (`CHROME-438`).
pub const ORDER: [StaticKey<ambre_core::Commands>; 4] = [
    menu::BRING_FRONT,
    menu::FORWARD,
    menu::BACKWARD,
    menu::SEND_BACK,
];

/// The lone actions of the arrange section that take their universal icon
/// alone, after the stacking orders (`CHROME-426`). The lock shows the side
/// the selection takes.
pub const ELEMENT: [StaticKey<ambre_core::Commands>; 3] = [menu::LOCK, menu::UNLOCK, menu::DELETE];

/// The text actions that end the arrange section (`CHROME-427`). Group
/// shows for two elements or more (`CHROME-344`).
pub const ACTIONS: [StaticKey<ambre_core::Commands>; 2] = [menu::DUPLICATE, menu::GROUP];

/// The three bars of the Align section: the horizontal alignments, the
/// vertical alignments and the two distributions (`CHROME-431`).
pub const ALIGNED: [&[StaticKey<ambre_core::Commands>]; 3] = [
    &[menu::ALIGN_LEFT, menu::ALIGN_HCENTER, menu::ALIGN_RIGHT],
    &[menu::ALIGN_TOP, menu::ALIGN_VCENTER, menu::ALIGN_BOTTOM],
    &[menu::DISTRIBUTE_H, menu::DISTRIBUTE_V],
];

/// Whether the panel shows `id` in a row of its own, in the arrange or the
/// Align section (`CHROME-337`, `CHROME-431`).
#[must_use]
pub fn shown_on_its_own(id: &StaticKey<ambre_core::Commands>) -> bool {
    ORDER.contains(id)
        || ELEMENT.contains(id)
        || ACTIONS.contains(id)
        || ALIGNED.iter().any(|bar| bar.contains(id))
}

/// The further rows of the arrange section, in the order of the menu
/// (`CHROME-209`, `CHROME-341`). Each is a command the context menu reaches
/// for `scope` and the panel shows nowhere else. The clipboard stays the
/// menu's own.
#[must_use]
pub fn further_rows(scope: &menu::CtxScope) -> Vec<StaticKey<ambre_core::Commands>> {
    menu::context_menu_ids(scope)
        .into_iter()
        .flatten()
        .filter(|id| {
            !ambre_commands::shared::BROWSER_SERVICED.contains(id) && !shown_on_its_own(id)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The subtitle counts what the selection holds, and reads nothing
    /// selected over the board alone (`CHROME-241`).
    #[test]
    fn the_subtitle_counts_the_selection() {
        assert_eq!(
            PanelKind::Board.subtitle(None, &[], None),
            "nothing selected"
        );
        assert_eq!(
            PanelKind::Shape.subtitle(None, &[], Some(Count::new(1))),
            "1 element"
        );
        assert_eq!(
            PanelKind::Several.subtitle(None, &[], Some(Count::new(4))),
            "4 elements"
        );
        assert_eq!(PanelKind::Shape.subtitle(None, &[], None), "");
        assert_eq!(
            PanelKind::Connector.subtitle(None, &[], None),
            "1 connector"
        );
    }

    /// `CHROME-333`: the head names the kind of a lone element, over its
    /// text in quotes, or over one element when it holds no text.
    #[test]
    fn the_head_names_a_lone_element_and_quotes_its_text() {
        let rect = Lone {
            kind: ElementKind::Shape(ShapeKind::Rect),
            text: String::new(),
        };
        assert_eq!(PanelKind::Placed.title(Some(&rect), &[], None), "Rectangle");
        assert_eq!(
            PanelKind::Placed.subtitle(Some(&rect), &[], None),
            "1 element"
        );
        let note = Lone {
            kind: ElementKind::Sticky,
            text: "Discovery".to_owned(),
        };
        assert_eq!(PanelKind::Shape.title(Some(&note), &[], None), "Note");
        assert_eq!(
            PanelKind::Shape.subtitle(Some(&note), &[], Some(Count::new(1))),
            "\u{201c}Discovery\u{201d}"
        );
        // A rectangle that holds a label is quoted as the mockup draws it.
        let labelled = Lone {
            kind: ElementKind::Shape(ShapeKind::Rect),
            text: "Discovery".to_owned(),
        };
        assert_eq!(
            PanelKind::Placed.title(Some(&labelled), &[], None),
            "Rectangle"
        );
        assert_eq!(
            PanelKind::Placed.subtitle(Some(&labelled), &[], None),
            "\u{201c}Discovery\u{201d}"
        );
        assert_eq!(PanelKind::Shape.title(None, &[], None), "Selection");
        assert_eq!(PanelKind::Board.title(None, &[], None), "Board");
    }

    /// `CHROME-435`: the head names the count of a selection of several,
    /// over the kind of each of its elements, in the order of the selection.
    #[test]
    fn the_head_counts_a_selection_of_several_over_its_kinds() {
        let rect = ElementKind::Shape(ShapeKind::Rect);
        let kinds = [rect, rect];
        assert_eq!(PanelKind::Several.title(None, &kinds, None), "2 elements");
        assert_eq!(
            PanelKind::Several.subtitle(None, &kinds, None),
            "Rectangle, Rectangle"
        );
        let mixed = [ElementKind::Sticky, rect, ElementKind::Text];
        assert_eq!(
            PanelKind::Several.title(None, &mixed, Some(Count::new(9))),
            "3 elements",
            "the kinds the panel holds win over a stale count"
        );
        assert_eq!(
            PanelKind::Several.subtitle(None, &mixed, None),
            "Note, Rectangle, Text"
        );
        assert_eq!(
            PanelKind::Several.title(None, &[], Some(Count::new(4))),
            "4 elements",
            "the count stands in before the kinds arrive"
        );
    }

    /// `CHROME-428`, `CHROME-430`, `CHROME-432`: a lone shape reads
    /// Appearance, Text, Arrange and Position; two elements or more read
    /// Appearance, Text, Align and Arrange, and no position.
    #[test]
    fn the_kind_of_the_selection_orders_the_sections() {
        assert_eq!(
            PanelKind::Placed.sections(),
            &[SHAPE, TEXT, ARRANGE, POSITION]
        );
        assert_eq!(
            PanelKind::Several.sections(),
            &[SHAPE, TEXT, ALIGN, ARRANGE]
        );
        assert_eq!(PanelKind::Shape.sections(), &[SHAPE, TEXT, ARRANGE]);
        for kind in PanelKind::ALL {
            let has = |k| kind.sections().contains(&k);
            assert_eq!(has(ALIGN), kind == PanelKind::Several, "{kind:?}");
            if kind == PanelKind::Several {
                assert!(!has(POSITION));
            }
        }
        assert!(PanelKind::Placed.opens_text() && PanelKind::Shape.opens_text());
        assert!(!PanelKind::Several.opens_text(), "CHROME-433");
    }

    /// `CHROME-438`, `CHROME-431`: the stacking orders and the three Align
    /// bars hold the commands of the mockup, in its order. Each command
    /// declares an icon.
    #[test]
    fn the_arrange_and_align_rows_hold_the_commands_of_the_mockup() {
        assert_eq!(
            ORDER,
            [
                menu::BRING_FRONT,
                menu::FORWARD,
                menu::BACKWARD,
                menu::SEND_BACK
            ]
        );
        assert_eq!(ELEMENT, [menu::LOCK, menu::UNLOCK, menu::DELETE]);
        assert_eq!(ACTIONS, [menu::DUPLICATE, menu::GROUP]);
        assert_eq!(ALIGNED.map(<[_]>::len), [3, 3, 2]);
        for id in ORDER
            .iter()
            .chain(&ELEMENT)
            .chain(&ACTIONS)
            .chain(ALIGNED.iter().copied().flatten())
        {
            let command = ambre_commands::find(super::super::commands::COMMANDS, *id);
            assert!(
                command.is_some_and(|c| c.icon.is_some()),
                "{id:?} is declared with an icon"
            );
        }
    }

    /// `CHROME-338`: the bar reads the fill, the stroke and the text, then
    /// duplicate, bring to front, the lock and delete.
    #[test]
    fn the_bar_reads_the_entries_of_the_mockup() {
        assert_eq!(
            PanelKind::Placed.bar(),
            &[
                Reach::Property(FILL),
                Reach::Property(STROKE),
                Reach::Command(menu::EDIT_TEXT),
                Reach::Command(menu::DUPLICATE),
                Reach::Command(menu::BRING_FRONT),
                Reach::Command(menu::LOCK),
                Reach::Command(menu::UNLOCK),
                Reach::Command(menu::DELETE),
            ]
        );
        assert_eq!(PanelKind::Shape.bar(), PanelKind::Placed.bar());
        assert_eq!(BAR_STYLE, 3, "the separator follows the text");
        assert_eq!(PanelKind::Placed.bar_style(), BAR_STYLE);
    }

    /// `CHROME-451`: the bar of two elements or more drops the text, which
    /// the panel opens for one element alone, and keeps the rest in order.
    #[test]
    fn the_bar_of_several_drops_the_text() {
        let several = PanelKind::Several.bar();
        assert!(!several.contains(&Reach::Command(menu::EDIT_TEXT)));
        let rest: Vec<_> = BAR
            .iter()
            .filter(|r| **r != Reach::Command(menu::EDIT_TEXT))
            .collect();
        assert_eq!(several.iter().collect::<Vec<_>>(), rest);
        assert_eq!(PanelKind::Several.bar_style(), 2, "fill and stroke");
    }

    /// `CHROME-341`: the further rows are what the menu reaches beyond the
    /// rows of the mockup, in its order, with no clipboard entry.
    #[test]
    fn further_rows_add_what_the_menu_reaches_and_no_clipboard() {
        use crate::ui::menu::CtxScope;
        assert!(
            further_rows(&CtxScope::default()).is_empty(),
            "the empty board reaches the clipboard alone"
        );
        for scope in super::menu_tests::scopes() {
            let rows = further_rows(&scope);
            let menu: Vec<_> = menu::context_menu_ids(&scope)
                .into_iter()
                .flatten()
                .collect();
            for id in &menu {
                let held = rows.contains(id)
                    || shown_on_its_own(id)
                    || ambre_commands::shared::BROWSER_SERVICED.contains(id);
                assert!(held, "{id:?} of {scope:?}");
            }
            assert!(
                rows.iter()
                    .all(|id| menu.contains(id) && !shown_on_its_own(id))
            );
            let order: Vec<_> = menu.iter().filter(|id| rows.contains(id)).collect();
            assert_eq!(order, rows.iter().collect::<Vec<_>>(), "{scope:?}");
        }
    }

    #[test]
    fn each_bar_reaches_the_panel_and_holds_no_clipboard() {
        for kind in PanelKind::ALL {
            assert_eq!(
                ambre_commands::bar_defects(
                    kind.bar(),
                    super::super::commands::COMMANDS,
                    PROPERTIES
                ),
                vec![],
                "{kind:?}"
            );
        }
    }

    #[test]
    fn no_selection_shows_the_board() {
        assert_eq!(PanelKind::of(None), PanelKind::Board);
        assert_eq!(PanelKind::Board.sections(), &[BOARD, FRAMES]);
    }

    fn placed() -> Placement {
        Placement {
            id: Id::<Element>::from_text("e".to_owned()),
            frame: kurbo::Rect::new(10.0, 20.0, 110.0, 70.0),
            rotation: Radians::ZERO,
        }
    }

    /// The box a resize writes, or the angle a rotation writes, of the one
    /// command a write sends.
    #[derive(Debug, PartialEq)]
    enum Sent {
        Resize(kurbo::Rect),
        Rotate(Radians),
    }

    /// `CHROME-248`: each field of the position section sends one command,
    /// which changes that field alone, so one write is one undo step.
    #[test]
    fn each_place_field_sends_one_command_that_changes_it_alone() {
        let edit = |field| {
            PlaceEdit {
                placement: placed(),
                field,
            }
            .command()
            .map(|c| match c {
                ToileCommand::ResizeElement { id, new } if id == placed().id => Sent::Resize(new),
                ToileCommand::RotateElement { id, radians } if id == placed().id => {
                    Sent::Rotate(radians)
                }
                other => panic!("unexpected {other:?}"),
            })
        };
        let resized = |x0, y0, x1, y1| Some(Sent::Resize(kurbo::Rect::new(x0, y0, x1, y1)));
        assert_eq!(
            edit(PlaceField::X(Px::<Board>::new(-5.0))),
            resized(-5.0, 20.0, 95.0, 70.0)
        );
        assert_eq!(
            edit(PlaceField::Y(Px::<Board>::new(0.0))),
            resized(10.0, 0.0, 110.0, 50.0)
        );
        assert_eq!(
            edit(PlaceField::Width(Px::<Board>::new(40.0))),
            resized(10.0, 20.0, 50.0, 70.0)
        );
        assert_eq!(
            edit(PlaceField::Height(Px::<Board>::new(5.0))),
            resized(10.0, 20.0, 110.0, 25.0)
        );
        assert_eq!(
            edit(PlaceField::Width(Px::<Board>::new(0.0))),
            None,
            "no flip"
        );
        let turn = Radians::new(1.0);
        assert_eq!(edit(PlaceField::Rotation(turn)), Some(Sent::Rotate(turn)));
        assert_eq!(edit(PlaceField::Rotation(Radians::new(f64::NAN))), None);
    }
}

#[cfg(test)]
mod menu_tests {
    use ambre_commands::Reach;
    use ambre_core::Count;

    use super::*;
    use crate::message::Elements;
    use crate::ui::menu::{ClickSite, CtxScope, FrameHeld, GroupHeld, LockMix, context_menu_ids};

    /// Every scope the board's menu knows, each condition on and off.
    pub(crate) fn scopes() -> Vec<CtxScope> {
        let mut out = vec![CtxScope::default()];
        for locks in [LockMix::Unlocked, LockMix::Locked, LockMix::Both] {
            for count in [1, 2] {
                out.push(CtxScope {
                    site: ClickSite::Selection,
                    count: Count::<Elements>::new(count),
                    groups: GroupHeld::Group,
                    locks,
                    framed: FrameHeld::Framed,
                    ..CtxScope::default()
                });
            }
        }
        out
    }

    /// The board's context menu lists its clipboard entries first, in the
    /// order cut, copy, paste, then commands of the panel alone
    /// (`CHROME-179`, `CHROME-182`).
    #[test]
    fn the_board_menu_opens_on_the_clipboard_then_reaches_the_panel() {
        for scope in scopes() {
            let menu: Vec<Reach> = context_menu_ids(&scope)
                .into_iter()
                .flatten()
                .map(Reach::Command)
                .collect();
            assert_eq!(
                ambre_commands::menu_defects(&menu, crate::ui::commands::COMMANDS, PROPERTIES),
                vec![],
                "{scope:?}"
            );
        }
    }

    /// Cut, copy and paste live in the context menu (`CHROME-178`).
    #[test]
    fn the_clipboard_homes_in_the_menu() {
        use ambre_commands::{Home, shared};
        for id in [shared::CUT, shared::COPY, shared::PASTE] {
            let command =
                ambre_commands::find(crate::ui::commands::COMMANDS, id).expect("declared");
            assert_eq!(command.home, Home::ContextMenu, "{id:?}");
        }
    }

    /// The board formats its text through the properties of the text section
    /// alone: no command of the format group lacks a control there
    /// (`CHROME-166`).
    #[test]
    fn the_board_formats_through_the_text_section() {
        let format = crate::ui::commands::COMMANDS
            .iter()
            .filter(|c| c.category.as_str() == "format")
            .count();
        assert_eq!(format, 0, "the board's formatting is properties");
        for id in [
            BOLD,
            ITALIC,
            UNDERLINE,
            STRIKETHROUGH,
            FONT,
            SIZE,
            TEXT_COLOUR,
        ] {
            assert_eq!(property(id).id, id, "{id:?} is declared");
        }
    }
}
