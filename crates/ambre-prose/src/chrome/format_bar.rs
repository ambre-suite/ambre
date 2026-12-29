//! The format bar over a selection, the mode chip of the status bar, and
//! the glyph each command of the page declares.

use crate::message::TriState;
use crate::ui::annotate::AnnotationIntent;
use crate::ui::toolbar::state_of;
use ambre_chrome::cell::glyphs;
use ambre_chrome::{FormatBar, FormatControl, Pressed};
use ambre_core::Flag as _;
use ambre_core::index::Pos;
use ambre_core::{Commands, CssClasses, StaticKey};
use leptos::prelude::*;

use super::signals::ProseSignals;

/// The classes of the Go chip: a text action of the context panel, the icon
/// then the label (`CHROME-405`, `CHROME-406`).
const GO_CLASSES: StaticKey<CssClasses> =
    StaticKey::new("ambre-action ambre-action-text ambre-prose-go-action");

/// The Go chip under the cross reference or the contents entry a tap landed
/// on (`PROSE-UI-364`, `PROSE-UI-365`). Its press hands the view one intent:
/// the DOM holds no command channel.
#[component]
pub fn ProseGoChip(signals: ProseSignals) -> impl IntoView {
    move || {
        let origin = signals.canvas_origin.get();
        signals.go_chip.get().map(|chip| {
            let left = format!("{}px", chip.rect.x0.on_page(origin.x).get());
            let top = format!("{}px", chip.rect.y1.on_page(origin.y).get() + 4.0);
            view! {
                <div
                    class="ambre-prose-go"
                    style:position="fixed"
                    style:left=left
                    style:top=top
                    style:z-index="61"
                    role="group"
                >
                    <ambre_chrome::IconButton
                        icon=icondata::LuArrowUpRight
                        label=ambre_commands::tr!("Go to the target")
                        on_press=Callback::new(move |()| {
                            signals.intent.set(Some(AnnotationIntent::Go));
                        })
                        class=GO_CLASSES.as_str()
                    >
                        <span class="ambre-action-label">{ambre_commands::tr!("Go")}</span>
                    </ambre_chrome::IconButton>
                </div>
            }
        })
    }
}

/// The format bar over a non-empty selection
/// (`features/ambre-spec-prose-toolbar.md section 4`), drawn by the shared
/// bar (`CHROME-105`).
///
/// It holds no document state: it renders what the view published, and a
/// control hands its command id back to the view (`PROSE-UI-057`,
/// `PROSE-UI-098`). It publishes its reach into `cover` (`CHROME-171`).
#[component]
pub fn ProseFormatBar(
    signals: ProseSignals,
    cover: RwSignal<ambre_client_core::cover::Cover>,
) -> impl IntoView {
    // The text typed in the field of the bar. It outlives a rebuild of the
    // bar, which each new reading of the selection causes. `None` shows the
    // text the field opens on.
    let draft = RwSignal::new(None::<String>);
    move || {
        // Over a selection of cells, the bar of the cells takes its place
        // (`PROSE-UI-478`).
        if let Some(at) = signals.cell_bar.get() {
            signals.prompt.set(None);
            let at = at.on_page(signals.canvas_origin.get());
            return Some(super::cell_bar::cell_bar(signals, at, cover));
        }
        let bar = signals.toolbar.get();
        let Some(anchor) = bar.anchor else {
            // The selection went: a field it opened goes with it.
            signals.prompt.set(None);
            return None;
        };
        let anchor = anchor.on_page(signals.canvas_origin.get());
        let mut controls: Vec<FormatControl> = crate::ui::commands::BAR_MARKS
            .map(|(id, key)| {
                let pressed = match bar.active.as_ref().map(|m| state_of(m, key)) {
                    Some(TriState::On) => Pressed::On,
                    Some(TriState::Mixed) => Pressed::Mixed,
                    _ => Pressed::Off,
                };
                control(signals, id, pressed)
            })
            .to_vec();
        let linked = bar.active.as_ref().is_some_and(|m| m.link.is_some());
        controls.push(control(
            signals,
            crate::ui::commands::LINK,
            Pressed::from_bool(linked),
        ));
        // On a phone the stylesheet hides the controls of the bar, which
        // the text bar carries, and keeps an open field (`PROSE-UI-339`).
        let field = move || {
            if signals.prompt.with(Option::is_some) {
                "open"
            } else {
                "closed"
            }
        };
        Some(
            view! {
                <div class="ambre-prose-format-bar" data-field=field>
                <FormatBar anchor=anchor controls=controls cover=cover>
                    <span class="ambre-format-sep" aria-hidden="true"></span>
                    {bar_kind_list(signals, bar.active.as_ref().map_or_else(
                        crate::message::SelectionValues::default,
                        |m| m.values.clone(),
                    ))}
                    {bar_comment(signals)}
                    {bar_format_copy(signals, bar.copying)}
                    {bar_prompt(signals, draft, bar.active.as_ref().and_then(|m| m.link.clone()))}
                </FormatBar>
                </div>
            }
            .into_any(),
        )
    }
}

/// The paragraph style list of the bar: body, three headings, quote
/// (`PROSE-UI-262`), then the paragraph styles of the document
/// (`PROSE-UI-397`). A pick reaches the view as one write. The trigger names
/// the style of the selection after the heading glyph, and the list marks it
/// (`PROSE-UI-290`).
fn bar_kind_list(signals: ProseSignals, values: crate::message::SelectionValues) -> impl IntoView {
    use crate::ui::panel::{BAR_KINDS, KIND, TextValue, bar_kind, style_words};
    let words = style_words(&values);
    // The bar names paragraph styles alone: a character style formats a run.
    let styles: Vec<_> = values
        .styles
        .into_iter()
        .filter(|style| style.kind == crate::logic::document::sheet::StyleKind::Paragraph)
        .collect();
    let choices = BAR_KINDS
        .iter()
        .map(|(kind, label)| ambre_chrome::ChoiceView {
            hint: crate::ui::commands::kind_chord(*kind).map(|chord| chord.to_string()),
            ..ambre_chrome::ChoiceView::text(ambre_commands::shown(label))
        })
        .chain(
            styles
                .iter()
                .map(|style| ambre_chrome::ChoiceView::text(style.name.as_str())),
        )
        .collect::<Vec<_>>();
    let named = match &values.named {
        ambre_commands::Reading::Uniform(Some(id)) => Some(id.clone()),
        _ => None,
    };
    let selected = match &named {
        Some(id) => styles
            .iter()
            .position(|style| style.id == *id)
            .map(|at| at + BAR_KINDS.len()),
        None => bar_kind(values.kind)
            .and_then(|marked| BAR_KINDS.iter().position(|(offered, _)| *offered == marked)),
    }
    .map(Pos::<ambre_chrome::ChoiceRow>::from_usize);
    let caption = named
        .and_then(|id| styles.iter().find(|style| style.id == id))
        .map_or_else(
            || ambre_commands::shown(&words).to_owned(),
            |style| style.name.as_str().to_owned(),
        );
    let pick = Callback::new(move |p: Pos<ambre_chrome::ChoiceRow>| {
        let Some(at) = p.to_index() else {
            return;
        };
        if let Some((kind, _)) = BAR_KINDS.get(at) {
            signals.pick_text_write(TextValue::Kind(*kind));
        } else if let Some(style) = at
            .checked_sub(BAR_KINDS.len())
            .and_then(|at| styles.get(at))
        {
            signals.pick_text_write(TextValue::Named(style.id.clone()));
        }
    });
    view! {
        <ambre_chrome::Select
            label=ambre_commands::tr!("Paragraph style")
            choices=choices
            selected=Signal::stored(selected)
            on_pick=pick
            reach=ambre_commands::Reach::Property(KIND)
            caption=Some((icondata::LuHeading, caption))
        />
    }
}

/// The comment of the bar, after the paragraph style list
/// (`PROSE-UI-290`): it opens the comment field under the bar.
fn bar_comment(signals: ProseSignals) -> impl IntoView {
    let command = ambre_commands::find(
        crate::ui::commands::COMMANDS,
        crate::ui::commands::COMMENT_SELECTION,
    );
    command.map(|command| {
        view! {
            <ambre_chrome::CommandButton
                command=command
                icon=icon_of(command)
                on_command=Callback::new(move |id| {
                    let _ = signals.open_prompt(id);
                })
                size=ambre_chrome::ControlSize::Large
                look=ambre_chrome::IconLook::Ghost
            />
        }
    })
}

/// What a control of the format copy shows (`PROSE-UI-535`).
pub(super) fn copy_pressed(copying: crate::ui::format_copy::FormatCopy) -> Pressed {
    Pressed::from_bool(copying != crate::ui::format_copy::FormatCopy::Off)
}

/// The control of the format copy, last in the bar. It reads pressed while
/// the mode is on (`PROSE-UI-535`).
fn bar_format_copy(
    signals: ProseSignals,
    copying: crate::ui::format_copy::FormatCopy,
) -> impl IntoView {
    let command = ambre_commands::find(
        crate::ui::commands::COMMANDS,
        crate::ui::commands::COPY_FORMAT,
    );
    command.map(|command| {
        view! {
            <ambre_chrome::CommandButton
                command=command
                icon=icon_of(command)
                on_command=Callback::new(move |id| signals.format.set(Some(id)))
                size=ambre_chrome::ControlSize::Large
                look=ambre_chrome::IconLook::Ghost
                pressed=Some(Signal::stored(copy_pressed(copying)))
            />
        }
    })
}

/// The field a link press or the comment of the creation bar opened, under
/// the bar. Enter hands
/// its text to the view; Escape closes it. An empty address takes the link
/// off (`PROSE-UI-188`).
fn bar_prompt(
    signals: ProseSignals,
    draft: RwSignal<Option<String>>,
    link: Option<ambre_core::LinkUrl>,
) -> impl IntoView {
    use crate::ui::toolbar::BarPrompt;
    move || {
        let Some(prompt) = signals.prompt.get() else {
            draft.set(None);
            return None;
        };
        let (placeholder, start) = match prompt {
            BarPrompt::Link => (
                ambre_commands::tr!("Paste or type an address"),
                link.as_ref()
                    .map(|l| l.as_str().to_owned())
                    .unwrap_or_default(),
            ),
            BarPrompt::Comment => (ambre_commands::tr!("Write a comment"), String::new()),
        };
        let field = NodeRef::<leptos::html::Input>::new();
        Effect::new(move |_| {
            if let Some(input) = field.get() {
                let _ = input.focus();
            }
        });
        let shown = draft.get_untracked().unwrap_or(start);
        let submit = move |text: String| {
            draft.set(None);
            signals.prompt.set(None);
            match prompt {
                BarPrompt::Link => signals.pick_text_write(crate::ui::panel::TextValue::Link(
                    Some(text)
                        .filter(|t| !t.trim().is_empty())
                        .map(ambre_core::LinkUrl::new),
                )),
                BarPrompt::Comment => signals.intent.set(Some(AnnotationIntent::Comment { text })),
            }
        };
        Some(view! {
            <input
                node_ref=field
                type="text"
                class="ambre-format-prompt"
                aria-label=placeholder
                placeholder=placeholder
                prop:value=shown
                on:input=move |ev| draft.set(Some(event_target_value(&ev)))
                on:keydown=move |ev: web_sys::KeyboardEvent| match ambre_chrome::typed_key(&ev).as_str() {
                    "Enter" => {
                        ev.prevent_default();
                        submit(event_target_value(&ev));
                    }
                    "Escape" => {
                        ev.prevent_default();
                        draft.set(None);
                        signals.prompt.set(None);
                    }
                    _ => {}
                }
            />
        })
    }
}

/// The rows of the zoom menu of the page. Fit to window is always offered
/// (`PROSE-UI-298`). The zoom to the selection follows while text is
/// selected (`CHROME-278`).
#[must_use]
pub fn zoom_foot(signals: ProseSignals) -> Vec<ambre_chrome::ZoomFoot> {
    [
        (
            crate::ui::commands::FIT_WINDOW,
            Signal::stored(ambre_core::Availability::Enabled),
        ),
        (
            crate::ui::commands::ZOOM_TO_SELECTION,
            Signal::derive(move || {
                ambre_core::Availability::from_bool(signals.selection.with(Option::is_some))
            }),
        ),
    ]
    .into_iter()
    .filter_map(|(id, availability)| {
        ambre_commands::find(crate::ui::commands::COMMANDS, id).map(|command| {
            ambre_chrome::ZoomFoot {
                command,
                availability,
            }
        })
    })
    .collect()
}

/// The current mode of the creation bar of the page: the keyboard writes text
/// (`CHROME-287`). The page has no other mode, so the bar marks it always.
/// The launcher asks here, and names no command id of the page (`ARCH-018`).
#[must_use]
pub const fn creation_mode() -> ambre_core::StaticKey<ambre_core::Commands> {
    crate::ui::commands::INSERT_TEXT
}

/// What a page of this application offers its user (`CHROME-696`), and why a
/// command is off where the view last published the caret (`CHROME-727`).
#[must_use]
pub fn page_access(signals: ProseSignals) -> ambre_chrome::PageAccess {
    use crate::ui::commands::{READS, REDO, UNDO};
    ambre_chrome::PageAccess::new(READS).with_off(Callback::new(move |id| {
        let spent = |step| step == ambre_core::Availability::Disabled;
        match id {
            UNDO => spent(signals.history.get().undo)
                .then_some(ambre_commands::words!("There is nothing to undo")),
            REDO => spent(signals.history.get().redo)
                .then_some(ambre_commands::words!("There is nothing to redo")),
            _ => signals.place.get().why_off(id),
        }
    }))
}

/// The glyph a command of the page declares, resolved to its asset.
#[must_use]
pub fn icon_of(command: &ambre_commands::Command) -> Option<icondata::Icon> {
    Some(match command.icon?.as_str() {
        "format-bold" => icondata::LuBold,
        "format-italic" => icondata::LuItalic,
        "format-underline" => icondata::LuUnderline,
        "format-strikethrough" => icondata::LuStrikethrough,
        "code-tags" => icondata::LuCode,
        "format-superscript" => icondata::LuSuperscript,
        "format-subscript" => icondata::LuSubscript,
        "letter-case" => icondata::LuCaseSensitive,
        "format-clear" => icondata::LuRemoveFormatting,
        "format-paint" => icondata::LuPaintbrush,
        "format-paint-lay" => icondata::LuPaintRoller,
        "format-align-left" => icondata::LuAlignLeft,
        "format-align-center" => icondata::LuAlignCenter,
        "format-align-right" => icondata::LuAlignRight,
        "format-align-justify" => icondata::LuAlignJustify,
        "file-document-edit-outline" => icondata::LuFilePen,
        "format-text" => icondata::LuType,
        "image-outline" => icondata::LuImage,
        "table-plus" => icondata::LuTable,
        // The commands of a table draw the glyphs Trame's draw
        // (`CHROME-643`).
        "table-row-plus-before" => glyphs::ROW_ABOVE,
        "table-row-plus-after" => glyphs::ROW_BELOW,
        "table-column-plus-before" => glyphs::COLUMN_LEFT,
        "table-column-plus-after" => glyphs::COLUMN_RIGHT,
        "table-row-remove" => glyphs::ROW_DELETE,
        "table-column-remove" => glyphs::COLUMN_DELETE,
        "table-merge-all" => icondata::LuTableCellsMerge,
        "table-merge-cells" => glyphs::MERGE_ACROSS,
        "arrow-collapse-vertical" => glyphs::MERGE_DOWN,
        "table-split-cell" => glyphs::UNMERGE,
        "table-select-row" => icondata::LuRows3,
        "table-select-col" => icondata::LuColumns3,
        "table-select" => icondata::LuTable2,
        "table-distribute" => icondata::LuMoveHorizontal,
        "table-header" => icondata::LuHeading,
        "picture-alt" => icondata::LuText,
        "picture-caption" => icondata::LuCaptions,
        "picture-beside" => icondata::LuWrapText,
        "block-up" => icondata::LuArrowUp,
        "block-down" => icondata::LuArrowDown,
        "contents" => icondata::LuTableOfContents,
        "contents-numbers" => icondata::LuListOrdered,
        "table-remove" => icondata::LuTrash2,
        "separator-horizontal" => icondata::LuSeparatorHorizontal,
        "page-break" => icondata::LuFilePlus,
        "section-break" => icondata::LuBookOpen,
        "footnote" => icondata::LuAsterisk,
        "reference" => icondata::LuCornerDownRight,
        "omega" => icondata::LuOmega,
        "note-delete" => icondata::LuTrash2,
        "page-header" => icondata::LuPanelTop,
        "page-footer" => icondata::LuPanelBottom,
        "page-number" => icondata::LuHash,
        "link" => icondata::LuLink,
        "comment-outline" => icondata::LuMessageSquare,
        "page-setup" => icondata::LuSlidersVertical,
        "pilcrow" => icondata::LuPilcrow,
        "headings" => icondata::LuTableOfContents,
        "suggestion-accept" => icondata::LuCheck,
        "suggestion-reject" => icondata::LuX,
        "content-cut" => icondata::LuScissors,
        "content-copy" => icondata::LuCopy,
        "content-paste" => icondata::LuClipboard,
        "file-import-outline" => icondata::LuArrowUpFromLine,
        "file-export-outline" => icondata::LuArrowDownToLine,
        "content-save" => icondata::LuSave,
        "search" => icondata::LuSearch,
        "undo" => icondata::LuUndo2,
        "redo" => icondata::LuRedo2,
        "style-new" => icondata::LuPlus,
        "style-update" => icondata::LuRefreshCw,
        "style-rename" => icondata::LuPencil,
        "style-edit" => icondata::LuSlidersHorizontal,
        "style-source" => icondata::LuLayers,
        "style-delete" => icondata::LuTrash2,
        _ => return None,
    })
}

/// The mode chip of the status bar, in both modes: it reads `Editing` or
/// `Suggesting`, and a press turns suggestion mode (`PROSE-UI-329`,
/// `PROSE-UI-332`). The status bar never folds, so the mode stays in view
/// (`PROSE-UI-275`). The context panel holds no control of the mode
/// (`PROSE-UI-321`). The tooltip names the command and its chord.
#[component]
pub fn ProseModeChip(signals: ProseSignals) -> impl IntoView {
    let command = ambre_commands::find(
        crate::ui::commands::COMMANDS,
        crate::ui::commands::SUGGEST_CHANGES,
    );
    let on_press = Callback::new(move |()| {
        if let Some(intent) =
            crate::ui::annotate::review_intent(crate::ui::commands::SUGGEST_CHANGES, None)
        {
            signals.intent.set(Some(intent));
        }
    });
    let suggesting = move || signals.mode.get() == crate::message::EditMode::Suggesting;
    let words = move || {
        if suggesting() {
            ambre_commands::tr!("Suggesting")
        } else {
            ambre_commands::tr!("Editing")
        }
    };
    let access = ambre_chrome::PageAccess::here();
    command.map(|command| {
        move || {
            // A reader has no mode to turn (`CHROME-696`).
            if access.writing() == ambre_chrome::Writing::ReadOnly {
                return view! {
                    <span class="statusbar-mode" role="status">
                        <span class="ambre-mode-chip-label">{ambre_commands::tr!("Viewing")}</span>
                    </span>
                }
                .into_any();
            }
            let pressed = Signal::derive(move || Pressed::from_bool(suggesting()));
            let icon = icon_of(command).unwrap_or(icondata::LuPen);
            view! {
                <span class="statusbar-mode" role="status">
                    <ambre_chrome::IconButton
                        icon=icon
                        tip=Signal::stored(ambre_chrome::CommandTip::of(command))
                        pressed=Some(pressed)
                        on_press=on_press
                        class="ambre-mode-chip"
                    >
                        <span class="ambre-mode-chip-label">{words}</span>
                    </ambre_chrome::IconButton>
                </span>
            }
            .into_any()
        }
    })
}

/// One control, announced by its command's title, chord and description
/// (`CHROME-186`). An id the table does not describe shows an empty label.
fn control(signals: ProseSignals, id: StaticKey<Commands>, pressed: Pressed) -> FormatControl {
    let on_press = Callback::new(move |()| signals.format.set(Some(id)));
    match ambre_commands::find(crate::ui::commands::COMMANDS, id) {
        Some(command) => FormatControl::of(command, icon_of(command), pressed, on_press),
        None => FormatControl {
            label: String::new(),
            pressed,
            on_press,
            icon: None,
            chord: None,
            description: None,
            reach: None,
        },
    }
}
