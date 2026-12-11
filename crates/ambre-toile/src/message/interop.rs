//! The import and export requests of the board, and the report of a
//! conversion (`toile-import-export`).

use ambre_core::id::{Element, Id};
use kurbo::Point;

/// The shared import and export command, over what Toile reads and writes
/// (`INTEROP-001`).
pub type ToileInterop = ambre_bus::interop::InteropRequest<ToileImport, ToileExport>;

/// A file dropped or picked onto the board.
#[derive(Clone, Debug, PartialEq)]
pub struct ToileImport {
    pub format: ToileImportFormat,
    pub data: ambre_core::Payload<ambre_client_core::FileBytes>,
    /// The world point the file lands on: the drop point, or the centre of the
    /// viewport when the picker started the import. The whole batch moves so
    /// its top-left corner sits there. A file lands where the user put it,
    /// never at a fixed point of the world (`TOILE-IO-023`).
    pub at: Point,
}

/// The formats a file enters the board in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToileImportFormat {
    Svg,
    /// A raster picture, PNG or JPEG, under its media type.
    Image(ambre_core::MediaType),
    /// A board exported as JSON from Figma or from Miro. The boards module
    /// tells the two apart by the file's own keys (`toile-import-export`).
    Board,
    /// A PowerPoint presentation, `.pptx` (`toile-pptx-import`). The Office
    /// converter module reads the deck, and the board maps it.
    Pptx,
    /// An OpenDocument presentation, `.odp` (`toile-pptx-import`). The Office
    /// converter module reads it into the deck a PowerPoint file reads into,
    /// and the board maps it through the same map.
    Odp,
}

/// The formats a board leaves in.
#[derive(Clone, Debug)]
pub enum ToileExport {
    /// A standalone SVG document of the whole board (`toile-import-export`).
    Svg,
    /// The deck, one page per slide (`toile-pdf-export`). The render walk needs
    /// the base font faces the Main thread fetched at boot, so the Logic thread
    /// serves it, not the board alone.
    Pdf,
    /// The deck as a PowerPoint file, one slide per slide of the deck
    /// (`toile-pptx-export`). The board maps itself onto the deck, and the
    /// Office converter module writes the package.
    Pptx,
    /// A standalone HTML page that draws the board with no relay and no
    /// script. It is the picture alone, and embeds no board state
    /// (`TOILE-IO-018`). It is plaintext for anyone who holds it, which the
    /// gesture that offers it must say (`TOILE-IO-096`, `ZK-037`).
    Showcase,
    /// A PNG image of the whole board or of one frame (`toile-import-export`).
    /// The Logic thread records the page, and the converter thread
    /// rasterizes it (`TOILE-IO-017`).
    Png(PngScope),
    /// The native `.ambre` file (`ambre-spec-docfile.md`). It drops nothing:
    /// the payload **is** the document (`DOCFILE-001`). It is also plaintext,
    /// which the surface that offers it must say (`DOCFILE-009`). The Logic
    /// thread serves it, as the container's header carries the identity only
    /// the registry knows.
    Ambre,
    /// The native file **sealed under `passphrase`** (`ambre-spec-docfile.md
    /// section 5`). The Logic thread writes the plaintext container and the
    /// Sync worker seals it (`ARCH-004`). A failure leaves no file: a partial
    /// seal is not a file the user can open.
    AmbreSealed {
        /// The passphrase the user typed for this file, and not the account's:
        /// nothing on this path can reach a session (`DOCFILE-014`).
        passphrase: ambre_core::Confidential<ambre_core::Passphrase>,
    },
}

/// What a PNG export rasterizes (`toile-import-export`).
#[derive(Clone, Debug, PartialEq)]
pub enum PngScope {
    /// Every element of the board, with a margin around them.
    Board,
    /// One frame, clipped to its rect: its neighbours stay out.
    Frame(Id<Element>),
}

/// A construct a board conversion carries or loses, as its report names it
/// (`INTEROP-003`). It names the thing on the board, never a variant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToileConstruct {
    /// Any element, the unit an import counts what it carried in.
    Element,
    StickyNote,
    Group,
    Frame,
    Embed,
    EmbeddedDocument,
    FreehandStroke,
    Connector,
    /// A picture, as an element of the board.
    Picture,
    /// A text node the reader found no string in.
    Text,
    /// A raster picture the reader does not decode, GIF or WebP.
    UndecodedPicture,
    /// An SVG nested in an SVG, which the reader does not inline.
    NestedSvg,
    /// A fill or a stroke with a gradient or a pattern.
    NonSolidPaint,
    /// The speaker notes of one slide.
    SpeakerNotes,
    /// The caption a connector carries on its line.
    ConnectorLabel,
    /// A vector outline of a Figma file, or a boolean operation.
    VectorPath,
    /// A Miro card.
    Card,
    /// A table of a Figma or a Miro board.
    Table,
    /// A Figma widget or stamp.
    Widget,
    /// A node of a type the reader does not know.
    UnknownElement,
    /// A shadow or a blur.
    Effect,
    /// The rotation of a Figma node, which lands upright in its box.
    Rotation,
    /// The link of a Figma instance to its component.
    ComponentLink,
    /// The runs of a text styled apart: a bold word, a link.
    TextFormatting,
    /// An outline the board has no shape for, which lands as a rectangle.
    ForeignShape,
    /// A Figma page, laid beside the page before it.
    Page,
    /// The alignment of a text in its box, which a board text lacks: it
    /// sits at the top left.
    TextAlignment,
    /// A construct of a presentation file the deck could not hold whole,
    /// as the reader of the file names it.
    Deck(ambre_pptx::report::DeckConstruct),
}

impl ambre_bus::interop::Construct for ToileConstruct {}

/// The words a person reads for a construct of a Toile report, in the
/// interface language (`SETTINGS-052`).
impl ambre_commands::interop::ConstructWords for ToileConstruct {
    fn words(self) -> ambre_commands::TitleWords {
        match self {
            Self::Element => ambre_commands::words!("element", "\u{e9}l\u{e9}ment"),
            Self::StickyNote => ambre_commands::words!("sticky note", "note adh\u{e9}sive"),
            Self::Group => ambre_commands::words!("group", "groupe"),
            Self::Frame => ambre_commands::words!("frame", "cadre"),
            Self::Embed => ambre_commands::words!("embed", "int\u{e9}gration"),
            Self::EmbeddedDocument => {
                ambre_commands::words!("embedded document", "document int\u{e9}gr\u{e9}")
            }
            Self::FreehandStroke => {
                ambre_commands::words!("freehand stroke", "trait \u{e0} main lev\u{e9}e")
            }
            Self::Connector => ambre_commands::words!("connector", "connecteur"),
            Self::Picture => ambre_commands::words!("picture", "image"),
            Self::Text => ambre_commands::words!("text", "texte"),
            Self::UndecodedPicture => {
                ambre_commands::words!("GIF or WebP picture", "image GIF ou WebP")
            }
            Self::NestedSvg => ambre_commands::words!("nested SVG", "SVG imbriqu\u{e9}"),
            Self::NonSolidPaint => ambre_commands::words!(
                "gradient or pattern paint",
                "peinture en d\u{e9}grad\u{e9} ou \u{e0} motif"
            ),
            Self::SpeakerNotes => ambre_commands::words!("speaker notes", "notes de l'orateur"),
            Self::ConnectorLabel => {
                ambre_commands::words!("connector label", "\u{e9}tiquette de connecteur")
            }
            Self::VectorPath => ambre_commands::words!("vector path", "trac\u{e9} vectoriel"),
            Self::Card => ambre_commands::words!("card", "carte"),
            Self::Table => ambre_commands::words!("table", "tableau"),
            Self::Widget => ambre_commands::words!("widget", "widget"),
            Self::UnknownElement => {
                ambre_commands::words!("unknown element", "\u{e9}l\u{e9}ment inconnu")
            }
            Self::Effect => ambre_commands::words!("shadow or blur", "ombre ou flou"),
            Self::Rotation => ambre_commands::words!("rotation", "rotation"),
            Self::ComponentLink => ambre_commands::words!("component link", "lien de composant"),
            Self::TextFormatting => {
                ambre_commands::words!("text formatting", "mise en forme du texte")
            }
            Self::ForeignShape => ambre_commands::words!(
                "shape with no board counterpart",
                "forme sans \u{e9}quivalent sur le tableau"
            ),
            Self::Page => ambre_commands::words!("page", "page"),
            Self::TextAlignment => ambre_commands::words!("text alignment", "alignement du texte"),
            Self::Deck(construct) => deck_words(construct),
        }
    }

    fn plural_words(self) -> ambre_commands::TitleWords {
        match self {
            Self::Element => ambre_commands::words!("elements", "\u{e9}l\u{e9}ments"),
            Self::Card => ambre_commands::words!("cards", "cartes"),
            Self::Table => ambre_commands::words!("tables", "tableaux"),
            Self::Widget => ambre_commands::words!("widgets", "widgets"),
            Self::UnknownElement => {
                ambre_commands::words!("unknown elements", "\u{e9}l\u{e9}ments inconnus")
            }
            Self::Rotation => ambre_commands::words!("rotations", "rotations"),
            Self::ComponentLink => ambre_commands::words!("component links", "liens de composant"),
            Self::ForeignShape => ambre_commands::words!(
                "shapes with no board counterpart",
                "formes sans \u{e9}quivalent sur le tableau"
            ),
            Self::Page => ambre_commands::words!("pages", "pages"),
            other => other.words(),
        }
    }
}

/// The words of one construct of a PowerPoint deck.
const fn deck_words(c: ambre_pptx::report::DeckConstruct) -> ambre_commands::TitleWords {
    match c {
        ambre_pptx::report::DeckConstruct::SmartArt => {
            ambre_commands::words!("SmartArt diagram", "diagramme SmartArt")
        }
        ambre_pptx::report::DeckConstruct::Chart => ambre_commands::words!("chart", "graphique"),
        ambre_pptx::report::DeckConstruct::Table => ambre_commands::words!("table", "tableau"),
        ambre_pptx::report::DeckConstruct::Video => ambre_commands::words!("video", "vid\u{e9}o"),
        ambre_pptx::report::DeckConstruct::Audio => {
            ambre_commands::words!("audio clip", "clip audio")
        }
        ambre_pptx::report::DeckConstruct::Animation => {
            ambre_commands::words!("slide animation", "animation de diapositive")
        }
        ambre_pptx::report::DeckConstruct::Transition => {
            ambre_commands::words!("slide transition", "transition de diapositive")
        }
        ambre_pptx::report::DeckConstruct::EmbeddedObject => {
            ambre_commands::words!("embedded object", "objet int\u{e9}gr\u{e9}")
        }
        ambre_pptx::report::DeckConstruct::Group => ambre_commands::words!("group", "groupe"),
        ambre_pptx::report::DeckConstruct::RichText => {
            ambre_commands::words!("text of several styles", "texte de plusieurs styles")
        }
        ambre_pptx::report::DeckConstruct::NonSolidFill => ambre_commands::words!(
            "gradient, pattern or picture fill",
            "remplissage en d\u{e9}grad\u{e9}, \u{e0} motif ou par image"
        ),
        ambre_pptx::report::DeckConstruct::PresetShape => {
            ambre_commands::words!("shape outline", "contour de forme")
        }
        ambre_pptx::report::DeckConstruct::UnreadPicture => {
            ambre_commands::words!("picture in an unread format", "image dans un format non lu")
        }
        ambre_pptx::report::DeckConstruct::Ink => {
            ambre_commands::words!("ink drawing", "dessin \u{e0} l'encre")
        }
    }
}

/// What a finished board conversion carried and lost.
pub type ToileReport = ambre_bus::interop::ConversionReport<ToileConstruct>;
