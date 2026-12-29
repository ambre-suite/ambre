//! Read-only derivation for [`ToileState`](super::ToileState): turning the
//! CRDT + derived caches into the culled, z-ordered [`DisplayViewport`] the UI
//! thread paints. Split out of `state/mod.rs`; this impl block only reads
//! `self` and never mutates the document. Shared helpers come from
//! [`super::codec`].

use ambre_core::hash::HashSet;
use ambre_core::{Board, Bounded, Px, StoredBoard};

use kurbo::{Affine, BezPath, Rect};

use crate::logic::animate::{FrameSnapshot, SnapElement};
use crate::logic::command::{
    DisplayConnector, DisplayElement, DisplayGeom, DisplayNode, DisplayViewport, ToileEvent,
    Viewport,
};
use crate::logic::connector::outline_meets;
use crate::logic::fit::refit;
use ambre_core::id::{Connector, Document, Element, Id};

use crate::logic::document::style_keys::{self, StyleReading, Styled};
use crate::logic::document::values::{
    ElementKind, ElementStyle, LinkTarget, ShapeKind, StrokePoint, UnitFraction,
};
use crate::logic::stroke::smooth_stroke;

use super::ToileState;
use super::codec::has_type;
use super::codec::{
    bin_of, body_of, connector_label, doc_type_from_tag, drawn_path, f64_of, kind_of, locked,
    read_connector, rotation_of, str_of, stroke_aabb,
};
use super::names::{BoardKey, ElementKey, Fields, board};

/// The stored file an image element names, `None` when it names none or
/// a peer wrote an address that does not parse.
pub(super) fn image_address(
    em: &Fields<ElementKey>,
) -> Option<ambre_core::Validated<ambre_core::ContentHash>> {
    str_of(em, ElementKey::Hash)
        .and_then(|hash| ambre_core::Validated::<ambre_core::ContentHash>::parse(&hash).ok())
}

/// A stored stroke sample as the reader takes it: the same 12 bytes as a
/// [`StrokePoint`], with a pressure the reader clamps (`TOILE-268`).
///
/// A pressure above 1 reads as 1, a pressure below 0 reads as 0, and NaN
/// reads as 1, the value every writer stores. A peer that wrote a bad
/// pressure thus loses no stroke over a field the board never draws.
#[derive(serde::Deserialize)]
struct StoredPoint {
    x: Px<StoredBoard>,
    y: Px<StoredBoard>,
    #[serde(deserialize_with = "clamped_pressure")]
    pressure: Bounded<UnitFraction>,
}

/// The most samples a stroke is read with. A pen stroke of a minute at
/// 240 samples a second holds 14 400 (`TOILE-319`, audit `W445`).
pub(super) const STROKE_MAX_SAMPLES: ambre_core::Count<StrokeSamples> =
    ambre_core::Count::<StrokeSamples>::new(32_768);

/// The samples of one stored stroke.
pub(super) enum StrokeSamples {}

impl ambre_core::NarrowCount for StrokeSamples {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("StrokeSamples");
}

/// A stored coordinate held inside the world bound, as a box is (`TOILE-274`):
/// one that is not finite reads as zero (`TOILE-319`).
fn on_world(v: Px<StoredBoard>) -> Px<StoredBoard> {
    let bound = Px::<StoredBoard>::new(1_000_000.0);
    if v.is_finite() {
        v.clamp(-bound, bound)
    } else {
        Px::new(0.0)
    }
}

impl StoredPoint {
    fn into_sample(self) -> StrokePoint {
        StrokePoint {
            x: on_world(self.x),
            y: on_world(self.y),
            pressure: self.pressure,
        }
    }
}

/// Read a stored pressure, clamped into `0 ..= 1`, NaN as 1.
fn clamped_pressure<'de, D: serde::Deserializer<'de>>(
    reader: D,
) -> Result<Bounded<UnitFraction>, D::Error> {
    let stored = <f32 as serde::Deserialize>::deserialize(reader)?;
    Ok(
        Bounded::<UnitFraction>::new(stored.clamp(0.0, 1.0))
            .unwrap_or(Bounded::<UnitFraction>::ONE),
    )
}

impl ToileState {
    pub(super) fn viewport_event(&self) -> ToileEvent {
        ToileEvent::ViewportData(self.derive_viewport())
    }

    /// Build the culled, z-ordered `DisplayViewport` for the current viewport.
    pub(super) fn derive_viewport(&self) -> DisplayViewport {
        let mut view = self.derive_viewport_at(self.viewport);
        // The badges belong to the live board alone. A page of an export
        // derives its camera through `derive_viewport_at` and draws none, so
        // it never reads the deck (`TOILE-IO-099`).
        view.slides = self.slide_numbers(&view.nodes);
        view
    }

    /// Build the culled, z-ordered `DisplayViewport` for an **arbitrary** camera
    /// `vp`, without touching `self.viewport`. The presentation / PDF-export
    /// passes drive one board through a sequence of slide cameras. They must not
    /// mutate-then-restore `self.viewport`, which would race a concurrent
    /// `SetViewport` from the live UI thread. Read-only, so the same
    /// `ToileState` can be walked from any camera.
    pub(super) fn derive_viewport_at(&self, vp: Viewport) -> DisplayViewport {
        let visible: HashSet<Id<Element>> = self.index.query_visible(&vp).collect();
        let frame = vp.to_world_rect();
        let wires = self.wires();
        // An arrow is culled like an element (`TOILE-045`). The box of its
        // cached ends goes first, before the document is read. Then the
        // routed outline decides, since a diagonal's box overstates it
        // (`TOILE-207`). Its reach widens the frame, so a caption counts.
        let meets = |id: &Id<Connector>| {
            wires.get(id).and_then(|w| {
                let wide = frame.inflate(w.reach.get(), w.reach.get());
                let ends = w.conn.ends(self.standing())?;
                let path = w
                    .conn
                    .hull(ends)
                    .overlaps(wide)
                    .then(|| w.conn.route(ends))?;
                outline_meets(&path, wide).then_some(path)
            })
        };
        let mut nodes = Vec::new();
        // Every visible element the order lists, so the omitted remainder is the
        // difference, not a second pass over the element map (`TOILE-058`).
        // Borrowed from the order rather than cloned: this walk runs on every
        // camera, and an `Id<Element>` owns a heap string.
        let mut listed: HashSet<&Id<Element>> = HashSet::default();
        for node in &self.layers {
            match node {
                crate::logic::document::values::NodeId::Element(id) if visible.contains(id) => {
                    listed.insert(id);
                    if let Some(de) = self.display_element(id) {
                        nodes.push(DisplayNode::Element(de));
                    }
                }
                crate::logic::document::values::NodeId::Connector(id) => {
                    if let Some(path) = meets(id)
                        && let Some(dc) = self.display_connector(id, path)
                    {
                        nodes.push(DisplayNode::Connector(dc));
                    }
                }
                crate::logic::document::values::NodeId::Element(_) => {} // culled
            }
        }
        // An element the document holds but the order omits still paints, last,
        // in an order every peer computes alike: by id (`TOILE-058`, `TOILE-121`).
        // The order lists every visible element on a board no concurrent change
        // tore, so the common camera stops on the count and sorts nothing.
        if listed.len() < visible.len() {
            let mut omitted: Vec<&Id<Element>> =
                visible.iter().filter(|id| !listed.contains(*id)).collect();
            omitted.sort_unstable();
            for id in omitted {
                if let Some(de) = self.display_element(id) {
                    nodes.push(DisplayNode::Element(de));
                }
            }
        }
        self.lock_members(&mut nodes);
        DisplayViewport {
            version: self.viewport_version,
            viewport: vp,
            // One map lookup per frame: the register is board scaffolding,
            // and a peer can rewrite it at any time (`TOILE-UI-279`).
            // A board that holds none sends zero, which the view replaces.
            grid_unit: Px::<Board>::new(
                f64_of(&board(&self.doc), BoardKey::GridSize).unwrap_or(0.0),
            ),
            ground: self.board_ground(),
            reactions: self.reaction_counts_by_target(&visible),
            pins: self.comment_pins(&visible, &vp),
            slides: Default::default(),
            nodes,
        }
    }

    /// Mark the members of each locked group among `nodes` as locked, so every
    /// pick skips them with their group (`TOILE-UI-006`). A group shows wherever
    /// one of its members does.
    fn lock_members(&self, nodes: &mut [DisplayNode]) {
        let shown = || {
            nodes.iter().filter_map(|n| match n {
                DisplayNode::Element(e) => Some(e),
                DisplayNode::Connector(_) => None,
            })
        };
        // The common camera shows no locked group, and stops on this scan.
        if !shown().any(|e| e.kind == ElementKind::Group && e.locked.is_locked()) {
            return;
        }
        let ids: Vec<Id<Element>> = shown().map(|e| e.id.clone()).collect();
        let held = self.under_lock(&ids);
        for node in nodes {
            if let DisplayNode::Element(e) = node
                && held.contains(&e.id)
            {
                e.locked = crate::message::LockState::Locked;
            }
        }
    }

    /// The slide number of each frame among `nodes` that the show plays
    /// (`TOILE-UI-492`). A camera that shows no frame reads no deck, so the
    /// common pan over content costs one scan of the nodes and nothing more.
    fn slide_numbers(
        &self,
        nodes: &[DisplayNode],
    ) -> std::collections::BTreeMap<Id<Element>, ambre_core::index::Pos<crate::message::Slide>>
    {
        let frames: Vec<&Id<Element>> = nodes
            .iter()
            .filter_map(|node| match node {
                DisplayNode::Element(e) if e.kind == ElementKind::Frame => Some(&e.id),
                _ => None,
            })
            .collect();
        if frames.is_empty() {
            return std::collections::BTreeMap::new();
        }
        self.show_order()
            .into_iter()
            .enumerate()
            .map(|(rank, frame)| {
                (
                    Id::<Element>::from(frame),
                    ambre_core::index::Pos::from_usize(rank),
                )
            })
            .filter(|(id, _)| frames.contains(&id))
            .collect()
    }

    /// The address of each picture the board draws at any of `cameras`, each
    /// once and sorted: the image elements
    /// [`derive_viewport_at`](Self::derive_viewport_at) keeps there. It
    /// reads the picture cache alone, so its cost follows the image elements
    /// and the cameras, never the other elements. The request of a deck
    /// export lists the stored files to fetch with it and derives no page
    /// (`TOILE-IO-099`).
    #[cfg(feature = "pdf")]
    pub(crate) fn pictures_at(
        &self,
        cameras: impl Iterator<Item = Viewport>,
    ) -> Vec<ambre_core::Validated<ambre_core::ContentHash>> {
        let cameras: Vec<Viewport> = cameras.collect();
        let mut pictures: Vec<_> = self
            .pictures
            .iter()
            .filter(|(id, _)| self.index.seen_by(id, &cameras))
            .map(|(_, hash)| hash.clone())
            .collect();
        pictures.sort_unstable();
        pictures.dedup();
        pictures
    }

    /// Capture a frame's animatable set as a [`FrameSnapshot`] for Smart Animate
    /// (`toile-presentation`). The elements are the frame's **declared**
    /// `children`, membership being explicit, not spatial. Each carries the
    /// unrotated element rect, its rotation, and the style opacity / fill the
    /// solver interpolates. The rect is the drawn one (not the
    /// rotation-expanded `bounds` cache) with rotation kept separate, mirroring
    /// `display_element` so the tween matches what the
    /// renderer paints. A child whose element map is gone is skipped. Read-only:
    /// this derives the two snapshots the camera pass feeds to `smart_animate`.
    pub fn frame_snapshot(&self, frame: &Id<Element>) -> FrameSnapshot {
        let elements = self
            .children_of(frame)
            .into_iter()
            .filter_map(|id| {
                let em = self.element_map(&id)?;
                let style = self.style_read(&em);
                // A group carries no stored geometry: its rect is the derived
                // member-union AABB, read from the bounds cache.
                let bounds = if has_type(&em, ElementKind::Group) {
                    self.bounds.get(&id).copied().unwrap_or_default()
                } else {
                    self.drawn_box(&id, &em)
                };
                Some(SnapElement {
                    id,
                    bounds,
                    rotation: rotation_of(&em),
                    opacity: style.opacity,
                    fill: style.fill,
                })
            })
            .collect();
        FrameSnapshot { elements }
    }

    /// The unrotated world rect (`x/y/w/h`, or the derived member union for a
    /// group) of `id`, or `None` if the element map is gone. Mirrors the geometry
    /// branch of [`display_element`](Self::display_element); used by the
    /// presentation camera pass as the fit target for a slide.
    pub(crate) fn element_rect(&self, id: &Id<Element>) -> Option<Rect> {
        let em = self.element_map(id)?;
        if has_type(&em, ElementKind::Group) {
            Some(self.bounds.get(id).copied().unwrap_or_default())
        } else {
            Some(self.drawn_box(id, &em))
        }
    }

    pub(super) fn display_element(&self, id: &Id<Element>) -> Option<DisplayElement> {
        let em = self.element_map(id)?;
        // A group has no stored geometry: its bounds are the derived member union
        // Read them from the derived cache.
        let is_group = has_type(&em, ElementKind::Group);
        let bounds = if is_group {
            let r = self.bounds.get(id).copied().unwrap_or_default();
            Rect::new(r.x0, r.y0, r.x0 + r.width(), r.y0 + r.height())
        } else {
            self.drawn_box(id, &em)
        };
        let rot = rotation_of(&em);
        let style = self.style_read(&em);
        let kind = kind_of(&em);
        // World transform: rotation about the AABB center.
        let center = bounds.center();
        let transform = Affine::translate(center.to_vec2())
            * Affine::rotate(rot.get())
            * Affine::translate(-center.to_vec2());
        let geom = self.geom_for(id, &em, kind, bounds);
        // The immediate enclosing group (if any): the UI resolves group-scope
        // selection by walking this edge upward.
        let group = self.enclosing_group(id);
        let frame = if group.is_none() {
            self.frame_of(id)
        } else {
            None
        };
        Some(DisplayElement {
            id: id.clone(),
            kind,
            transform,
            bounds,
            locked: crate::message::LockState::locked_if(locked(&em)),
            style,
            geom,
            // The link register, absent on an element that carries none
            // (`toile-links`).
            link: self.link_read(bin_of(&em, ElementKey::Link).as_deref()),
            group,
            frame,
            laid: self.laid_frame(id),
            placed_by: self.placer_of(id),
        })
    }

    fn geom_for(
        &self,
        id: &Id<Element>,
        em: &Fields<ElementKey>,
        kind: ElementKind,
        bounds: Rect,
    ) -> DisplayGeom {
        match kind {
            // A shape with an area carries its label (`TOILE-309`). A label
            // the map lacks draws as none, as on a board of version 2.
            ElementKind::Shape(ShapeKind::Rect) => {
                DisplayGeom::Rect(body_of(em).unwrap_or_default())
            }
            ElementKind::Shape(ShapeKind::Ellipse) => {
                DisplayGeom::Ellipse(body_of(em).unwrap_or_default())
            }
            ElementKind::Shape(ShapeKind::Triangle) => {
                DisplayGeom::Triangle(body_of(em).unwrap_or_default())
            }
            ElementKind::Shape(ShapeKind::Flow(shape)) => {
                DisplayGeom::Flow(shape, body_of(em).unwrap_or_default())
            }
            ElementKind::Shape(ShapeKind::Line) => {
                let mut p = BezPath::new();
                p.move_to((bounds.x0, bounds.y0));
                p.line_to((bounds.x1, bounds.y1));
                DisplayGeom::Path(p)
            }
            ElementKind::Shape(ShapeKind::Path) => {
                DisplayGeom::Path(drawn_path(em, bounds).unwrap_or_default())
            }
            // An image or an embed that names no source paints its placeholder.
            ElementKind::Image => DisplayGeom::Image(image_address(em)),
            // A peer may have written any text here, so the stored address
            // passes the same check as a typed one (`TOILE-267`).
            ElementKind::Embed => DisplayGeom::Embed(str_of(em, ElementKey::Url).and_then(|url| {
                ambre_core::Validated::<crate::message::WebAddress>::parse(&url).ok()
            })),
            ElementKind::DocEmbed => {
                // Parse back the reference; on any parse failure fall to Frame so
                // the node still paints a placeholder rather than vanishing.
                match (
                    str_of(em, ElementKey::DocId)
                        .and_then(|id| Id::<Document>::parse_str(&id).ok()),
                    str_of(em, ElementKey::DocType).and_then(|tag| doc_type_from_tag(&tag)),
                ) {
                    (Some(document_id), Some(doc_type)) => DisplayGeom::DocEmbed {
                        document_id,
                        doc_type,
                        focused: crate::message::InputFocus::Board,
                    },
                    _ => DisplayGeom::Frame(String::new()),
                }
            }
            // A frame is untitled until someone names it.
            ElementKind::Frame => {
                DisplayGeom::Frame(str_of(em, ElementKey::Name).unwrap_or_default())
            }
            ElementKind::Group => DisplayGeom::Group,
            ElementKind::Chart => DisplayGeom::Chart(self.drawn_chart(id, em, bounds.size())),
            // A body the map lacks draws as an empty one.
            ElementKind::Sticky => DisplayGeom::Sticky(body_of(em).unwrap_or_default()),
            ElementKind::Text => DisplayGeom::Text(body_of(em).unwrap_or_default()),
            ElementKind::Drawing => DisplayGeom::Stroke(self.stroke_of(em, bounds)),
        }
    }

    /// The smoothed samples of a freehand stroke, in world units, as the board
    /// draws them in the box `at` (`TOILE-383`). No samples read as an empty stroke, which is not a decode
    /// failure.
    pub(super) fn stroke_of(&self, em: &Fields<ElementKey>, at: Rect) -> Vec<kurbo::Point> {
        let raw = bin_of(em, ElementKey::Points).unwrap_or_default();
        let pts: Vec<StrokePoint> = postcard::from_bytes::<Vec<StoredPoint>>(&raw)
            .map(|stored| {
                stored
                    .into_iter()
                    .take(usize::try_from(STROKE_MAX_SAMPLES.get()).unwrap_or(usize::MAX))
                    .map(StoredPoint::into_sample)
                    .collect()
            })
            .unwrap_or_else(|_| {
                // A stroke this build cannot decode draws as no stroke at all,
                // which is an absence the user is owed a word about
                // (`SCHEMA-003`).
                self.note_undecodable(&raw);
                Vec::new()
            });
        let mut out = Vec::new();
        smooth_stroke(&pts, &mut out);
        if let Some(fit) = refit(stroke_aabb(&pts), at) {
            for point in &mut out {
                *point = fit * *point;
            }
        }
        out
    }

    /// The style the map of an element or of an arrow holds, noting a stored
    /// value this build cannot read (`SCHEMA-003`). That field shows as the
    /// base of its map, and the others as they are stored.
    pub(super) fn style_read<K: Styled>(&self, map: &Fields<K>) -> ElementStyle {
        let (style, reading) = style_keys::read(map);
        if reading == StyleReading::Partial {
            self.note_unread();
        }
        style
    }

    /// Decode a `"link"` register, noting one this build cannot read. A missing or empty register is
    /// an element carrying no link, which is not a decode failure.
    fn link_read(&self, bytes: Option<&[u8]>) -> Option<LinkTarget> {
        let bytes = bytes.filter(|b| !b.is_empty())?;
        let link = LinkTarget::from_bytes(bytes);
        if link.is_none() {
            self.note_undecodable(bytes);
        }
        link
    }

    /// The arrow `id` as the UI paints it, along the outline the cull routed.
    pub(super) fn display_connector(
        &self,
        id: &Id<Connector>,
        path: BezPath,
    ) -> Option<DisplayConnector> {
        let cm = self.connector_map(id)?;
        let conn = read_connector(id.clone(), &cm)?;
        Some(DisplayConnector {
            id: id.clone(),
            path,
            path_type: conn.path_type,
            style: self.style_read(&cm),
            arrows: conn.arrows,
            // A connector minted before the caption field carries none.
            label: connector_label(&cm).unwrap_or_default(),
        })
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "derive_tests.rs"]
mod tests;
