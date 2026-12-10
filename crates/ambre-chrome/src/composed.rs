//! A name composed for display: the placeholder of an unnamed document
//! (`CHROME-079`), or a name joined to the kind label (`CHROME-043`).
//!
//! Such a name MUST NOT be stored (`CHROME-080`). So it is a type of its own
//! that converts to no `String`.

use leptos::prelude::IntoView;

/// What an unnamed document shows. No creatable kind's word, so the
/// placeholder never reads as the kind (`CHROME-079`).
const UNTITLED: ambre_commands::TitleWords = ambre_commands::words!("Untitled", "Sans titre");

/// The tab of a page with no document open.
const BRAND: &str = "Ambre";

/// A name composed for display alone (`CHROME-080`).
///
/// It has no `Debug`, no `Display`, no `AsRef<str>` and no `Into<String>`,
/// and this crate takes no `serde`. So a rename, a store or a log line built
/// from one does not compile. Its text leaves through three sinks: the tab
/// title, a view and an accessible name. Each block below fails on the conversion alone, since this one
/// builds the same name:
///
/// ```
/// let name = ambre_chrome::ComposedName::or_placeholder(None);
/// let shown = name.clone() == name;
/// ```
///
/// ```compile_fail
/// let name = ambre_chrome::ComposedName::or_placeholder(None);
/// let stored: String = name.into();
/// ```
///
/// ```compile_fail
/// let name = ambre_chrome::ComposedName::or_placeholder(None);
/// let stored = name.to_string();
/// ```
///
/// ```compile_fail
/// let name = ambre_chrome::ComposedName::or_placeholder(None);
/// let logged = format!("{name:?}");
/// ```
///
/// ```compile_fail
/// let name = ambre_chrome::ComposedName::or_placeholder(None);
/// let read: &str = name.as_ref();
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct ComposedName(String);

impl ComposedName {
    /// A document's name, or the placeholder when it has none or only blanks.
    pub fn or_placeholder(name: Option<&ambre_core::Validated<ambre_core::Name>>) -> Self {
        match name.map(|n| n.as_str().trim()) {
            Some(n) if !n.is_empty() => Self(n.to_owned()),
            _ => Self(ambre_commands::shown(&UNTITLED).to_owned()),
        }
    }

    /// The browser tab's title. A tab carries no kind icon, so the name is
    /// joined to the generic label of its kind (`CHROME-043`). `None` is a
    /// page with no document open.
    pub fn tab_title(
        doc: Option<(
            ambre_core::DocType,
            Option<&ambre_core::Validated<ambre_core::Name>>,
        )>,
    ) -> Self {
        match doc {
            Some((kind, name)) => {
                let Self(name) = Self::or_placeholder(name);
                Self(format!("{name} - {}", kind.generic_label()))
            }
            None => Self(BRAND.to_owned()),
        }
    }

    /// Set the browser tab's title to this name.
    pub fn set_as_title(&self, document: &web_sys::Document) {
        document.set_title(&self.0);
    }

    /// The name as a text node of a view.
    pub fn into_view(self) -> impl IntoView {
        self.0
    }

    /// The name, then `details`, as the accessible name of the control that
    /// shows it: a row of the home reads its whole row (`CHROME-515`). The text
    /// leaves as the value of an attribute, a sink like a view.
    pub fn accessible_name(self, details: &str) -> impl leptos::attr::AttributeValue + use<> {
        format!("{}, {details}", self.0)
    }

    /// The placeholder alone, as the hint of an empty name field. A hint is
    /// never the value of the field, so a rename never stores it
    /// (`CHROME-080`, `CHROME-263`).
    pub fn untitled_hint() -> &'static str {
        ambre_commands::shown(&UNTITLED)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambre_core::{DocType, Name, Validated};

    fn name(text: &str) -> Validated<Name> {
        Validated::<Name>::parse(text).unwrap()
    }

    /// A tab joins the name to the kind label, and a blank name reads as the
    /// placeholder (`CHROME-043`).
    #[test]
    fn a_tab_title_composes_the_name_with_the_kind_label() {
        let title = |doc| ComposedName::tab_title(doc).0;
        let label = DocType::Trame.generic_label();
        let (budget, blank) = (name("Budget"), name("  "));
        assert_eq!(
            title(Some((DocType::Trame, Some(&budget)))),
            format!("Budget - {label}")
        );
        assert_eq!(
            title(Some((DocType::Trame, Some(&blank)))),
            format!("Untitled - {label}")
        );
        assert_eq!(
            title(Some((DocType::Trame, None))),
            format!("Untitled - {label}")
        );
        assert_eq!(title(None), "Ambre");
    }

    /// A name keeps its text, and only a missing or blank one is the
    /// placeholder.
    #[test]
    fn only_a_missing_or_blank_name_is_the_placeholder() {
        let shown = |name: Option<&Validated<Name>>| ComposedName::or_placeholder(name).0;
        assert_eq!(shown(Some(&name(" Budget "))), "Budget");
        assert_eq!(shown(Some(&name(" "))), ambre_commands::shown(&UNTITLED));
        assert_eq!(shown(None), ambre_commands::shown(&UNTITLED));
    }
}
