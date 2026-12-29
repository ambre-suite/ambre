//! What the page of a document offers a user who may only read it
//! (`ambre-spec-shell.md` section 2, the page of a reader).
//!
//! The shell provides one [`PageAccess`]. A list of commands keeps what it
//! offers, and a surface that writes a value stands in a [`WriterOnly`].

use ambre_commands::TitleWords;
use ambre_core::{Commands, StaticKey};
use leptos::prelude::*;

use crate::{PanelContent, PanelSection};

ambre_core::define_flag! {
    /// Whether the user can write the document in view.
    pub enum Writing {
        /// They can only read it.
        ReadOnly,
        /// They can write it.
        Allowed,
    }

    /// Why a page reads only.
    pub enum WhyReads {
        /// The role of the user allows no more.
        Role,
        /// The edits of the user no longer leave, and a reload sends them.
        Unsent,
    }
}

/// What the page of a document lets its user do.
#[derive(Clone, Copy, Default)]
pub struct PageAccess {
    /// `None` on a page that binds no document: it hides nothing.
    writing: Option<RwSignal<Writing>>,
    why: Option<RwSignal<WhyReads>>,
    reads: &'static [StaticKey<Commands>],
    off: Option<WhyOff>,
    current: Option<IsCurrent>,
}

/// Why a command cannot run where the caret or the selection is, and `None`
/// for one that runs.
pub type WhyOff = Callback<StaticKey<Commands>, Option<TitleWords>>;

/// Whether a command gives a choice the document already holds, and `None`
/// for a command that gives no choice.
pub type IsCurrent = Callback<StaticKey<Commands>, Option<crate::menu::Checked>>;

impl PageAccess {
    /// The access of a page whose application names in `reads` its commands
    /// that change no document. The user can write until a role says no.
    #[must_use]
    pub fn new(reads: &'static [StaticKey<Commands>]) -> Self {
        Self {
            writing: Some(RwSignal::new(Writing::Allowed)),
            why: Some(RwSignal::new(WhyReads::Role)),
            reads,
            off: None,
            current: None,
        }
    }

    /// The same page, whose application says in `off` why a command cannot
    /// run now (`CHROME-727`).
    #[must_use]
    pub fn with_off(self, off: WhyOff) -> Self {
        Self {
            off: Some(off),
            ..self
        }
    }

    /// Why the command `id` cannot run now, and `None` for one that runs. It
    /// tracks what the answer reads. The bars, the panel, the menus and the
    /// palette ask here, so they agree.
    #[must_use]
    pub fn why_off(self, id: StaticKey<Commands>) -> Option<TitleWords> {
        self.off.and_then(|off| off.run(id))
    }

    /// The same page, whose application says in `current` which commands give
    /// a choice the document already holds (`CHROME-733`).
    #[must_use]
    pub fn with_current(self, current: IsCurrent) -> Self {
        Self {
            current: Some(current),
            ..self
        }
    }

    /// Whether the command `id` gives a choice the document already holds, and
    /// `None` for one that gives no choice. It tracks what the answer reads.
    #[must_use]
    pub fn current(self, id: StaticKey<Commands>) -> Option<crate::menu::Checked> {
        self.current.and_then(|current| current.run(id))
    }

    /// The access of the page that holds the current component.
    #[must_use]
    pub fn here() -> Self {
        use_context().unwrap_or_default()
    }

    /// Take what the role of the user allows now.
    pub fn set(self, writing: Writing) {
        if let Some(held) = self.writing
            && held.get_untracked() != writing
        {
            held.set(writing);
        }
    }

    /// Take why the page reads only now, which its panel says.
    pub fn set_why(self, why: WhyReads) {
        if let Some(held) = self.why {
            held.set(why);
        }
    }

    /// Whether the user can write. It tracks the role.
    #[must_use]
    pub fn writing(self) -> Writing {
        self.writing.map_or(Writing::Allowed, |held| held.get())
    }

    /// Whether the page offers the command `id` now. It tracks the role. A
    /// command its application does not list counts as one that writes. So a
    /// new command stays hidden from a reader until its list names it
    /// (`CHROME-701`).
    #[must_use]
    pub fn offers(self, id: StaticKey<Commands>) -> bool {
        self.writing() == Writing::Allowed || self.reads.contains(&id)
    }

    /// The context panel of the page: `written` for a user who can write.
    /// A reader gets the sections `read` holds, then the words that name
    /// their access (`CHROME-698`).
    #[must_use]
    pub fn panel(self, written: PanelContent, read: Signal<Vec<PanelSection>>) -> PanelContent {
        let or = move |own: Signal<String>, words: fn() -> &'static str| {
            Signal::derive(move || match self.writing() {
                Writing::Allowed => own.get(),
                Writing::ReadOnly => words().to_owned(),
            })
        };
        PanelContent {
            title: or(written.title, || ambre_commands::tr!("Document")),
            subtitle: or(written.subtitle, || ambre_commands::tr!("read only")),
            sections: Signal::derive(move || {
                if self.writing() == Writing::Allowed {
                    return written.sections.get();
                }
                let mut sections = read.get();
                sections.push(PanelSection::new(
                    ACCESS,
                    ambre_commands::tr!("Your access"),
                    icondata::LuEye,
                    move || {
                        let words = move || match self.why.map(|held| held.get()) {
                            Some(WhyReads::Unsent) => ambre_commands::tr!(
                                "Your last changes are not sent. Reload the page to send them and to go on."
                            ),
                            Some(WhyReads::Role) | None => ambre_commands::tr!(
                                "You can read this document. Ask its owner to change it."
                            ),
                        };
                        view! { <p class="ambre-read-only">{words}</p> }.into_any()
                    },
                ));
                sections
            }),
            aside: written.aside,
        }
    }
}

/// The section that names the access of a reader.
const ACCESS: StaticKey<ambre_core::PanelSections> = StaticKey::new("access");

/// Content the page of a reader does not draw (`CHROME-696`).
#[component]
pub fn WriterOnly(children: ChildrenFn) -> impl IntoView {
    let access = PageAccess::here();
    view! {
        <crate::Show when=move || access.writing() == Writing::Allowed>{children()}</crate::Show>
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "access_tests.rs"]
mod tests;
