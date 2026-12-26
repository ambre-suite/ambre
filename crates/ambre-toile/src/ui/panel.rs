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

use ambre_commands::{Property, Reach, words};
use ambre_core::id::{Element, Id};
use ambre_core::{Board, Count, PanelSections, Properties, Px, Radians, StaticKey};

use crate::message::{ElementKind, Elements, FlowShape, ShapeKind, ToileCommand};

use super::menu;
use super::style::{StyleModel, Styled};

/// The board, with nothing selected.
pub const BOARD: StaticKey<PanelSections> = StaticKey::new("toile.board");
/// The slides the show plays, with nothing selected (`TOILE-UI-342`).
pub const SLIDES: StaticKey<PanelSections> = StaticKey::new("toile.slides");
/// The speaker notes of a lone selected frame (`TOILE-UI-491`).
pub const NOTES: StaticKey<PanelSections> = StaticKey::new("toile.notes");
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
/// The side the lines of a text are set at (`TOILE-UI-515`).
pub const ALIGN_TEXT: StaticKey<Properties> = StaticKey::new("toile.text.align");
/// Where a text stands in the height of its element.
pub const PLACE_TEXT: StaticKey<Properties> = StaticKey::new("toile.text.place");
/// Whether the paragraphs of a text take a bullet.
pub const BULLETS: StaticKey<Properties> = StaticKey::new("toile.text.bullets");
/// Whether the paragraphs of a text take a number.
pub const NUMBERS: StaticKey<Properties> = StaticKey::new("toile.text.numbers");
/// One level out, for the items of a list.
pub const LEVEL_OUT: StaticKey<Properties> = StaticKey::new("toile.text.level_out");
/// One level in, for the items of a list.
pub const LEVEL_IN: StaticKey<Properties> = StaticKey::new("toile.text.level_in");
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

/// What the board lies on (`TOILE-UI-430`).
pub const BACKGROUND: StaticKey<Properties> = StaticKey::new("toile.board.background");

/// The fills of the Appearance section, as the mockup draws them
/// (`CHROME-335`). The full picker is the Fill entry of the context bar.
pub const FILLS: [(ambre_commands::TitleWords, ambre_core::Rgba); 4] = [
    (
        ambre_commands::words!("Apricot"),
        ambre_core::Rgba::from_bits(0xFBE7_D2FF),
    ),
    (
        ambre_commands::words!("Sky"),
        ambre_core::Rgba::from_bits(0xDBE9_F7FF),
    ),
    (
        ambre_commands::words!("Lemon"),
        ambre_core::Rgba::from_bits(0xFFF3_A8FF),
    ),
    (
        ambre_commands::words!("Mint"),
        ambre_core::Rgba::from_bits(0xDFF0_E3FF),
    ),
];

/// Describe one property per line: its id, its title function and its label.
macro_rules! properties {
    ($($title_fn:ident: $id:expr, $title:expr;)*) => {

        /// Every property the board's panel edits, described once.
        pub const PROPERTIES: &[Property] = &[
            $(Property { id: $id, title: $title, icon: None },)*
        ];
    };
}

properties! {
    FILL: FILL, words!("Fill");
    STROKE: STROKE, words!("Stroke");
    STROKE_WIDTH: STROKE_WIDTH, words!("Stroke width");
    OPACITY: OPACITY, words!("Opacity");
    TEXT_COLOUR: TEXT_COLOUR, words!("Text colour");
    FONT: FONT, words!("Font");
    SIZE: SIZE, words!("Size");
    BOLD: BOLD, words!("Bold");
    ITALIC: ITALIC, words!("Italic");
    UNDERLINE: UNDERLINE, words!("Underline");
    STRIKETHROUGH: STRIKETHROUGH, words!("Strikethrough");
    ALIGN_TEXT: ALIGN_TEXT, words!("Alignment");
    PLACE_TEXT: PLACE_TEXT, words!("Vertical alignment");
    BULLETS: BULLETS, words!("Bulleted list");
    NUMBERS: NUMBERS, words!("Numbered list");
    LEVEL_OUT: LEVEL_OUT, words!("Decrease indent");
    LEVEL_IN: LEVEL_IN, words!("Increase indent");
    X: X, words!("X");
    Y: Y, words!("Y");
    WIDTH: WIDTH, words!("Width");
    HEIGHT: HEIGHT, words!("Height");
    ROTATION: ROTATION, words!("Rotation");
    CORNERS: CORNERS, words!("Corners");
    BACKGROUND: BACKGROUND, words!("Background");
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
const UNNAMED_TITLE: ambre_commands::TitleWords = ambre_commands::words!("Property");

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
    /// element holds no text. A text under edit counts as no text here.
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
        ElementKind::Sticky => tr!("Note"),
        ElementKind::Shape(ShapeKind::Rect) => tr!("Rectangle"),
        ElementKind::Shape(ShapeKind::Ellipse) => tr!("Ellipse"),
        ElementKind::Shape(ShapeKind::Triangle) => tr!("Triangle"),
        ElementKind::Shape(ShapeKind::Flow(FlowShape::Diamond)) => tr!("Diamond"),
        ElementKind::Shape(ShapeKind::Flow(FlowShape::Parallelogram)) => tr!("Parallelogram"),
        ElementKind::Shape(ShapeKind::Flow(FlowShape::Cylinder)) => tr!("Cylinder"),
        ElementKind::Shape(ShapeKind::Flow(FlowShape::Hexagon)) => tr!("Hexagon"),
        ElementKind::Shape(ShapeKind::Line) => tr!("Line"),
        ElementKind::Shape(ShapeKind::Path) => tr!("Path"),
        ElementKind::Text => tr!("Text"),
        ElementKind::Image => tr!("Picture"),
        ElementKind::Frame => tr!("Frame"),
        ElementKind::Group => tr!("Group"),
        ElementKind::Drawing => tr!("Drawing"),
        ElementKind::Embed => tr!("Web page"),
        ElementKind::DocEmbed => tr!("Document"),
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
    /// The text under edit, which shows its text section alone
    /// (`TOILE-UI-513`).
    Text,
}

impl PanelKind {
    /// Every kind, for a test that walks them all.
    pub const ALL: [Self; 6] = [
        Self::Board,
        Self::Shape,
        Self::Placed,
        Self::Several,
        Self::Connector,
        Self::Text,
    ];

    /// The kind of the selection the style model describes.
    #[must_use]
    pub fn of(model: Option<&StyleModel>) -> Self {
        if model
            .and_then(|m| m.text)
            .is_some_and(|text| text.letters.is_some())
        {
            return Self::Text;
        }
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
            (Self::Board, _, _) => ambre_commands::tr!("Board").to_owned(),
            (Self::Connector, _, _) => ambre_commands::tr!("Arrow").to_owned(),
            (Self::Shape | Self::Placed | Self::Text, Some(lone), _) => lone.name().to_owned(),
            (Self::Several, _, Some(n)) => elements(n),
            (Self::Shape | Self::Placed | Self::Several | Self::Text, _, _) => {
                ambre_commands::tr!("Selection").to_owned()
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
            (Self::Shape | Self::Placed | Self::Text, Some(lone)) => lone.context(),
            (Self::Several, _) if !kinds.is_empty() => kinds
                .iter()
                .map(|&k| kind_name(k))
                .collect::<Vec<_>>()
                .join(", "),
            (Self::Shape | Self::Placed | Self::Several | Self::Text, _) => {
                count.map_or_else(String::new, elements)
            }
        }
    }

    /// The sections the panel shows for this kind, in order.
    #[must_use]
    pub fn sections(self) -> &'static [StaticKey<PanelSections>] {
        match self {
            Self::Board => &[SLIDES, BOARD, FRAMES],
            Self::Shape => &[SHAPE, TEXT, ARRANGE],
            Self::Placed => &[SHAPE, TEXT, ARRANGE, POSITION],
            Self::Several => &[SHAPE, TEXT, ALIGN, ARRANGE],
            Self::Connector => &[CONNECTOR],
            Self::Text => &[TEXT],
        }
    }

    /// The sections the panel shows for the selection `model` describes. A
    /// lone frame shows its speaker notes first (`TOILE-UI-491`), then the
    /// sections of its kind.
    #[must_use]
    pub fn sections_for(model: Option<&StyleModel>) -> Vec<StaticKey<PanelSections>> {
        let lone_frame = model
            .and_then(|m| m.lone.as_ref())
            .is_some_and(|lone| lone.kind == ElementKind::Frame);
        let notes = lone_frame.then_some(NOTES);
        notes
            .into_iter()
            .chain(Self::of(model).sections().iter().copied())
            .collect()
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
            Self::Board | Self::Connector | Self::Text => &[],
        }
    }

    /// How many entries of [`Self::bar`] style the selection, before its
    /// separator.
    #[must_use]
    pub fn bar_style(self) -> usize {
        match self {
            Self::Shape | Self::Placed => BAR_STYLE,
            Self::Several => BAR_STYLE - 1,
            Self::Board | Self::Connector | Self::Text => 0,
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

/// The unit tests of this module.
#[cfg(test)]
#[path = "panel_tests.rs"]
mod tests;

/// The unit tests of this module.
#[cfg(test)]
#[path = "panel_menu_tests.rs"]
mod menu_tests;
