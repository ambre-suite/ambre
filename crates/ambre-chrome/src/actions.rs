// ambre-chrome/src/actions.rs
// ============================================================================
// The button system of the context panel (`ambre-spec-shell.md` section 2,
// the button system).
//
//   ActionButton: one command of a section. A text action is the icon button
//                 of the panel with a label: the same box, border, radius,
//                 ground, height and states (`CHROME-405`). It shows the
//                 16 px icon of its command, then its label (`CHROME-406`).
//                 A lone action whose icon is universal shows the icon alone
//                 (`CHROME-402`).
//   ActionFlow:   the buttons of a section, in a flow that wraps, left-aligned,
//                 6 px apart in both directions (`CHROME-408`).
//   ActionGroup:  a flow under a caption that names its object once
//                 (`CHROME-404`), as the Row and Column groups of Trame.
//
//   JoinedGroup:  icon buttons drawn as one segmented control. They touch,
//                 and two neighbours share one border (`CHROME-462`,
//                 `CHROME-463`).
//
// The button is an `IconButton`. The face, the tooltip and the states take one
// code path, so a text action cannot drift from an icon (`CHROME-405`). The
// tooltip names the command and its chord; the face never shows the chord
// (`CHROME-409`). The icon comes from the resolver of the application, the one
// map that the context bar and the context menu read too (`CHROME-411`).
//
// The three applications share this module. Its public API is stable: the
// Trame and Toile panels build on it.
// ============================================================================

use ambre_commands::{Command, CommandTitle, Locale, TitleWords};
use ambre_core::{Availability, Commands, CssClasses, StaticKey, Validated};
use leptos::prelude::*;

/// The one map of an application from a command to its icon asset. The
/// context panel, the context bar and the context menu read the same map, so
/// a command shows one icon in the three (`CHROME-411`).
pub type IconOf = fn(&Command) -> Option<icondata::Icon>;

/// What the face of an [`ActionButton`] shows (`ambre-spec-shell.md`
/// section 2, the form of a control).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActionFace {
    /// The icon of the command, then its label. Actions that differ by a
    /// direction or an object alone take it (`CHROME-401`). So does a lone
    /// action whose icon is not universal (`CHROME-402`).
    #[default]
    Text,
    /// The icon alone, its name in the tooltip. A lone action takes it when
    /// its icon is universal, such as the trash of Delete (`CHROME-402`).
    Icon,
}

impl ActionFace {
    /// The classes of a button of this face, which the stylesheet and the
    /// tests read. Each one starts with [`ACTION_CLASS`].
    pub const fn classes(self) -> StaticKey<CssClasses> {
        match self {
            Self::Text => StaticKey::new("ambre-action ambre-action-text"),
            Self::Icon => StaticKey::new("ambre-action ambre-action-icon"),
        }
    }
}

/// The classes of a text action whose command has no icon in the map.
const BARE_CLASSES: StaticKey<CssClasses> =
    StaticKey::new("ambre-action ambre-action-text ambre-action-bare");

/// The class every action button carries, which the stylesheet and the tests
/// read.
pub const ACTION_CLASS: StaticKey<CssClasses> = StaticKey::new("ambre-action");

/// The class of the flow that holds the action buttons of a section.
pub const ACTION_FLOW_CLASS: StaticKey<CssClasses> = StaticKey::new("ambre-actions");

/// The class of a [`JoinedGroup`], which the stylesheet and the tests read.
pub const JOINED_CLASS: StaticKey<CssClasses> = StaticKey::new("ambre-joined");

/// The words the face of an action shows: the label the caller names, or the
/// title of the command. The tooltip always names the command itself.
fn face_words(
    command: &Command,
    label: Option<TitleWords>,
    locale: &Locale,
) -> Validated<CommandTitle> {
    label.unwrap_or(command.title).pick(locale)
}

/// One action of a section of the context panel: a button that runs
/// `command`.
///
/// `icon_of` is the icon map of the application (`CHROME-411`). `face`
/// picks a text action or an icon alone (`CHROME-401`, `CHROME-402`).
/// `label` replaces the title on the face when a caption above the flow
/// names the object (`CHROME-404`): `Above` under the caption `Row`. The
/// tooltip and the accessible name keep the title of the command, and the
/// tooltip names the chord (`CHROME-221`, `CHROME-409`).
///
/// A command with no icon in the map shows its label alone, whatever `face`
/// asks. A button with its words is usable, and an empty box is not.
///
/// `pressed` makes the button a toggle. It shows the state of its command on
/// the selection, as a mark of a text bar does.
#[component]
pub fn ActionButton(
    command: &'static Command,
    icon_of: IconOf,
    on_command: Callback<StaticKey<Commands>>,
    #[prop(optional)] face: ActionFace,
    #[prop(optional_no_strip)] label: Option<TitleWords>,
    #[prop(optional, into)] availability: Option<Signal<Availability>>,
    #[prop(optional_no_strip)] pressed: Option<Signal<crate::Pressed>>,
) -> impl IntoView {
    let id = command.id;
    let tip = crate::CommandTip::of(command);
    let icon = icon_of(command);
    let (face, classes) = match icon {
        Some(_) => (face, face.classes()),
        None => (ActionFace::Text, BARE_CLASSES),
    };
    let words = (face == ActionFace::Text).then(|| face_words(command, label, &crate::language()));
    let glyph = icon.unwrap_or(icondata::LuCircleDot);
    let availability = availability.unwrap_or_else(|| Signal::stored(Availability::Enabled));
    view! {
        <crate::IconButton
            icon=glyph
            tip=Signal::stored(tip)
            availability=availability
            pressed=pressed
            on_press=Callback::new(move |()| on_command.run(id))
            class=classes.as_str()
        >
            {words.map(|w| view! { <span class="ambre-action-label">{w.into_string()}</span> })}
        </crate::IconButton>
    }
    .into_any()
}

/// The action buttons of one section, in a flow that wraps, left-aligned,
/// 6 px apart in both directions (`CHROME-408`). The flow spans both columns
/// of the section, so a row of actions never sits under a label.
#[component]
pub fn ActionFlow(children: Children) -> impl IntoView {
    view! { <div class=ACTION_FLOW_CLASS.as_str()>{children()}</div> }.into_any()
}

/// A flow of actions under a caption that names their object once
/// (`CHROME-404`). A row that names one object on each button would not fit
/// one line in the longest locale (`CHROME-403`), so the object moves here.
#[component]
pub fn ActionGroup(caption: TitleWords, children: Children) -> impl IntoView {
    let caption = caption.pick(&crate::language()).into_string();
    view! {
        <div class="ambre-action-group">
            <span class="ambre-action-caption">{caption}</span>
            <div class=ACTION_FLOW_CLASS.as_str()>{children()}</div>
        </div>
    }
    .into_any()
}

/// Icon buttons drawn as one segmented control (`CHROME-462`, `CHROME-463`): the buttons
/// touch, two neighbours share one border, and the outer corners alone are
/// round. `label` names the group for a screen reader, as the mockup's
/// `Order` and `Number format` groups do. Each child keeps its own tooltip,
/// states and command.
#[component]
pub fn JoinedGroup(#[prop(into)] label: String, children: Children) -> impl IntoView {
    view! {
        <div class=JOINED_CLASS.as_str() role="group" aria-label=label>
            {children()}
        </div>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambre_commands::{Home, KeyBinding, KeyChar};
    use ambre_core::Categories;

    static DELETE_ROW: Command = Command {
        id: StaticKey::<Commands>::new("t.row.delete"),
        title: TitleWords {
            en: "Delete row",
            fr: "Supprimer la ligne",
        },
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::primary(KeyChar::D)],
        category: StaticKey::<Categories>::new("edit"),
        home: Home::ContextPanel,
        description: None,
    };

    #[test]
    fn the_face_shows_the_caption_label_and_the_title_otherwise() {
        assert_eq!(
            face_words(&DELETE_ROW, None, &Locale::En).as_str(),
            "Delete row"
        );
        assert_eq!(
            face_words(&DELETE_ROW, None, &Locale::Fr).as_str(),
            "Supprimer la ligne"
        );
        let above = TitleWords {
            en: "Above",
            fr: "Au-dessus",
        };
        assert_eq!(
            face_words(&DELETE_ROW, Some(above), &Locale::En).as_str(),
            "Above"
        );
    }

    #[test]
    fn each_face_has_its_own_class_under_the_action_class() {
        assert_ne!(ActionFace::Text.classes(), ActionFace::Icon.classes());
        for classes in [
            ActionFace::Text.classes(),
            ActionFace::Icon.classes(),
            BARE_CLASSES,
        ] {
            assert!(
                classes
                    .as_str()
                    .split(' ')
                    .any(|c| c == ACTION_CLASS.as_str())
            );
        }
        assert_eq!(ActionFace::default(), ActionFace::Text);
    }
}
