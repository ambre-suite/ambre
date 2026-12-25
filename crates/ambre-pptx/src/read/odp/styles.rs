//! The styles of the presentation: their families, their properties, their
//! layers of inheritance and the index that resolves a name.

use std::collections::BTreeMap;

use super::Doc;
use super::values::length;
use crate::model::SlideSize;
use crate::read::xml::{Element, Ns};

/// The family of a style, as `style:family` names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Family {
    Graphic,
    Presentation,
    Paragraph,
    Text,
    DrawingPage,
}

impl Family {
    /// The family `style:family` spells, if the reader follows it.
    fn of(spelled: &str) -> Option<Self> {
        match spelled {
            "graphic" => Some(Self::Graphic),
            "presentation" => Some(Self::Presentation),
            "paragraph" => Some(Self::Paragraph),
            "text" => Some(Self::Text),
            "drawing-page" => Some(Self::DrawingPage),
            _ => None,
        }
    }
}

/// The group of properties of a style one property belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Props {
    Graphic,
    Paragraph,
    Text,
    DrawingPage,
}

impl Props {
    /// The element of a style that holds the group.
    const fn element(self) -> &'static str {
        match self {
            Self::Graphic => "graphic-properties",
            Self::Paragraph => "paragraph-properties",
            Self::Text => "text-properties",
            Self::DrawingPage => "drawing-page-properties",
        }
    }
}

/// One property of a style: its group, its namespace and its name.
#[derive(Clone, Copy, Debug)]
pub(super) struct Prop {
    group: Props,
    ns: Ns,
    name: &'static str,
}

impl Prop {
    pub(super) const fn new(group: Props, ns: Ns, name: &'static str) -> Self {
        Self { group, ns, name }
    }
}

/// One style a shape names, where a property lookup starts.
#[derive(Clone, Copy, Debug)]
pub(super) struct Layer<'a> {
    pub(super) doc: Doc,
    pub(super) family: Family,
    pub(super) name: &'a str,
}

/// Where a style is declared: among the automatic styles of one part, or
/// among the common styles both parts see.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Scope {
    Content,
    Styles,
    Common,
}

impl Scope {
    /// The automatic styles of `doc`.
    const fn automatic(doc: Doc) -> Self {
        match doc {
            Doc::Content => Self::Content,
            Doc::Styles => Self::Styles,
        }
    }
}

/// A thing of the styles part a name looks up, beside the styles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Named {
    Master,
    Layout,
    Gradient,
    Hatch,
    Font,
}

/// Every style, master page, page layout, gradient, hatch and font face of
/// the two parts, by name.
pub(super) struct StyleIndex<'a> {
    styles: BTreeMap<(Scope, Family, &'a str), &'a Element>,
    named: BTreeMap<(Named, &'a str), &'a Element>,
    lists: BTreeMap<(Scope, &'a str), &'a Element>,
    defaults: BTreeMap<Family, &'a Element>,
}

impl<'a> StyleIndex<'a> {
    pub(super) fn of(content: &'a Element, styles: Option<&'a Element>) -> Self {
        let mut index = Self {
            styles: BTreeMap::new(),
            named: BTreeMap::new(),
            lists: BTreeMap::new(),
            defaults: BTreeMap::new(),
        };
        let keyed = |scope: Scope, e: &'a Element| {
            let family = Family::of(e.attr_in(Ns::Style, "family")?)?;
            Some(((scope, family, e.attr_in(Ns::Style, "name")?), e))
        };
        let name = |kind: Named, ns: Ns, e: &'a Element| Some(((kind, e.attr_in(ns, "name")?), e));
        let list = |scope: Scope, e: &'a Element| {
            let name = e
                .is(Ns::Text, "list-style")
                .then(|| e.attr_in(Ns::Style, "name"))??;
            Some(((scope, name), e))
        };
        let styles_of = |root: &'a Element, name: &str| -> Vec<&'a Element> {
            root.child(Ns::Office, name)
                .map(|s| s.elements().collect())
                .unwrap_or_default()
        };
        for e in styles_of(content, "automatic-styles") {
            if e.is(Ns::Style, "style") {
                index.styles.extend(keyed(Scope::Content, e));
            }
            index.lists.extend(list(Scope::Content, e));
        }
        for root in std::iter::once(content).chain(styles) {
            for decl in styles_of(root, "font-face-decls") {
                index.named.extend(name(Named::Font, Ns::Style, decl));
            }
        }
        if let Some(styles) = styles {
            for e in styles_of(styles, "automatic-styles") {
                index.lists.extend(list(Scope::Styles, e));
                if e.is(Ns::Style, "style") {
                    index.styles.extend(keyed(Scope::Styles, e));
                } else if e.is(Ns::Style, "page-layout") {
                    index.named.extend(name(Named::Layout, Ns::Style, e));
                }
            }
            for e in styles_of(styles, "styles") {
                index.lists.extend(list(Scope::Common, e));
                match (e.ns, e.name()) {
                    (Ns::Style, "style") => index.styles.extend(keyed(Scope::Common, e)),
                    (Ns::Style, "default-style") => {
                        if let Some(family) = e.attr_in(Ns::Style, "family").and_then(Family::of) {
                            index.defaults.insert(family, e);
                        }
                    }
                    (Ns::Draw, "gradient") => {
                        index.named.extend(name(Named::Gradient, Ns::Draw, e));
                    }
                    (Ns::Draw, "hatch") => index.named.extend(name(Named::Hatch, Ns::Draw, e)),
                    _ => {}
                }
            }
            for e in styles_of(styles, "master-styles") {
                if e.is(Ns::Style, "master-page") {
                    index.named.extend(name(Named::Master, Ns::Style, e));
                }
            }
        }
        index
    }

    /// The style `name` of `family`, as `doc` sees it: its own automatic
    /// styles first, then the common styles.
    fn style(&self, doc: Doc, family: Family, name: &str) -> Option<&'a Element> {
        self.styles
            .get(&(Scope::automatic(doc), family, name))
            .or_else(|| self.styles.get(&(Scope::Common, family, name)))
            .copied()
    }

    /// The level of the list style `name` that an item inside `depth` other
    /// lists takes, as `doc` sees the style.
    pub(super) fn list_level(&self, doc: Doc, name: &str, depth: u8) -> Option<&'a Element> {
        let list = self
            .lists
            .get(&(Scope::automatic(doc), name))
            .or_else(|| self.lists.get(&(Scope::Common, name)))?;
        // The file counts a level from one.
        let level = (u16::from(depth) + 1).to_string();
        list.elements()
            .find(|e| e.attr_in(Ns::Text, "level") == Some(level.as_str()))
    }

    /// The value of `prop` that `layer` sets, through its parent styles.
    pub(super) fn in_chain(&self, layer: Layer<'_>, prop: Prop) -> Option<&'a str> {
        std::iter::successors(self.style(layer.doc, layer.family, layer.name), |style| {
            style
                .attr_in(Ns::Style, "parent-style-name")
                .and_then(|parent| self.style(layer.doc, layer.family, parent))
        })
        // A chain that loops stops after 32 styles, far past any real chain.
        .take(32)
        .find_map(|style| {
            style
                .child(Ns::Style, prop.group.element())
                .and_then(|g| g.attr_in(prop.ns, prop.name))
        })
    }

    /// The value of `prop` the first of `layers` sets, or the default style
    /// of the family of the last layer, or the graphic default.
    pub(super) fn first(&self, layers: &[Layer<'_>], prop: Prop) -> Option<&'a str> {
        layers
            .iter()
            .find_map(|layer| self.in_chain(*layer, prop))
            .or_else(|| {
                let family = layers.last().map_or(Family::Graphic, |l| l.family);
                [family, Family::Graphic]
                    .iter()
                    .filter_map(|f| self.defaults.get(f))
                    .find_map(|d| {
                        d.child(Ns::Style, prop.group.element())?
                            .attr_in(prop.ns, prop.name)
                    })
            })
    }

    /// The thing of the kind `kind` the file names `name`.
    pub(super) fn lookup(&self, kind: Named, name: &str) -> Option<&'a Element> {
        self.named.get(&(kind, name)).copied()
    }

    /// The master page `page` names.
    pub(super) fn master(&self, page: &Element) -> Option<&'a Element> {
        self.lookup(Named::Master, page.attr_in(Ns::Draw, "master-page-name")?)
    }

    /// The slide size the page layout of the master of `page` declares,
    /// held to the bounds a presentation accepts.
    pub(super) fn slide_size(&self, page: &Element) -> SlideSize {
        let props = self
            .master(page)
            .and_then(|m| m.attr_in(Ns::Style, "page-layout-name"))
            .and_then(|name| self.lookup(Named::Layout, name))
            .and_then(|layout| layout.child(Ns::Style, "page-layout-properties"));
        let edge = |name: &str| props?.attr_in(Ns::Fo, name).and_then(length);
        match (edge("page-width"), edge("page-height")) {
            (Some(width), Some(height)) => SlideSize {
                width: width.clamp(SlideSize::MIN_EDGE, SlideSize::MAX_EDGE),
                height: height.clamp(SlideSize::MIN_EDGE, SlideSize::MAX_EDGE),
            },
            _ => SlideSize::WIDESCREEN,
        }
    }

    /// The face a font face declaration names, without its quotes.
    pub(super) fn face(&self, layers: &[Layer<'_>]) -> Option<String> {
        let declared = self
            .first(layers, Prop::new(Props::Text, Ns::Style, "font-name"))
            .and_then(|name| self.lookup(Named::Font, name))
            .and_then(|decl| decl.attr_in(Ns::Svg, "font-family"));
        declared
            .or_else(|| self.first(layers, Prop::new(Props::Text, Ns::Fo, "font-family")))
            .map(|f| f.trim().trim_matches(['\'', '"']).to_owned())
            .filter(|f| !f.is_empty())
    }
}
