//! The SVG reader of the images module: a file to its drawing.
//!
//! `usvg` parses the file into a normalized tree. Its font stack is off: the
//! browser has no system fonts, and flattening text to glyph paths would lose
//! the editable string. So its tree carries no text node, and each `<text>` is
//! read from the source with `roxmltree`.
//!
//! **One walk over two trees.** The source and the usvg tree are stepped
//! together. A text node then lands where the drawing put it: in document
//! order, inside the group that holds it, under that group's transform. Each
//! usvg child consumes the next source child that is not a `<text>`, and every
//! `<text>` passed on the way lands at that point.

use ambre_client_core::FileBytes;
use ambre_core::hash::{HashMap, HashSet};
use ambre_core::index::{IdxVec, Pos};
use ambre_core::{Payload, Rgb, Size};
use usvg::tiny_skia_path::PathSegment;

use crate::images::{
    SvgDepth, SvgImage, SvgItem, SvgJpeg, SvgKind, SvgNode, SvgPaint, SvgPath, SvgPicture,
    SvgPoint, SvgRect, SvgSegment, SvgSource, SvgStroke, SvgText, SvgTransform, SvgTree,
};

/// The deepest group the module walks. Toile refuses a drawing far shallower
/// than this (`Limits::max_depth`), so the bound only keeps a hostile file
/// from growing the module's stack.
const MAX_DEPTH: usize = 256;

/// The most text the entities of a file may expand to, in bytes (audit
/// `W707`). A real file declares a few short names, far below it.
const MAX_EXPANSION: usize = 16 << 20;

/// The most bytes an SVGZ body may inflate to.
const MAX_INFLATED: usize = 16 << 20;

/// The most nodes the parser builds from the source.
const MAX_SOURCE_NODES: u32 = 200_000;

/// The most nodes the drawing may hold once each `<use>` is expanded. Toile
/// takes far fewer elements, so the bound only keeps the module's memory.
const MAX_DRAWN_NODES: usize = 200_000;

/// The most bytes of embedded pictures one file may copy out.
const MAX_PICTURE_BYTES: usize = 64 << 20;

/// The most pixel bytes one file may decode: one picture at the edge bound.
const MAX_DECODED_BYTES: usize = 4 * (super::webp::MAX_EDGE.get() as usize).pow(2);

/// The drawing of the SVG file `data`.
///
/// Each expansion the file can ask for is bounded before it runs. That is the
/// text of its entities, the nodes each `<use>` copies, and the bytes of its
/// pictures (`INTEROP-027`). An SVGZ body inflates under its own bound first.
///
/// # Errors
///
/// [`ambre_core::FileRefusal::Malformed`] when the file does not parse, and
/// [`ambre_core::FileRefusal::PastBound`] when it passes a bound.
pub(super) fn read(data: &Payload<FileBytes>) -> Result<SvgTree, ambre_core::FileRefusal> {
    let body = inflated(data.as_bytes())?;
    let src = std::str::from_utf8(&body).map_err(|_| ambre_core::FileRefusal::Malformed)?;
    if expansion_bound(src) > MAX_EXPANSION {
        return Err(ambre_core::FileRefusal::PastBound);
    }
    let options = roxmltree::ParsingOptions {
        allow_dtd: true,
        nodes_limit: MAX_SOURCE_NODES,
        ..roxmltree::ParsingOptions::default()
    };
    let doc = roxmltree::Document::parse_with_options(src, options).map_err(|e| match e {
        roxmltree::Error::NodesLimitReached => ambre_core::FileRefusal::PastBound,
        _ => ambre_core::FileRefusal::Malformed,
    })?;
    if !drawn_within(&doc, MAX_DRAWN_NODES) {
        return Err(ambre_core::FileRefusal::PastBound);
    }
    let tree = usvg::Tree::from_xmltree(&doc, &usvg::Options::default())
        .map_err(|_| ambre_core::FileRefusal::Malformed)?;
    let mut walk = Walk {
        nodes: IdxVec::new(),
        depth: SvgDepth::Within,
        pictures: Budget::default(),
    };
    let root = walk.push(None, SvgKind::Group(transform(tree.root().abs_transform())));
    walk.group(tree.root(), root, Some(doc.root_element()), 0);
    if walk.pictures.past {
        return Err(ambre_core::FileRefusal::PastBound);
    }
    Ok(SvgTree::new(walk.nodes, SvgSource::Read, walk.depth))
}

/// The SVG text of `bytes`: an SVGZ body inflated, refused past
/// [`MAX_INFLATED`], and any other body as it is.
fn inflated(bytes: &[u8]) -> Result<std::borrow::Cow<'_, [u8]>, ambre_core::FileRefusal> {
    use std::io::Read as _;
    if !bytes.starts_with(&[0x1f, 0x8b]) {
        return Ok(std::borrow::Cow::Borrowed(bytes));
    }
    let mut out = Vec::new();
    // One byte past the bound tells a body at the bound from one past it.
    let cap = u64::try_from(MAX_INFLATED)
        .unwrap_or(u64::MAX)
        .saturating_add(1);
    flate2::read::GzDecoder::new(bytes)
        .take(cap)
        .read_to_end(&mut out)
        .map_err(|_| ambre_core::FileRefusal::Malformed)?;
    if out.len() > MAX_INFLATED {
        return Err(ambre_core::FileRefusal::PastBound);
    }
    Ok(std::borrow::Cow::Owned(out))
}

/// An upper bound on the text the general entities of `src` expand to.
///
/// The parser follows at most 255 references below each reference of the
/// body, so one reference yields at most 256 values. Each value is at most
/// the longest value declared. A file with no declared value expands nothing.
fn expansion_bound(src: &str) -> usize {
    let mut longest = 0;
    let mut rest = src;
    while let Some((_, after)) = rest.split_once("<!ENTITY") {
        let Some(open) = after.find(['"', '\'', '>']) else {
            break;
        };
        let Some((_, tail)) = after.split_at_checked(open) else {
            break;
        };
        let mut chars = tail.chars();
        let quote = chars.next();
        let body = chars.as_str();
        rest = match quote {
            Some(q @ ('"' | '\'')) => match body.split_once(q) {
                Some((value, more)) => {
                    longest = longest.max(value.len());
                    more
                }
                None => {
                    longest = longest.max(body.len());
                    ""
                }
            },
            _ => body,
        };
    }
    if longest == 0 {
        return 0;
    }
    let references = src
        .match_indices('&')
        .filter_map(|(at, _)| src.get(at + 1..))
        .filter(|after| !after.starts_with('#') && !is_predefined(after))
        .count();
    references.saturating_mul(256).saturating_mul(longest)
}

/// Whether `rest`, the text after a `&`, names one of the five entities
/// XML predefines, which expand to one character.
fn is_predefined(rest: &str) -> bool {
    ["amp;", "lt;", "gt;", "quot;", "apos;"]
        .iter()
        .any(|name| rest.starts_with(name))
}

/// Whether the drawing of `doc`, each `<use>` copying the subtree it names,
/// holds at most `limit` nodes. A `<use>` that reaches itself has no bound.
///
/// The count runs on an explicit stack and visits each element once. So a
/// deep or wide file costs no recursion and no more than its own size.
fn drawn_within(doc: &roxmltree::Document, limit: usize) -> bool {
    let ids: HashMap<&str, roxmltree::NodeId> = doc
        .descendants()
        .filter_map(|n| n.attribute("id").map(|id| (id, n.id())))
        .collect();
    let edges = |id: roxmltree::NodeId| -> Vec<roxmltree::NodeId> {
        let Some(node) = doc.get_node(id) else {
            return Vec::new();
        };
        let mut next: Vec<roxmltree::NodeId> = node
            .children()
            .filter(roxmltree::Node::is_element)
            .map(|c| c.id())
            .collect();
        if node.has_tag_name("use") {
            let href = node
                .attribute(("http://www.w3.org/1999/xlink", "href"))
                .or_else(|| node.attribute("href"));
            if let Some(target) = href
                .and_then(|h| h.strip_prefix('#'))
                .and_then(|h| ids.get(h))
            {
                next.push(*target);
            }
        }
        next
    };
    let mut counted: HashMap<roxmltree::NodeId, usize> = HashMap::default();
    let mut open: HashSet<roxmltree::NodeId> = HashSet::default();
    let mut stack = vec![(doc.root_element().id(), false)];
    while let Some((id, closing)) = stack.pop() {
        if closing {
            let total = edges(id).iter().fold(1usize, |sum, e| {
                sum.saturating_add(counted.get(e).copied().unwrap_or(0))
            });
            if total > limit {
                return false;
            }
            counted.insert(id, total);
            open.remove(&id);
        } else if !counted.contains_key(&id) {
            if !open.insert(id) {
                return false;
            }
            stack.push((id, true));
            stack.extend(edges(id).into_iter().map(|e| (e, false)));
        }
    }
    true
}

/// What the pictures of one file took so far, and whether they passed it.
#[derive(Default)]
struct Budget {
    /// The bytes of the pictures copied out of the tree.
    copied: usize,
    /// The bytes of the pixels decoded here.
    decoded: usize,
    /// Whether a picture passed either bound: the whole file is refused.
    past: bool,
}

impl Budget {
    /// Charge a copy of `len` bytes, `false` once past the bound.
    fn copy(&mut self, len: usize) -> bool {
        self.copied = self.copied.saturating_add(len);
        self.past |= self.copied > MAX_PICTURE_BYTES;
        !self.past
    }

    /// Charge a decode of `len` pixel bytes, `false` once past the bound.
    fn decode(&mut self, len: usize) -> bool {
        self.decoded = self.decoded.saturating_add(len);
        self.past |= self.decoded > MAX_DECODED_BYTES;
        !self.past
    }
}

struct Walk {
    nodes: IdxVec<SvgNode, SvgItem>,
    depth: SvgDepth,
    pictures: Budget,
}

impl Walk {
    /// Append a node under `parent`, and return its position.
    fn push(&mut self, parent: Option<Pos<SvgNode>>, kind: SvgKind) -> Pos<SvgNode> {
        let at = self.nodes.push(SvgItem {
            children: Vec::new(),
            kind,
        });
        if let Some(parent) = parent.and_then(|p| self.nodes.get_mut(p)) {
            parent.children.push(at);
        }
        at
    }

    /// Walk the children of `group` into the node `at`, the source children
    /// of `xml` beside them. `depth` counts the groups above.
    fn group(
        &mut self,
        group: &usvg::Group,
        at: Pos<SvgNode>,
        xml: Option<roxmltree::Node>,
        depth: usize,
    ) {
        let tf = transform(group.abs_transform());
        // The source children paired against the usvg children, in document
        // order, popped from the back.
        let mut source: Vec<roxmltree::Node> = xml
            .map(|n| n.children().filter(|c| is_drawn(*c)).collect())
            .unwrap_or_default();
        source.reverse();
        for node in group.children() {
            let paired = self.text_before_next(&mut source, at, tf);
            match node {
                usvg::Node::Group(g) => {
                    if depth >= MAX_DEPTH {
                        self.depth = SvgDepth::Exceeded;
                        continue;
                    }
                    let child = self.push(Some(at), SvgKind::Group(transform(g.abs_transform())));
                    self.group(g, child, paired, depth + 1);
                }
                usvg::Node::Path(p) => {
                    self.push(Some(at), SvgKind::Path(path(p)));
                }
                // The font stack is off, so usvg yields no text node.
                usvg::Node::Text(_) => {}
                usvg::Node::Image(img) => {
                    if let Some(image) = image(img, &mut self.pictures) {
                        self.push(Some(at), SvgKind::Image(image));
                    }
                }
            }
        }
        // The text after the last drawn node of this group.
        while let Some(node) = source.pop() {
            if node.has_tag_name("text") {
                self.push(Some(at), SvgKind::Text(text(node, tf)));
            }
        }
    }

    /// Land every `<text>` up to the next drawn source child, and return that
    /// child.
    fn text_before_next<'a, 'input>(
        &mut self,
        source: &mut Vec<roxmltree::Node<'a, 'input>>,
        at: Pos<SvgNode>,
        tf: SvgTransform,
    ) -> Option<roxmltree::Node<'a, 'input>> {
        while let Some(node) = source.pop() {
            if node.has_tag_name("text") {
                self.push(Some(at), SvgKind::Text(text(node, tf)));
            } else {
                return Some(node);
            }
        }
        None
    }
}

/// Whether a source element carries drawn content, and therefore pairs with a
/// node of the usvg tree. `<defs>` and the metadata elements beside it describe
/// the drawing without being in it.
fn is_drawn(node: roxmltree::Node) -> bool {
    node.is_element()
        && !matches!(
            node.tag_name().name(),
            "defs" | "title" | "desc" | "metadata" | "style"
        )
}

/// A `<text>` of the source: the text of its descendants, its baseline and
/// its size, under the transform of the group around it.
fn text(node: roxmltree::Node, tf: SvgTransform) -> SvgText {
    // The text children alone: the element's own accessor would count twice.
    let body: String = node
        .descendants()
        .filter(|d| d.is_text())
        .filter_map(|d| d.text())
        .collect();
    let number = |name: &str| node.attribute(name).and_then(|v| v.parse::<f64>().ok());
    SvgText {
        body: body.trim().to_owned(),
        x: number("x").unwrap_or(0.0),
        y: number("y").unwrap_or(0.0),
        size: node
            .attribute("font-size")
            .and_then(|v| v.trim_end_matches("px").parse::<f64>().ok())
            .unwrap_or(16.0),
        transform: tf,
    }
}

fn path(p: &usvg::Path) -> SvgPath {
    let point = |p: usvg::tiny_skia_path::Point| SvgPoint { x: p.x, y: p.y };
    SvgPath {
        segments: p
            .data()
            .segments()
            .map(|seg| match seg {
                PathSegment::MoveTo(a) => SvgSegment::MoveTo(point(a)),
                PathSegment::LineTo(a) => SvgSegment::LineTo(point(a)),
                PathSegment::QuadTo(a, b) => SvgSegment::QuadTo(point(a), point(b)),
                PathSegment::CubicTo(a, b, c) => SvgSegment::CubicTo(point(a), point(b), point(c)),
                PathSegment::Close => SvgSegment::Close,
            })
            .collect(),
        transform: transform(p.abs_transform()),
        fill: p.fill().map(|f| paint(f.paint(), f.opacity().get())),
        stroke: p.stroke().map(|s| SvgStroke {
            paint: paint(s.paint(), s.opacity().get()),
            width: s.width().get(),
        }),
    }
}

fn paint(paint: &usvg::Paint, opacity: f32) -> SvgPaint {
    match paint {
        usvg::Paint::Color(c) => SvgPaint::Solid {
            color: Rgb::from_channels(c.red, c.green, c.blue),
            opacity,
        },
        _ => SvgPaint::Other,
    }
}

/// The thumbnail of an embedded JPEG picture, under the bound a WebP picture
/// takes, or the decoder's refusal.
fn jpeg(data: Payload<FileBytes>) -> SvgPicture {
    let Some(size) = crate::jpeg::stored_size(&data) else {
        return SvgPicture::JpegRefused(crate::jpeg::JpegRefusal::NotJpeg);
    };
    let request = crate::jpeg::JpegDecode {
        data,
        bound: Size::new(super::webp::MAX_EDGE, super::webp::MAX_EDGE),
        size: crate::images::thumb_size(size),
        turn: crate::jpeg::JpegTurn::Stored,
    };
    match super::picture::jpeg::decode(&request) {
        Ok(thumb) => SvgPicture::Jpeg(SvgJpeg {
            data: request.data,
            size,
            thumb,
        }),
        Err(refusal) => SvgPicture::JpegRefused(refusal),
    }
}

/// The picture of `img`, `None` once the pictures of the file passed their
/// budget. Each copy and each decode is charged before the next one runs.
fn image(img: &usvg::Image, budget: &mut Budget) -> Option<SvgImage> {
    let picture = match img.kind() {
        usvg::ImageKind::PNG(d) => budget
            .copy(d.len())
            .then(|| SvgPicture::Png(Payload::new(d.to_vec())))?,
        // A JPEG picture keeps its file for the store, and its thumbnail is
        // decoded here, since Main cannot.
        usvg::ImageKind::JPEG(d) => {
            let picture = budget
                .copy(d.len())
                .then(|| jpeg(Payload::new(d.to_vec())))?;
            if let SvgPicture::Jpeg(j) = &picture {
                budget.decode(j.thumb.rgba.as_bytes().len()).then_some(())?;
            }
            picture
        }
        usvg::ImageKind::GIF(_) => SvgPicture::Gif,
        // A WebP picture is decoded here, since Main cannot; one the decoder
        // refuses stays WebP, and Toile reports it.
        usvg::ImageKind::WEBP(d) => {
            budget.copy(d.len()).then_some(())?;
            match super::webp::decode(&Payload::new(d.to_vec())) {
                Ok(pixels) => {
                    budget.decode(pixels.rgba.as_bytes().len()).then_some(())?;
                    SvgPicture::WebpPixels(pixels)
                }
                Err(_) => SvgPicture::Webp,
            }
        }
        usvg::ImageKind::SVG(_) => SvgPicture::Svg,
    };
    let r = img.abs_bounding_box();
    Some(SvgImage {
        picture,
        bounds: SvgRect {
            left: r.left(),
            top: r.top(),
            right: r.right(),
            bottom: r.bottom(),
        },
    })
}

const fn transform(tf: usvg::Transform) -> SvgTransform {
    SvgTransform {
        sx: tf.sx,
        kx: tf.kx,
        tx: tf.tx,
        ky: tf.ky,
        sy: tf.sy,
        ty: tf.ty,
    }
}

/// The tests of the SVG reader.
#[cfg(test)]
#[path = "svg_tests.rs"]
mod tests;
