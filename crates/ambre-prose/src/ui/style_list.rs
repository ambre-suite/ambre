// ambre-prose/src/ui/style_list.rs
// ============================================================================
// The rows of the style list and of the Styles section of the context panel
// (`features/ambre-spec-prose-style-management.md section 4`). Pure, so the
// host tier reads it.
//
// The list offers the built-ins in the order of `PROSE-UI-294`. The
// paragraph styles of the document follow by name, then its character
// styles by name (`PROSE-STYLE-013`). Two live styles of one name both show: the one
// of greater id takes a number after its name (`PROSE-STYLE-011`).
// ============================================================================

use crate::logic::document::sheet::StyleKind;
use crate::message::{ParagraphKind, StyleChoice, StyleId};

/// What a row of the style list applies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StyleTarget {
    /// A built-in, as the paragraph kind it sets.
    Kind(ParagraphKind),
    /// A live style of the document.
    Named(StyleId),
}

/// One row of the style list. A user may have typed the label, so `Debug`
/// prints its length alone.
#[derive(Clone, PartialEq, Eq)]
pub struct StyleRow {
    /// What the row applies.
    pub target: StyleTarget,
    /// The name the row shows.
    pub label: String,
    /// Whether the style formats a paragraph or a run.
    pub kind: StyleKind,
}

impl std::fmt::Debug for StyleRow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StyleRow")
            .field("target", &self.target)
            .field("label_len", &self.label.len())
            .field("kind", &self.kind)
            .finish()
    }
}

impl StyleRow {
    /// The words a screen reader says for the row: its name and its kind
    /// (`PROSE-STYLE-014`).
    #[must_use]
    pub fn spoken(&self) -> String {
        let kind = match self.kind {
            StyleKind::Paragraph => {
                ambre_commands::tr!("paragraph style", "style de paragraphe")
            }
            StyleKind::Character => {
                ambre_commands::tr!("character style", "style de caract\u{e8}re")
            }
        };
        format!("{}, {kind}", self.label)
    }

    /// The id of the stored style the row names, `None` for a built-in.
    #[must_use]
    pub fn style(&self) -> Option<&StyleId> {
        match &self.target {
            StyleTarget::Named(id) => Some(id),
            StyleTarget::Kind(_) => None,
        }
    }
}

/// The look the row of `row` draws its name in (`PROSE-STYLE-012`). It is
/// the look of the stored style the row names, else of the built-in of its
/// kind.
#[must_use]
pub fn row_look<'a>(
    row: &StyleRow,
    looks: &'a [crate::message::StyleLook],
) -> Option<&'a crate::message::StyleLook> {
    let id = match &row.target {
        StyleTarget::Named(id) => id.clone(),
        StyleTarget::Kind(kind) => StyleId::new(built_in_of(*kind)?.name().to_owned()),
    };
    looks.iter().find(|look| look.style == id)
}

/// The built-in a paragraph kind reads as, or `None` for a list item.
fn built_in_of(
    kind: crate::message::ParagraphKind,
) -> Option<crate::logic::document::BuiltInStyle> {
    use crate::logic::document::BuiltInStyle;
    use crate::message::ParagraphKind;
    match kind {
        ParagraphKind::Body => Some(BuiltInStyle::Body),
        ParagraphKind::Heading(level) => Some(BuiltInStyle::Heading(level)),
        ParagraphKind::Quote => Some(BuiltInStyle::Quote),
        ParagraphKind::List(_) => None,
    }
}

/// The style a style command of the panel acts on: the stored style the
/// selection names, else the built-in its kind reads as. `None` for a mixed
/// reading or a list item.
#[must_use]
pub fn style_of_reading(values: &crate::message::SelectionValues) -> Option<StyleId> {
    use ambre_commands::Reading::Uniform;
    match (&values.named, values.kind) {
        (Uniform(Some(id)), _) => Some(id.clone()),
        (Uniform(None), Uniform(Some(kind))) => {
            built_in_of(kind).map(|style| StyleId::new(style.name().to_owned()))
        }
        _ => None,
    }
}

/// The name a person reads for style `id`: the label of a built-in, else
/// the name of the document style, else the id.
#[must_use]
pub fn style_label(styles: &[StyleChoice], id: &StyleId) -> String {
    if let Some(built_in) = crate::logic::document::BuiltInStyle::of(id) {
        let label = crate::ui::panel::KINDS
            .iter()
            .find(|(kind, _)| built_in_of(*kind) == Some(built_in))
            .map(|(_, label)| ambre_commands::shown(label));
        return label.unwrap_or(built_in.name()).to_owned();
    }
    styles.iter().find(|style| style.id == *id).map_or_else(
        || id.as_str().to_owned(),
        |style| style.name.as_str().to_owned(),
    )
}

/// The words of the notice of a deletion: the style, then the count of
/// paragraphs it restyles (`PROSE-STYLE-066`). Its Undo is a button of the
/// notice.
#[must_use]
pub fn deleted_notice(gone: &crate::message::StyleGone) -> String {
    use ambre_commands::tr;
    let name = match (
        &gone.name,
        crate::logic::document::BuiltInStyle::of(&gone.style),
    ) {
        (Some(name), None) => name.as_str().to_owned(),
        _ => style_label(&[], &gone.style),
    };
    let head = format!(
        "{} \u{201c}{name}\u{201d} {}.",
        tr!("Style", "Style"),
        tr!("deleted", "supprim\u{e9}")
    );
    let count = gone.restyled.get();
    let tail = match count {
        0 => tr!(
            "No paragraph used it.",
            "Aucun paragraphe ne l\u{2019}utilisait."
        )
        .to_owned(),
        1 => tr!(
            "1 paragraph now takes its parent style.",
            "1 paragraphe prend d\u{e9}sormais le style parent."
        )
        .to_owned(),
        _ => format!(
            "{count} {}",
            tr!(
                "paragraphs now take its parent style.",
                "paragraphes prennent d\u{e9}sormais le style parent."
            )
        ),
    };
    format!("{head} {tail}")
}

/// The rows of the style list: the built-ins, then the live styles of the
/// document (`PROSE-STYLE-013`).
#[must_use]
pub fn style_rows(styles: &[StyleChoice]) -> Vec<StyleRow> {
    crate::ui::panel::KINDS
        .iter()
        .map(|(kind, label)| StyleRow {
            target: StyleTarget::Kind(*kind),
            label: ambre_commands::shown(label).to_owned(),
            kind: StyleKind::Paragraph,
        })
        .chain(document_rows(styles))
        .collect()
}

/// The rows of the live styles of the document alone, as the Styles section
/// shows them (`PROSE-STYLE-016`). The paragraph styles come by name, then
/// the character styles by name.
#[must_use]
pub fn document_rows(styles: &[StyleChoice]) -> Vec<StyleRow> {
    let mut sorted: Vec<&StyleChoice> = styles.iter().collect();
    sorted.sort_by(|a, b| {
        a.kind
            .cmp(&b.kind)
            .then_with(|| folded(a).cmp(&folded(b)))
            .then_with(|| a.id.cmp(&b.id))
    });
    let mut rows: Vec<StyleRow> = Vec::with_capacity(sorted.len());
    let mut seen: Vec<(StyleKind, String, u32)> = Vec::new();
    for style in sorted {
        let name = style.name.as_str().to_owned();
        let key = folded(style);
        // The sort puts the least id of a name first: it keeps the bare
        // name, and each later one takes the next number.
        let label = match seen
            .iter_mut()
            .find(|(kind, folded, _)| *kind == style.kind && *folded == key)
        {
            Some((_, _, count)) => {
                *count += 1;
                format!("{name} {count}")
            }
            None => {
                seen.push((style.kind, key, 1));
                name
            }
        };
        rows.push(StyleRow {
            target: StyleTarget::Named(style.id.clone()),
            label,
            kind: style.kind,
        });
    }
    rows
}

/// The live styles of the document, one row each, with nothing in focus
/// (`PROSE-STYLE-016`). It follows the default styles.
pub const STYLES: ambre_core::StaticKey<ambre_core::PanelSections> =
    ambre_core::StaticKey::new("prose.styles");
/// The General group of the edit view: the name, the parent, the next
/// style (`features/ambre-spec-prose-style-management.md section 4`).
pub const GENERAL: ambre_core::StaticKey<ambre_core::PanelSections> =
    ambre_core::StaticKey::new("prose.style.general");
/// The name field of a new style or of a rename.
pub const STYLE_NAME: ambre_core::StaticKey<ambre_core::Properties> =
    ambre_core::StaticKey::new("prose.style.name");
/// The style a style is based on, in the edit view.
pub const STYLE_PARENT: ambre_core::StaticKey<ambre_core::Properties> =
    ambre_core::StaticKey::new("prose.style.parent");
/// The style of the paragraph a split at the end opens, in the edit view.
pub const STYLE_NEXT: ambre_core::StaticKey<ambre_core::Properties> =
    ambre_core::StaticKey::new("prose.style.next");
/// Whether a new style formats a paragraph or a run.
pub const STYLE_KIND: ambre_core::StaticKey<ambre_core::Properties> =
    ambre_core::StaticKey::new("prose.style.kind");

/// The properties the style controls edit, described once.
pub const STYLE_PROPERTIES: [ambre_commands::Property; 4] = [
    ambre_commands::Property {
        id: STYLE_PARENT,
        title: ambre_commands::TitleWords {
            en: "Based on",
            fr: "Bas\u{e9} sur",
        },
        icon: None,
    },
    ambre_commands::Property {
        id: STYLE_NEXT,
        title: ambre_commands::TitleWords {
            en: "Next style",
            fr: "Style suivant",
        },
        icon: None,
    },
    ambre_commands::Property {
        id: STYLE_NAME,
        title: ambre_commands::TitleWords {
            en: "Style name",
            fr: "Nom du style",
        },
        icon: None,
    },
    ambre_commands::Property {
        id: STYLE_KIND,
        title: ambre_commands::TitleWords {
            en: "Style kind",
            fr: "Type de style",
        },
        icon: None,
    },
];

/// What the style controls of the panel show beside their list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum StylePanel {
    /// The list and its actions alone.
    #[default]
    Closed,
    /// The name field of a new style, with the kind it takes.
    New(StyleKind),
    /// The name field of a rename of a style (`PROSE-STYLE-062`).
    Rename(StyleId),
    /// The edit view of a style, in place of the sections of the panel.
    Edit(StyleId),
}

/// The edit of a style a write of a control of the text or paragraph
/// section makes, when the edit view shows those controls. An empty value
/// takes the field back to the parent. `None` for a write the edit view
/// does not offer.
#[must_use]
pub fn style_edit_of(value: crate::ui::panel::TextValue) -> Option<crate::message::StyleEdit> {
    use crate::logic::document::mark::{self, MarkRoot};
    use crate::message::StyleEdit;
    use crate::ui::panel::TextValue;
    let set = |root: MarkRoot, raw: Option<String>| match raw {
        Some(raw) => Some(StyleEdit::SetMark {
            key: root.key(),
            value: Some(mark::validate_value(&root.key(), Some(&raw)).ok()?),
        }),
        None => Some(StyleEdit::ResetMark(root.key())),
    };
    match value {
        TextValue::Font(family) => set(MarkRoot::FontFamily, family.map(|f| f.label().to_owned())),
        TextValue::Size(size) => set(MarkRoot::FontSize, size.map(mark::canonical_number)),
        TextValue::Colour(rgb) => set(MarkRoot::Ink, rgb.map(mark::canonical_color)),
        TextValue::Highlight(rgb) => set(MarkRoot::Highlight, rgb.map(mark::canonical_color)),
        TextValue::Paragraph(style) => Some(StyleEdit::SetParagraph(style)),
        TextValue::List(style, _) => Some(StyleEdit::SetNumbering(Some(style))),
        _ => None,
    }
}

/// The edit an on-or-off mark control makes in the edit view. A mark the
/// style shows on goes back to the parent, and any other is set.
#[must_use]
pub fn mark_toggle_of(
    root: crate::logic::document::mark::MarkRoot,
    shown: crate::message::TriState,
) -> crate::message::StyleEdit {
    if shown == crate::message::TriState::On {
        crate::message::StyleEdit::ResetMark(root.key())
    } else {
        crate::message::StyleEdit::SetMark {
            key: root.key(),
            value: None,
        }
    }
}

/// The kind a new style takes first: a character style for a range inside
/// one paragraph, a paragraph style otherwise. The toggle beside the name
/// changes it.
#[must_use]
pub fn inferred_kind(selection: Option<crate::ui::panel::PickedSelection>) -> StyleKind {
    match selection {
        Some(picked) if picked.anchor.0 == picked.focus.0 && picked.anchor.1 != picked.focus.1 => {
            StyleKind::Character
        }
        _ => StyleKind::Paragraph,
    }
}

/// The name of a style with no case and no space at either end, as the name
/// check compares it.
/// Why the name field refuses `name` before it sends it. It refuses as the
/// Logic thread does: an empty name, or the name of another live style
/// (`PROSE-STYLE-049`). `except` is the style a rename names.
#[must_use]
pub fn name_refusal(
    styles: &[StyleChoice],
    name: &ambre_core::Opaque<crate::logic::document::sheet::StyleNames>,
    except: Option<&StyleId>,
) -> Option<crate::message::StyleRefusal> {
    let name = name.as_str().trim();
    if name.is_empty() {
        return Some(crate::message::StyleRefusal::EmptyName);
    }
    styles
        .iter()
        .any(|style| {
            Some(&style.id) != except && style.name.as_str().trim().eq_ignore_ascii_case(name)
        })
        .then_some(crate::message::StyleRefusal::NameTaken)
}

/// The words the name field shows under it for a refusal.
#[must_use]
pub fn refusal_words(refusal: crate::message::StyleRefusal) -> &'static str {
    use crate::message::StyleRefusal;
    match refusal {
        StyleRefusal::EmptyName => {
            ambre_commands::tr!("A style needs a name.", "Un style a besoin d'un nom.")
        }
        StyleRefusal::NameTaken => ambre_commands::tr!(
            "Another style has this name.",
            "Un autre style porte ce nom."
        ),
        _ => ambre_commands::tr!(
            "This style cannot take this name.",
            "Ce style ne peut pas prendre ce nom."
        ),
    }
}

fn folded(style: &StyleChoice) -> String {
    style.name.as_str().trim().to_lowercase()
}

/// The unit tests of the `style_list` module.
#[cfg(test)]
#[path = "style_list_tests.rs"]
mod tests;
