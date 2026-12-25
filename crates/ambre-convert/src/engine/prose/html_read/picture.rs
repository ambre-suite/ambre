//! The pictures of a pasted page: the file, the words and the size an `img`
//! names (`PROSE-UI-226`).
//!
//! A picture lands from a `data:` address, or from the RTF half of a Word
//! copy, which the host carries beside the HTML. Any other address stays
//! unread: a fetch would tell a third party who pastes, and when
//! (`ambre-spec-zero-knowledge.md`, `PROSE-IO-054`). Such a picture carries no
//! file, and the paste counts it among those it left out.

use std::collections::BTreeMap;

use ambre_core::index::{Len, Pos};
use ambre_core::{AltText, Byte, Doc, MediaBytes, Payload, Px, Size, Validated};
use ambre_prose_form::clip::{ClipBlock, ClipFile, ClipKind, ClipPicture};

use crate::engine::prose::html_read::marks::{CssProperty, Declarations};
use crate::engine::prose::html_read::rtf;
use crate::engine::prose::html_read::state::Reader;
use crate::markup::{HtmlAttr, HtmlData, HtmlNode, HtmlTree, attr};

/// The most bytes the files of one pasted page decode to together
/// (`ambre-spec-budgets.md section 6`). Any page writes what a paste reads,
/// and the converter thread holds the page and its files at once.
const PASTED_FILES_MAX: Len<Byte> = Len::<Byte>::new(32 * 1024 * 1024);

/// The type of the element that carries the RTF half of a copy.
const RTF_TYPE: &str = "text/rtf";

/// What the address of a picture names.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Address<'a> {
    /// A file the address spells itself, in base64.
    Data(&'a str),
    /// A file on the disk of the author, which no page may read.
    Disk,
    /// Any other place. A paste reads nothing there.
    Elsewhere,
}

impl<'a> Address<'a> {
    fn of(src: &'a str) -> Self {
        let Some((scheme, rest)) = src.trim().split_once(':') else {
            return Self::Elsewhere;
        };
        if scheme.eq_ignore_ascii_case("file") {
            return Self::Disk;
        }
        match rest.split_once(',') {
            Some((kind, text))
                if scheme.eq_ignore_ascii_case("data")
                    && kind.to_ascii_lowercase().ends_with(";base64") =>
            {
                Self::Data(text)
            }
            _ => Self::Elsewhere,
        }
    }
}

/// The pictures of a page a paste reads.
#[derive(Default)]
pub(super) struct Pictures {
    /// The file the RTF half holds for each picture that names a local file.
    local: BTreeMap<Pos<HtmlNode>, Payload<MediaBytes>>,
    /// The bytes of the files read so far.
    held: Len<Byte>,
    /// The pictures that follow the text of the block being written.
    after: Vec<ClipBlock>,
}

impl Pictures {
    /// What `nodes` carries beside its text. Word writes the address of a
    /// temporary file in the HTML and the bytes in the RTF. The order
    /// pairs the two, only when they hold as many pictures. A wrong guess would
    /// put a picture in the place of another.
    pub(super) fn of(nodes: &HtmlTree) -> Self {
        let mut names = Vec::new();
        let mut files = Vec::new();
        for at in nodes.positions() {
            let Some(HtmlData::Element { name, attrs }) = nodes.get(at).map(|node| &node.data)
            else {
                continue;
            };
            match name.as_str() {
                "img" if attr(attrs, "src").map(Address::of) == Some(Address::Disk) => {
                    names.push(at);
                }
                "script" if attr(attrs, "type") == Some(RTF_TYPE) => {
                    let held = nodes.get(at).map(|node| node.children.as_slice());
                    let text: String = held
                        .unwrap_or_default()
                        .iter()
                        .filter_map(|child| match &nodes.get(*child)?.data {
                            HtmlData::Text(text) => Some(text.as_str()),
                            _ => None,
                        })
                        .collect();
                    files = rtf::pictures(&text);
                }
                _ => {}
            }
        }
        let local = if names.len() == files.len() {
            names
                .into_iter()
                .zip(files)
                .filter_map(|(at, file)| Some((at, file?)))
                .collect()
        } else {
            BTreeMap::new()
        };
        Self {
            local,
            ..Self::default()
        }
    }

    fn file(&mut self, at: Pos<HtmlNode>, address: Address<'_>) -> ClipFile {
        let file = match address {
            Address::Data(text) => Payload::<MediaBytes>::from_base64(text),
            Address::Disk => self.local.remove(&at),
            Address::Elsewhere => None,
        };
        let Some(file) = file else {
            return ClipFile::Missing;
        };
        let held = self.held + Len::<Byte>::of(file.as_bytes().len());
        if held > PASTED_FILES_MAX {
            return ClipFile::TooLarge;
        }
        self.held = held;
        ClipFile::Whole(file)
    }
}

impl Reader {
    /// Read the picture an `img` names. It splits no paragraph: it lands
    /// before one whose text has not begun, and after any other. A picture
    /// with no address, or of one pixel, shows nothing: a page counts its
    /// readers with it. An import takes none (`PROSE-IO-023`).
    pub(super) fn picture(
        &mut self,
        at: Pos<HtmlNode>,
        attrs: &[HtmlAttr],
        style: &Declarations<'_>,
    ) {
        let begun = self.runs.iter().any(|run| !run.text.trim().is_empty());
        let Some(pictures) = &mut self.pictures else {
            return;
        };
        let src = attr(attrs, "src").map(str::trim).unwrap_or_default();
        let size = Size::new(
            side(style.value(CssProperty::Width), attr(attrs, "width")),
            side(style.value(CssProperty::Height), attr(attrs, "height")),
        );
        let dot = |side: Option<Px<Doc>>| side.is_some_and(|side| side <= Px::new(1.0));
        if src.is_empty() || (dot(size.width) && dot(size.height)) {
            return;
        }
        let block = ClipBlock {
            kind: ClipKind::Picture(Box::new(ClipPicture {
                file: pictures.file(at, Address::of(src)),
                alt: Validated::<AltText>::new(attr(attrs, "alt").unwrap_or_default().trim()),
                size,
                ..ClipPicture::default()
            })),
            runs: Vec::new(),
        };
        if begun {
            pictures.after.push(block);
        } else {
            self.write(block);
        }
    }

    /// Write the pictures that follow the text just written.
    pub(super) fn write_pictures(&mut self) {
        let after = self
            .pictures
            .as_mut()
            .map(|pictures| std::mem::take(&mut pictures.after));
        for block in after.into_iter().flatten() {
            self.write(block);
        }
    }

    /// Whether the last block written is a picture.
    pub(super) fn ends_on_picture(&self) -> bool {
        self.blocks
            .last()
            .is_some_and(|block| matches!(block.kind, ClipKind::Picture(_)))
    }
}

/// One side of a picture: the length its style sets, else the pixels its
/// attribute counts. A share of the page, or a unit of its text, is no size.
fn side(style: Option<&str>, attribute: Option<&str>) -> Option<Px<Doc>> {
    let value = style
        .filter(|value| !value.eq_ignore_ascii_case("auto"))
        .or(attribute)?
        .trim();
    let end = value
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(value.len());
    let (number, unit) = value.split_at_checked(end)?;
    let scale = match unit.trim().to_ascii_lowercase().as_str() {
        "" | "px" => 1.0,
        "pt" => 4.0 / 3.0,
        "in" => 96.0,
        "cm" => 96.0 / 2.54,
        _ => return None,
    };
    let length = number.parse::<f32>().ok()? * scale;
    (length > 0.0).then(|| Px::new(length))
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "picture_tests.rs"]
mod tests;
