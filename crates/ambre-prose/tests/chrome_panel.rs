//! The Prose comment panel, mounted in headless Chrome
//! (`features/ambre-spec-prose-comments.md section 4`).
//!
//! The chrome is wasm-only Leptos, so these tests run under
//! `wasm-bindgen-test-runner` in headless Chrome (`just test-wasm`).
//! On the host target the whole file is empty.
#![cfg(target_arch = "wasm32")]
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "a test asserts by panicking (ARCH-028 holds outside the tests)"
)]

use ambre_bus::UiEvent;
use ambre_bus::{Authored, Instant};
use ambre_core::id::{Comment, Document, Id, Reply, User};
use ambre_core::index::Pos;
use ambre_prose::chrome::{self, ProseCommentsPanel, ProseSignals};
use ambre_prose::message::{CommentReply, CommentThread, ProseEvent};
use ambre_prose::message::{DocChar, ProseError, ProseRefusal};
use ambre_prose::ui::annotate::{LostReply, PanelThread};
use ambre_prose::ui::state::ProseUiState;
use leptos::mount::mount_to;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

/// The events the chrome reads in these tests: ProseEvent documents, no channel.
type Event = UiEvent<ProseEvent>;

wasm_bindgen_test_configure!(run_in_browser);

fn mount_in_container<F, N>(f: F) -> web_sys::Element
where
    F: FnOnce() -> N + 'static,
    N: IntoView + 'static,
{
    let container = document().create_element("div").unwrap();
    document().body().unwrap().append_child(&container).unwrap();
    let target: web_sys::HtmlElement = container.clone().dyn_into().unwrap();
    // The mount lives as long as the owner of the test, and leaves with the
    // signals it reads. A forgotten mount kept effects that could run in the
    // next test and read disposed signals.
    StoredValue::new_local(mount_to(target, f));
    container
}

fn thread(id: Id<Comment>, replies: &[&str]) -> CommentThread {
    CommentThread {
        comment_id: id,
        anchor_block: None,
        anchor_start: Pos::<DocChar>::ZERO,
        anchor_end: Pos::<DocChar>::new(3),
        orphaned: ambre_prose::message::AnchorState::Anchored,
        resolved: ambre_core::ThreadState::Open,
        replies: replies
            .iter()
            .map(|text| CommentReply {
                reply_id: Id::<Reply>::mint(),
                author: ambre_core::Validated::<ambre_core::DisplayName>::parse("Bob").ok(),
                user_id: Id::<User>::from_bytes([2; 16]),
                created_at: Instant::<Authored>::new(0),
                text: (*text).to_owned(),
            })
            .collect(),
    }
}

fn input_of(root: &web_sys::Element, nth: u32) -> web_sys::HtmlInputElement {
    root.query_selector_all(".ambre-prose-thread-input")
        .unwrap()
        .item(nth)
        .expect("a reply field")
        .dyn_into()
        .unwrap()
}

/// `PROSE-UI-231`: half a reply typed in a field, then the thread moves down
/// and a peer replies. The field is the same element, focused, with its text.
#[wasm_bindgen_test]
async fn a_reply_being_typed_survives_its_thread_moving() {
    let signals = ProseSignals::new();
    let (first, second) = (Id::<Comment>::mint(), Id::<Comment>::mint());
    signals.threads.set(vec![
        PanelThread {
            thread: thread(first, &["Is this right?"]),
            y: ambre_core::Px::<ambre_core::View>::new(100.0),
        },
        PanelThread {
            thread: thread(second, &["Typo"]),
            y: ambre_core::Px::<ambre_core::View>::new(300.0),
        },
    ]);
    let root = mount_in_container(move || view! { <ProseCommentsPanel signals=signals /> });

    let field = input_of(&root, 1);
    field.focus().unwrap();
    field.set_value("half a rep");
    field
        .dispatch_event(&web_sys::Event::new("input").unwrap())
        .unwrap();

    // A scroll moves both threads, and a peer's reply grows the first.
    signals.threads.set(vec![
        PanelThread {
            thread: thread(first, &["Is this right?", "Yes"]),
            y: ambre_core::Px::<ambre_core::View>::new(40.0),
        },
        PanelThread {
            thread: thread(second, &["Typo"]),
            y: ambre_core::Px::<ambre_core::View>::new(240.0),
        },
    ]);
    // The effects that redraw the cards run on the next tick.
    leptos::task::tick().await;

    let after = input_of(&root, 1);
    assert!(after.is_same_node(Some(&field)), "the card was not rebuilt");
    assert_eq!(after.value(), "half a rep", "the draft is kept");
    let focused = document().active_element().expect("an element has focus");
    assert!(
        focused.is_same_node(Some(&field)),
        "the field keeps the focus"
    );
    let replies = root.query_selector_all(".ambre-prose-reply").unwrap();
    assert_eq!(replies.length(), 3, "the peer's reply is shown in place");
    let card: web_sys::HtmlElement = root
        .query_selector_all(".ambre-prose-thread")
        .unwrap()
        .item(1)
        .unwrap()
        .dyn_into()
        .unwrap();
    assert_eq!(
        card.style().get_property_value("top").unwrap(),
        "240px",
        "the card moved with its anchor"
    );
    root.remove();
}

/// `PROSE-UI-412`: each button of a card shows its label. A macro call left
/// outside its braces reached the page as source text.
#[wasm_bindgen_test]
fn each_button_of_a_card_shows_its_label() {
    let owner = Owner::new();
    owner.set();
    let signals = ProseSignals::new();
    signals.threads.set(vec![PanelThread {
        thread: thread(Id::<Comment>::mint(), &["Is this right?"]),
        y: ambre_core::Px::<ambre_core::View>::new(100.0),
    }]);
    let root = mount_in_container(move || view! { <ProseCommentsPanel signals=signals /> });
    for (class, label) in [
        (".ambre-prose-thread-send", "Send"),
        (".ambre-prose-thread-resolve", "Resolve"),
    ] {
        let button = root.query_selector(class).unwrap().expect(class);
        assert_eq!(button.text_content().as_deref(), Some(label));
    }
    root.remove();
}

/// `PROSE-UI-232`: a peer deletes the thread whose field holds text. The
/// draft goes, and the user is told the reply was not posted.
#[wasm_bindgen_test]
fn a_thread_deleted_under_a_draft_is_told() {
    let owner = Owner::new();
    owner.set();
    let signals = ProseSignals::new();
    let (kept, gone) = (Id::<Comment>::mint(), Id::<Comment>::mint());
    signals.drafts.update(|drafts| {
        drafts.insert(kept, "still here".to_owned());
        drafts.insert(gone, "half a reply".to_owned());
    });
    let mut view = ProseUiState::default();
    view.apply_event(&ProseEvent::CommentsUpdated {
        threads: vec![thread(kept, &["a"]), thread(gone, &["b"])],
    });
    assert!(signals.drop_lost_drafts(&view).is_empty());

    view.apply_event(&ProseEvent::CommentsUpdated {
        threads: vec![thread(kept, &["a"])],
    });
    let lost = signals.drop_lost_drafts(&view);
    assert_eq!(lost, [LostReply::Deleted]);
    assert!(
        lost[0].notice().contains("not posted"),
        "{}",
        lost[0].notice()
    );
    signals.drafts.with_untracked(|drafts| {
        assert_eq!(drafts.get(&kept).map(String::as_str), Some("still here"));
        assert!(!drafts.contains_key(&gone), "the lost draft is dropped");
    });
}

/// `PROSE-UI-232`: a reply sent as a peer deleted its thread is refused, and
/// the refusal reaches the user as a toast.
#[wasm_bindgen_test]
fn a_reply_refused_for_its_thread_reaches_the_user() {
    let owner = Owner::new();
    owner.set();
    let toasts = ambre_chrome::Toasts::new();
    let comment_id = Id::<Comment>::mint();
    let reply = ambre_prose::message::ProseCommand::ReplyToComment {
        comment_id,
        text: String::new(),
        now: Instant::<Authored>::new(0),
    };
    chrome::notify_event(
        &toasts,
        &Event::Viewport {
            document_id: Id::<Document>::mint(),
            event: ProseEvent::Error(ProseError::new(
                ambre_prose::message::RefusedAction::Command(reply.name()),
                ProseRefusal::NoSuchComment(comment_id),
            )),
        },
    );
    let root = mount_in_container(move || view! { <ambre_chrome::ToastHost toasts=toasts /> });
    let text = root
        .query_selector(".ambre-toast")
        .unwrap()
        .expect("the refusal is on screen")
        .text_content()
        .unwrap_or_default();
    assert!(text.contains("Your reply was not posted"), "{text}");
    root.remove();
}

/// `PROSE-UI-596`, `PROSE-UI-597`: a document a newer version wrote says so on
/// screen as an error. Text hidden under a merged cell warns once, however many
/// cells hide some, and names the way back.
#[wasm_bindgen_test]
fn a_refused_document_and_a_hidden_text_reach_the_user() {
    let owner = Owner::new();
    owner.set();
    let toasts = ambre_chrome::Toasts::new();
    let cell_id = ambre_prose::logic::outcome::block_id(loro::TreeID::new(1, 0));
    let refusal = ambre_core::SchemaRefusal::DocumentTooNew {
        document: ambre_core::Version::new(9),
        binary: ambre_core::Version::new(8),
    };
    for event in [
        ProseEvent::DocumentRefused { refusal },
        ProseEvent::MergeConflictDetected { cell_id },
        ProseEvent::MergeConflictDetected { cell_id },
    ] {
        let document_id = Id::<Document>::mint();
        chrome::notify_event(&toasts, &Event::Viewport { document_id, event });
    }
    let root = mount_in_container(move || view! { <ambre_chrome::ToastHost toasts=toasts /> });
    let shown = root.query_selector_all(".ambre-toast").unwrap();
    let text = |at: u32| shown.item(at).and_then(|toast| toast.text_content());
    assert_eq!(shown.length(), 2);
    let refused = text(0).unwrap_or_default();
    assert!(refused.contains("written by a newer client"), "{refused}");
    let hidden = text(1).unwrap_or_default();
    assert!(hidden.contains("Unmerge it"), "{hidden}");
    root.remove();
}

/// `PROSE-UI-532`: a paste that left pictures out, or was refused for one,
/// tells the author on screen. The same refusal of another command does not.
#[wasm_bindgen_test]
fn a_paste_that_lost_a_picture_reaches_the_user() {
    use ambre_prose::message::{ProseCommand, RefusedAction};
    let owner = Owner::new();
    owner.set();
    let toasts = ambre_chrome::Toasts::new();
    let paste = RefusedAction::Command(ProseCommand::PASTE_NAME);
    for (refused, reason) in [
        (
            paste,
            ProseRefusal::PicturesLeftOut(ambre_core::Count::new(3)),
        ),
        (paste, ProseRefusal::PictureOfAnotherDocument),
        (paste, ProseRefusal::PictureAtAnAddress),
        (
            RefusedAction::Command(ProseCommand::REPLY_TO_COMMENT_NAME),
            ProseRefusal::PictureNotStored,
        ),
    ] {
        chrome::notify_event(
            &toasts,
            &Event::Viewport {
                document_id: Id::<Document>::mint(),
                event: ProseEvent::Error(ProseError::new(refused, reason)),
            },
        );
    }
    let root = mount_in_container(move || view! { <ambre_chrome::ToastHost toasts=toasts /> });
    let text = root.text_content().unwrap_or_default();
    assert!(text.contains("3 pictures were left out"), "{text}");
    assert!(text.contains("Copy it again"), "{text}");
    assert!(text.contains("Copy the picture alone"), "{text}");
    assert!(!text.contains("could not be saved"), "{text}");
    root.remove();
}

/// `INTEROP-007`: what an export lost reaches the user as the shared
/// sentence, on screen and not in the log alone.
#[wasm_bindgen_test]
fn an_interop_report_reaches_the_user() {
    use ambre_bus::interop::{Direction, ExportedFile, FileFormat, InteropAnswer, Outcome};
    use ambre_prose::message::{ConversionReport, ProseConstruct, UnsupportedFeature};
    let owner = Owner::new();
    owner.set();
    let toasts = ambre_chrome::Toasts::new();
    let mut report = ConversionReport::new(Direction::Export, FileFormat::Markdown);
    report.record(
        ProseConstruct::Feature(UnsupportedFeature::Footnote),
        Outcome::Dropped,
    );
    report.record(
        ProseConstruct::Feature(UnsupportedFeature::Footnote),
        Outcome::Dropped,
    );
    chrome::notify_event(
        &toasts,
        &Event::Viewport {
            document_id: Id::<Document>::mint(),
            event: ProseEvent::Interop(InteropAnswer::ExportReady {
                file: ExportedFile {
                    filename: ambre_client_core::ExportFilename::named(
                        "notes",
                        ambre_client_core::ExportExtension::Markdown,
                    ),
                    media_type: ambre_core::MediaType::from("text/markdown"),
                    data: ambre_core::Payload::<ambre_client_core::FileBytes>::default(),
                },
                report,
            }),
        },
    );
    let root = mount_in_container(move || view! { <ambre_chrome::ToastHost toasts=toasts /> });
    let text = root
        .query_selector(".ambre-toast")
        .unwrap()
        .expect("the report is on screen")
        .text_content()
        .unwrap_or_default();
    assert!(text.contains("notes.md"), "{text}");
    assert!(text.contains("footnote (2)"), "{text}");
    root.remove();
}

/// The ruler band spans the canvas on its top edge, above the page, moved
/// onto the page by the canvas origin (`PROSE-UI-065`, `PROSE-UI-379`).
/// Each key is centred on the position the state gives it, at any zoom.
#[wasm_bindgen_test]
async fn the_ruler_element_sits_on_the_column_it_was_given() {
    use ambre_core::{Css, Point, Px, View};
    use ambre_core::{PrintLength, Pt};
    use ambre_prose::ui::ruler::{RulerHandle, RulerHandles, RulerShown, RulerState};
    let origin = Point::new(Px::<Css>::new(40.0), Px::<Css>::new(80.0));
    for zoom in [0.5_f32, 1.0, 2.0] {
        let signals = ProseSignals::new();
        let ruler = RulerState {
            visible: RulerHandles::Visible,
            canvas_width: Px::<View>::new(900.0),
            sheet_left: Px::<View>::new(20.0),
            sheet_width: Px::<View>::new(571.0 * zoom),
            page_left: Px::<View>::new(80.0),
            content_width: Px::<View>::new(451.0 * zoom),
            point_width: Px::<View>::new(4.0 / 3.0 * zoom),
            indent_first: PrintLength::<Pt>::new(18.0),
            indent_left: PrintLength::<Pt>::new(36.0),
            indent_right: PrintLength::<Pt>::new(12.0),
            ..RulerState::default()
        };
        signals.canvas_origin.set(origin);
        signals.ruler.set(ruler.clone());
        signals.ruler_shown.set(RulerShown::Shown);
        let container =
            mount_in_container(move || view! { <chrome::ProseRuler signals=signals /> });
        leptos::task::tick().await;

        let rect = container
            .query_selector(".ambre-prose-ruler")
            .unwrap()
            .expect("the ruler is on screen")
            .get_bounding_client_rect();
        assert_eq!(rect.left() as f32, 40.0, "zoom {zoom}");
        assert_eq!(
            rect.bottom() as f32,
            80.0,
            "zoom {zoom}: the band ends where the canvas starts"
        );
        assert!((rect.width() as f32 - 900.0).abs() < 0.5, "zoom {zoom}");
        let handles = container
            .query_selector_all(".ambre-prose-ruler-handle")
            .unwrap();
        assert_eq!(handles.length(), 4);
        let order = [
            RulerHandle::IndentFirst,
            RulerHandle::Hanging,
            RulerHandle::IndentLeft,
            RulerHandle::IndentRight,
        ];
        for (i, handle) in order.into_iter().enumerate() {
            let el: web_sys::Element = handles.item(i as u32).unwrap().dyn_into().unwrap();
            let r = el.get_bounding_client_rect();
            let centre = (r.left() + r.width() / 2.0) as f32;
            let expected = ruler.handle_at(handle).on_page(origin.x).get();
            assert!(
                (centre - expected).abs() < 0.5,
                "zoom {zoom}: {handle:?} at {centre}"
            );
        }
        container.remove();
    }
}

/// Each control of the format bar announces the title its command's
/// description carries (`UI-THREAD-036`).
#[wasm_bindgen_test]
async fn the_format_bar_announces_the_registry_labels() {
    let signals = ProseSignals::new();
    signals.toolbar.set(ambre_prose::ui::toolbar::ToolbarState {
        anchor: Some(ambre_core::Point::new(
            ambre_core::Px::<ambre_core::View>::new(200.0),
            ambre_core::Px::<ambre_core::View>::new(100.0),
        )),
        active: None,
        values: None,
        held: ambre_prose::ui::panel::TextSelected::Held,
        picture: None,
        copying: ambre_prose::ui::format_copy::FormatCopy::Off,
    });
    let root = mount_in_container(
        move || view! { <chrome::ProseFormatBar signals=signals cover=RwSignal::new(ambre_client_core::cover::Cover::default()) /> },
    );
    leptos::task::tick().await;

    let ids = ambre_prose::ui::commands::BAR_MARKS
        .map(|(id, _)| id)
        .into_iter()
        .chain([ambre_prose::ui::commands::LINK]);
    for id in ids {
        let command = ambre_commands::find(ambre_prose::ui::commands::COMMANDS, id)
            .expect("the control is described");
        let expected = command.title.pick(&ambre_commands::Locale::En);
        let found = root
            .query_selector(&format!("[aria-label=\"{expected}\"]"))
            .unwrap();
        assert!(found.is_some(), "{id:?}: no control announces {expected:?}");
    }
    // `CHROME-185`, `CHROME-186`: each icon names itself in a tooltip, with
    // the chord and the description its command declares.
    assert_eq!(
        ambre_chrome::untipped_icons(&root, ambre_prose::ui::commands::COMMANDS),
        Vec::<String>::new()
    );
    // `CHROME-187`: the keyboard focus shows the tooltip of an icon.
    let icon: web_sys::HtmlElement = root
        .query_selector(".ambre-icon-button[data-reach^=\"command:\"]")
        .unwrap()
        .expect("an icon that reaches a command")
        .dyn_into()
        .unwrap();
    let tip = icon.query_selector(".ambre-tip").unwrap().unwrap();
    assert_eq!(tip.get_attribute("data-shown").as_deref(), Some("false"));
    icon.focus().unwrap();
    leptos::task::tick().await;
    assert_eq!(tip.get_attribute("data-shown").as_deref(), Some("true"));
    root.remove();
}

/// `UNDO-006`: the history the shell's undo and redo affordances read follows
/// the state the Logic thread reports. The page counts nothing itself: an
/// event that is not a history state leaves it as it was. Undo and redo live
/// in the Ambre menu, outside the page's context menu.
#[wasm_bindgen_test]
async fn the_history_follows_the_reported_state() {
    let signals = ProseSignals::new();
    let report = |event: ProseEvent| {
        signals.mirror_event(&Event::Viewport {
            document_id: Id::<Document>::mint(),
            event,
        });
    };
    let disabled = ambre_core::Availability::Disabled;
    let enabled = ambre_core::Availability::Enabled;
    assert_eq!(
        signals.history.get_untracked().undo,
        disabled,
        "a fresh page has no history"
    );
    assert_eq!(signals.history.get_untracked().redo, disabled);
    report(ProseEvent::UndoState {
        undo: enabled,
        redo: disabled,
    });
    assert_eq!(signals.history.get_untracked().undo, enabled);
    assert_eq!(signals.history.get_untracked().redo, disabled);
    let before = signals.history.get_untracked();
    report(ProseEvent::Synced {
        acked: ambre_core::Seq::<ambre_prose::message::TextAck>::nth(1),
    });
    assert_eq!(signals.history.get_untracked(), before);
    // The page's context menu holds no history entry.
    assert!(
        chrome::context_entries(chrome::MenuSelection::Text, None)
            .iter()
            .all(|e| !matches!(e, ambre_chrome::MenuEntry::Item(i) if i.label() == "Undo" || i.label() == "Redo"))
    );
}

// -- The context panel (`ambre-spec-shell.md` section 2) ---------------------

/// Mount the page's context panel over `signals`, and return the container.
fn mount_prose_panel(signals: ProseSignals) -> web_sys::Element {
    use ambre_chrome::{ContextPanel, DockSide, Fold, PanelPrefs, PanelWidth};
    let prefs = PanelPrefs::new(DockSide::Right, PanelWidth::DEFAULT, Fold::Open);
    // The panel builds its effects under the mount, whose start sets up the
    // executor they run on.
    mount_in_container(move || {
        let content = chrome::prose_panel(signals);
        view! { <ContextPanel prefs=prefs title=content.title sections=content.sections cover=RwSignal::new(ambre_client_core::cover::Cover::default()) /> }
    })
}

/// With no text selected the panel shows the page: its paper, its
/// orientation and its four margins, as the layout holds them.
#[wasm_bindgen_test]
async fn with_no_selection_the_panel_shows_the_page_the_layout_holds() {
    use ambre_core::{Mm, PrintLength};
    use ambre_prose::logic::document::PageFormat;
    use ambre_prose::ui::panel;
    let signals = ProseSignals::new();
    let wide = PageFormat {
        width: PrintLength::<Mm>::new(297.0),
        height: PrintLength::<Mm>::new(210.0),
        margin_left: PrintLength::<Mm>::new(31.0),
        ..PageFormat::default()
    };
    signals.page.set(Some(wide));
    let root = mount_prose_panel(signals);
    leptos::task::tick().await;
    assert_eq!(
        root.query_selector(".ambre-ctx-title")
            .unwrap()
            .unwrap()
            .text_content()
            .unwrap(),
        "Document"
    );
    assert_eq!(ambre_chrome::repeated_title(&root), None);
    assert_eq!(ambre_chrome::native_controls(&root), Vec::<String>::new());
    assert_eq!(
        ambre_chrome::unreached_controls(&root),
        Vec::<String>::new()
    );
    let markers = ambre_chrome::reach_markers(&root);
    for id in [
        panel::PAPER,
        panel::ORIENTATION,
        panel::MARGIN_TOP,
        panel::MARGIN_BOTTOM,
        panel::MARGIN_LEFT,
        panel::MARGIN_RIGHT,
    ] {
        let reach = ambre_chrome::commands::Reach::Property(id);
        assert!(
            markers.iter().any(|m| reach.matches_marker(m)),
            "{id:?} shows"
        );
    }
    let checked = root
        .query_selector(".ambre-kit-segmented [aria-checked=\"true\"]")
        .unwrap()
        .unwrap();
    assert_eq!(checked.get_attribute("aria-label").unwrap(), "Landscape");
    // The orientation reads as two icons (`PROSE-UI-291`).
    for name in ["Portrait", "Landscape"] {
        let chip = root
            .query_selector(&format!("[role=\"radio\"][aria-label=\"{name}\"]"))
            .unwrap()
            .unwrap();
        assert!(chip.query_selector("svg").unwrap().is_some(), "{name}");
    }
    // A margin reads in centimetres, with no stepper.
    let left: web_sys::HtmlInputElement = root
        .query_selector("[aria-label=\"Left margin\"]")
        .unwrap()
        .unwrap()
        .dyn_into()
        .unwrap();
    assert_eq!(left.value(), "3.1", "31 mm read in centimetres");
    assert!(
        left.closest(".ambre-prose-minis-4 .ambre-prose-mini")
            .unwrap()
            .is_some(),
        "a margin is a mini field, whose steppers the sheet hides"
    );
    let format = root
        .query_selector("[aria-label=\"Paper\"] .ambre-select-value")
        .unwrap()
        .unwrap()
        .text_content()
        .unwrap();
    assert_eq!(format, "A4 \u{b7} 21 \u{d7} 29.7 cm");
    let note = root
        .query_selector(".ambre-prose-hint")
        .unwrap()
        .unwrap()
        .text_content()
        .unwrap();
    assert!(note.starts_with("In centimetres."), "{note}");
    root.remove();
}

/// A page control hands the whole format back to the view, one field changed.
#[wasm_bindgen_test]
async fn a_page_control_hands_the_whole_format_to_the_view() {
    use ambre_core::{Mm, PrintLength};
    use ambre_prose::logic::document::PageFormat;
    let signals = ProseSignals::new();
    signals.page.set(Some(PageFormat::default()));
    let root = mount_prose_panel(signals);
    leptos::task::tick().await;
    // A margin typed in centimetres reaches the view in millimetres.
    let top: web_sys::HtmlInputElement = root
        .query_selector("[aria-label=\"Top margin\"]")
        .unwrap()
        .unwrap()
        .dyn_into()
        .unwrap();
    top.set_value("2.5");
    top.dispatch_event(&web_sys::Event::new("change").unwrap())
        .unwrap();
    let asked = signals
        .page_write
        .get_untracked()
        .expect("a format is asked for");
    assert_eq!(
        asked,
        PageFormat {
            margin_top: PrintLength::<Mm>::new(25.0),
            ..PageFormat::default()
        }
    );
    // The orientation turns the page whole: the dimensions swap.
    let landscape: web_sys::HtmlElement = root
        .query_selector("[aria-label=\"Landscape\"]")
        .unwrap()
        .unwrap()
        .dyn_into()
        .unwrap();
    landscape.click();
    let turned = signals.page_write.get_untracked().unwrap();
    assert_eq!(turned.width, PageFormat::default().height);
    root.remove();
}

/// With a selection the panel shows the text: the marks, superscript,
/// subscript and clearing the formatting, each handing its id to the view
/// (`PROSE-UI-191`).
#[wasm_bindgen_test]
async fn superscript_subscript_and_clearing_reach_a_control_of_the_panel() {
    use ambre_prose::ui::commands::{CLEAR_FORMATTING, SUBSCRIPT, SUPERSCRIPT};
    use ambre_prose::ui::panel::{PanelKind, TEXT_COMMANDS};
    let signals = ProseSignals::new();
    signals.toolbar.set(ambre_prose::ui::toolbar::ToolbarState {
        anchor: Some(ambre_core::Point::default()),
        active: None,
        values: None,
        held: ambre_prose::ui::panel::TextSelected::Held,
        picture: None,
        copying: ambre_prose::ui::format_copy::FormatCopy::Off,
    });
    let root = mount_prose_panel(signals);
    leptos::task::tick().await;
    assert_eq!(
        root.query_selector(".ambre-ctx-title")
            .unwrap()
            .unwrap()
            .text_content()
            .unwrap(),
        "Selection"
    );
    assert_eq!(ambre_chrome::repeated_title(&root), None);
    assert_eq!(
        ambre_chrome::unreached_controls(&root),
        Vec::<String>::new()
    );
    let markers = ambre_chrome::reach_markers(&root);
    for id in TEXT_COMMANDS {
        let reach = ambre_chrome::commands::Reach::Command(id);
        assert!(
            markers.iter().any(|m| reach.matches_marker(m)),
            "{id:?} shows"
        );
    }
    for entry in PanelKind::Text.bar() {
        assert!(
            markers.iter().any(|m| entry.matches_marker(m)),
            "{entry:?} is in the panel"
        );
    }
    for id in [SUPERSCRIPT, SUBSCRIPT, CLEAR_FORMATTING] {
        let reach = ambre_chrome::commands::Reach::Command(id).marker();
        let button: web_sys::HtmlElement = root
            .query_selector(&format!("[data-reach=\"{reach}\"]"))
            .unwrap()
            .unwrap()
            .dyn_into()
            .unwrap();
        button.click();
        assert_eq!(signals.format.get_untracked(), Some(id));
    }
    root.remove();
}

/// The sections of a selection follow the mockup (`PROSE-UI-292`,
/// `PROSE-UI-293`, `PROSE-UI-311` to `PROSE-UI-316`,
/// `PROSE-UI-330`, `PROSE-UI-331`). The test reads the order of the
/// sections, the style row, the size row and the four swatches. It reads the
/// alignment and the list icons, the indents, and the five actions.
#[wasm_bindgen_test]
async fn the_sections_of_a_selection_follow_the_mockup() {
    use ambre_prose::ui::commands::{
        BOLD, CLEAR_FORMATTING, CODE, COMMENT_SELECTION, COPY_FORMAT, ITALIC, LINK, PASTE_FORMAT,
        STRIKETHROUGH, SUBSCRIPT, SUPERSCRIPT, UNDERLINE,
    };
    use ambre_prose::ui::panel::{self, TextValue};
    let signals = ProseSignals::new();
    signals.toolbar.set(ambre_prose::ui::toolbar::ToolbarState {
        anchor: Some(ambre_core::Point::default()),
        active: None,
        values: None,
        held: ambre_prose::ui::panel::TextSelected::Held,
        picture: None,
        copying: ambre_prose::ui::format_copy::FormatCopy::Off,
    });
    let root = mount_prose_panel(signals);
    leptos::task::tick().await;
    assert_eq!(
        section_heads(&root),
        ["Style", "Text", "Paragraph", "Actions", "Format source"].map(str::to_owned),
        "a selection shows no page section"
    );
    assert_eq!(
        folded(&root, panel::ACTIONS),
        Some(true),
        "the actions start folded"
    );
    assert_eq!(folded(&root, panel::TEXT), Some(false));
    // The paragraph style is one list in text, first.
    let style = root
        .query_selector(&format!(
            "[data-section=\"{}\"] .ambre-select-trigger",
            panel::PARAGRAPH_STYLE.as_str()
        ))
        .unwrap();
    assert!(style.is_some(), "a list in text");
    // The style row: the three marks of the mockup, then the two marks no
    // other control reaches.
    let markers = ambre_chrome::reach_markers(&root);
    let order: Vec<usize> = [BOLD, ITALIC, UNDERLINE, STRIKETHROUGH, CODE]
        .into_iter()
        .map(|id| {
            let reach = ambre_chrome::commands::Reach::Command(id);
            markers
                .iter()
                .position(|m| reach.matches_marker(m))
                .expect("each mark shows")
        })
        .collect();
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{order:?}");
    // The size row ends on superscript and subscript, as two icons.
    let size_row = root
        .query_selector(".ambre-prose-pair")
        .unwrap()
        .expect("the size row");
    let icons: Vec<String> = {
        let found = size_row.query_selector_all(".ambre-icon-button").unwrap();
        (0..found.length())
            .filter_map(|i| found.item(i)?.dyn_into::<web_sys::Element>().ok())
            .filter_map(|e| e.get_attribute("data-reach"))
            .collect()
    };
    let scripts: Vec<String> = [SUPERSCRIPT, SUBSCRIPT]
        .into_iter()
        .map(|id| {
            ambre_chrome::commands::Reach::Command(id)
                .marker()
                .to_string()
        })
        .collect();
    assert_eq!(icons[icons.len().saturating_sub(2)..], scripts[..]);
    // The text colour, then the highlight, each one icon in one row.
    let colour = root
        .query_selector(&format!(
            "[data-reach=\"{}\"]",
            ambre_chrome::commands::Reach::Property(panel::COLOUR).marker()
        ))
        .unwrap()
        .unwrap();
    let highlight = colour
        .parent_element()
        .unwrap()
        .query_selector(&format!(
            "[data-reach=\"{}\"]",
            ambre_chrome::commands::Reach::Property(panel::HIGHLIGHT).marker()
        ))
        .unwrap()
        .expect("the highlight ends the colour row");
    for field in [&colour, &highlight] {
        assert!(field.query_selector("svg").unwrap().is_some(), "an icon");
    }
    // The colour opens its palette; a swatch of it writes the colour.
    let trigger: web_sys::HtmlElement = colour
        .query_selector("button")
        .unwrap()
        .unwrap()
        .dyn_into()
        .unwrap();
    trigger.click();
    leptos::task::tick().await;
    let blue: web_sys::HtmlElement = colour
        .query_selector(".ambre-color-popover [aria-label=\"#4472c4\"]")
        .unwrap()
        .expect("the palette shows")
        .dyn_into()
        .unwrap();
    blue.click();
    assert_eq!(
        signals.text_write.get_untracked().map(|w| w.value),
        Some(TextValue::Colour(Some(ambre_core::Rgba::from_bits(
            0x4472_c4ff
        ))))
    );
    // The alignment and the lists show icons alone, their names in the
    // tooltip (`CHROME-398`).
    for name in [
        "Align left",
        "Centre",
        "Align right",
        "Justify",
        "Bulleted list",
        "Numbered list",
        "Checklist",
        "Decrease indent",
        "Increase indent",
    ] {
        let icon = root
            .query_selector(&format!("[aria-label=\"{name}\"]"))
            .unwrap()
            .expect("each control of the paragraph section shows");
        assert!(icon.query_selector("svg").unwrap().is_some(), "{name}");
        assert_eq!(face_text(&icon), "", "{name} shows no words");
    }
    // The indents read in centimetres.
    let unit = root
        .query_selector("[aria-label=\"Left indent\"] ~ .ambre-stepper-unit")
        .unwrap()
        .unwrap()
        .text_content()
        .unwrap();
    assert_eq!(unit, "cm");
    // Under a locale that measures in US units, they read in inches
    // (`PROSE-UI-293`): half an inch for 36 points.
    signals
        .ruler
        .update(|r| r.measure = ambre_client_core::MeasureSystem::UsCustomary);
    signals.toolbar.update(|bar| {
        let mut marks = ambre_prose::message::ActiveMarks::default();
        marks.values.indent_left =
            ambre_commands::Reading::Uniform(ambre_core::PrintLength::<ambre_core::Pt>::new(36.0));
        bar.values = Some(marks.values.clone());
        bar.active = Some(marks);
    });
    leptos::task::tick().await;
    let unit = root
        .query_selector("[aria-label=\"Left indent\"] ~ .ambre-stepper-unit")
        .unwrap()
        .expect("the indent shows its unit")
        .text_content()
        .unwrap();
    assert_eq!(unit, "in");
    leptos::task::tick().await;
    let left: web_sys::HtmlInputElement = root
        .query_selector("input[aria-label=\"Left indent\"]")
        .unwrap()
        .expect("the left indent field")
        .dyn_into()
        .unwrap();
    assert_eq!(left.value(), "0.5");
    // The actions: the link, the comment and clearing, then the copy and
    // the paste of a format. Each is a text action
    // that leads with its icon, its chord in the tooltip alone.
    let actions = root
        .query_selector_all(&format!(
            "[data-section=\"{}\"] .ambre-action",
            panel::ACTIONS.as_str()
        ))
        .unwrap();
    let actions: Vec<web_sys::Element> = (0..actions.length())
        .filter_map(|i| actions.item(i)?.dyn_into().ok())
        .collect();
    let named: Vec<String> = actions
        .iter()
        .filter_map(|e| e.get_attribute("data-reach"))
        .collect();
    let expected: Vec<String> = [
        LINK,
        COMMENT_SELECTION,
        CLEAR_FORMATTING,
        COPY_FORMAT,
        PASTE_FORMAT,
    ]
    .into_iter()
    .map(|id| {
        ambre_chrome::commands::Reach::Command(id)
            .marker()
            .to_string()
    })
    .collect();
    assert_eq!(named, expected);
    // The copy alone is a toggle: it reads pressed while the mode is on
    // (`PROSE-UI-535`).
    let states = || -> Vec<Option<String>> {
        actions
            .iter()
            .map(|e| e.get_attribute("aria-pressed"))
            .collect()
    };
    let shown = |on: &str| vec![None, None, None, Some(on.to_owned()), None];
    assert_eq!(states(), shown("false"));
    signals
        .toolbar
        .update(|bar| bar.copying = ambre_prose::ui::format_copy::FormatCopy::Kept);
    leptos::task::tick().await;
    assert_eq!(states(), shown("true"));
    for action in &actions {
        assert!(action.class_list().contains("ambre-action-text"));
        assert!(
            action.query_selector("svg").unwrap().is_some(),
            "the icon leads"
        );
        assert!(!face_text(action).is_empty(), "the label follows");
        let chords = action.query_selector_all(".ambre-kbd").unwrap();
        for i in 0..chords.length() {
            let chord: web_sys::Element = chords.item(i).unwrap().dyn_into().unwrap();
            assert!(
                chord.closest(".ambre-tip").unwrap().is_some(),
                "no chord on the face"
            );
        }
    }
    root.remove();
}

/// The labels of the section heads, in order.
fn section_heads(root: &web_sys::Element) -> Vec<String> {
    let found = root
        .query_selector_all(".ambre-ctx-section-head > span")
        .unwrap();
    (0..found.length())
        .filter_map(|i| found.item(i)?.text_content())
        .collect()
}

/// Whether the section `key` shows folded, or `None` when it does not show.
fn folded(
    root: &web_sys::Element,
    key: ambre_core::StaticKey<ambre_core::PanelSections>,
) -> Option<bool> {
    let section = root
        .query_selector(&format!("[data-section=\"{}\"]", key.as_str()))
        .unwrap()?;
    Some(section.get_attribute("data-folded").as_deref() == Some("true"))
}

/// The words a button shows on its face, the tooltip and the hidden
/// description left out.
fn face_text(button: &web_sys::Element) -> String {
    let face = button.clone_node_with_deep(true).unwrap();
    let face: web_sys::Element = face.dyn_into().unwrap();
    let hidden = face.query_selector_all(".ambre-tip, [hidden]").unwrap();
    for i in 0..hidden.length() {
        if let Some(node) = hidden.item(i) {
            let _ = node.parent_node().map(|p| p.remove_child(&node));
        }
    }
    face.text_content().unwrap_or_default().trim().to_owned()
}

/// `PROSE-UI-273`, `CHROME-183`: with the caret in a suggestion and no
/// pointer over it, the panel shows a section that accepts and rejects that
/// suggestion. Each button is a declared command the panel names, and a press
/// hands the view the popover's own intent. The section leaves with the caret.
#[wasm_bindgen_test]
async fn the_caret_in_a_suggestion_shows_its_accept_and_reject_in_the_panel() {
    use ambre_core::id::Suggestion;
    use ambre_core::{Px, View};
    use ambre_prose::message::SuggestionKind;
    use ambre_prose::ui::annotate::{AnnotationIntent, HoveredSuggestion, ScreenRect};
    use ambre_prose::ui::commands::{ACCEPT_SUGGESTION, REJECT_SUGGESTION};
    let signals = ProseSignals::new();
    let root = mount_prose_panel(signals);
    leptos::task::tick().await;
    let reach = |id| ambre_chrome::commands::Reach::Command(id).marker();
    let button = |id| {
        root.query_selector(&format!("[data-reach=\"{}\"]", reach(id)))
            .unwrap()
    };
    assert!(
        button(ACCEPT_SUGGESTION).is_none(),
        "no suggestion, no section"
    );

    let suggestion_id = Id::<Suggestion>::mint();
    let at = |x: f32| Px::<View>::new(x);
    signals.at_caret.set(Some(HoveredSuggestion {
        suggestion_id,
        kind: SuggestionKind::Insertion,
        rect: ScreenRect {
            x0: at(10.0),
            y0: at(10.0),
            x1: at(20.0),
            y1: at(30.0),
        },
    }));
    leptos::task::tick().await;
    assert_eq!(ambre_chrome::repeated_title(&root), None);
    assert_eq!(
        ambre_chrome::unreached_controls(&root),
        Vec::<String>::new()
    );
    for (id, intent) in [
        (
            ACCEPT_SUGGESTION,
            AnnotationIntent::Accept { suggestion_id },
        ),
        (
            REJECT_SUGGESTION,
            AnnotationIntent::Reject { suggestion_id },
        ),
    ] {
        let control: web_sys::HtmlElement =
            button(id).expect("the control shows").dyn_into().unwrap();
        // A control in the tab order is reachable from the keyboard.
        assert!(control.tab_index() >= 0, "{id:?} takes the focus");
        control.click();
        assert_eq!(signals.intent.get_untracked(), Some(intent));
        signals.intent.set(None);
    }

    signals.at_caret.set(None);
    leptos::task::tick().await;
    assert!(button(REJECT_SUGGESTION).is_none(), "the section leaves");
    root.remove();
}

/// `PROSE-UI-309`, `PROSE-UI-310`, `PROSE-UI-312`, `PROSE-UI-319`: a caret
/// shows the sections of a selection, then a folded page section. The head
/// names the caret and its paragraph.
#[wasm_bindgen_test]
async fn a_caret_shows_the_text_sections_then_a_folded_page() {
    use ambre_prose::ui::panel;
    let signals = ProseSignals::new();
    signals.caret.set(Some(ambre_core::index::Pos::new(1)));
    let root = mount_prose_panel_with_subtitle(signals);
    leptos::task::tick().await;
    assert_eq!(
        section_heads(&root),
        [
            "Style",
            "Text",
            "Paragraph",
            "Actions",
            "Format source",
            "Page"
        ]
        .map(str::to_owned)
    );
    assert_eq!(folded(&root, panel::PAGE_AT_CARET), Some(true));
    assert_eq!(folded(&root, panel::ACTIONS), Some(true));
    assert_eq!(head_text(&root, ".ambre-ctx-title"), "Caret");
    assert_eq!(
        head_text(&root, ".ambre-ctx-subtitle"),
        "no selection \u{b7} paragraph 2"
    );
    assert_eq!(ambre_chrome::repeated_title(&root), None);
    assert_eq!(
        ambre_chrome::unreached_controls(&root),
        Vec::<String>::new()
    );
    root.remove();
}

/// `PROSE-UI-317`, `PROSE-UI-318`: with the caret in a suggestion, the
/// suggestion section comes first. Accept and reject each show as a text
/// action that leads with its icon.
#[wasm_bindgen_test]
async fn the_suggestion_section_comes_first_with_two_text_actions() {
    use ambre_core::id::Suggestion;
    use ambre_core::{Px, View};
    use ambre_prose::message::SuggestionKind;
    use ambre_prose::ui::annotate::{HoveredSuggestion, ScreenRect};
    use ambre_prose::ui::commands::{ACCEPT_SUGGESTION, REJECT_SUGGESTION};
    let signals = ProseSignals::new();
    signals.caret.set(Some(ambre_core::index::Pos::new(0)));
    let at = |x: f32| Px::<View>::new(x);
    signals.at_caret.set(Some(HoveredSuggestion {
        suggestion_id: Id::<Suggestion>::mint(),
        kind: SuggestionKind::Insertion,
        rect: ScreenRect {
            x0: at(10.0),
            y0: at(10.0),
            x1: at(20.0),
            y1: at(30.0),
        },
    }));
    let root = mount_prose_panel(signals);
    leptos::task::tick().await;
    assert_eq!(
        section_heads(&root).first().map(String::as_str),
        Some("Suggestion")
    );
    for id in [ACCEPT_SUGGESTION, REJECT_SUGGESTION] {
        let marker = ambre_chrome::commands::Reach::Command(id).marker();
        let action = root
            .query_selector(&format!(".ambre-action[data-reach=\"{marker}\"]"))
            .unwrap()
            .expect("a text action");
        assert!(action.class_list().contains("ambre-action-text"), "{id:?}");
        assert!(
            action.query_selector("svg").unwrap().is_some(),
            "{id:?} leads with its icon"
        );
        assert!(!face_text(&action).is_empty(), "{id:?} names itself");
    }
    root.remove();
}

/// `PROSE-UI-291`, `PROSE-UI-320`: with nothing in focus, the head reads
/// `Document` over `nothing in focus`. The page shows the paper as a list in
/// text, the orientation as two icons and the four margins with a note. The
/// default styles follow.
#[wasm_bindgen_test]
async fn with_nothing_in_focus_the_panel_shows_the_page_then_the_default_styles() {
    use ambre_prose::logic::document::PageFormat;
    let signals = ProseSignals::new();
    signals.page.set(Some(PageFormat::default()));
    let root = mount_prose_panel_with_subtitle(signals);
    leptos::task::tick().await;
    assert_eq!(head_text(&root, ".ambre-ctx-title"), "Document");
    assert_eq!(head_text(&root, ".ambre-ctx-subtitle"), "nothing in focus");
    assert_eq!(
        section_heads(&root),
        ["Page", "Default styles", "Styles"].map(str::to_owned)
    );
    assert!(
        root.query_selector("[aria-label=\"Paper\"] .ambre-select-value")
            .unwrap()
            .is_some(),
        "the paper is a list in text"
    );
    for name in ["Portrait", "Landscape"] {
        let icon = root
            .query_selector(&format!("[role=\"radio\"][aria-label=\"{name}\"]"))
            .unwrap()
            .unwrap();
        assert!(icon.query_selector("svg").unwrap().is_some(), "{name}");
        assert_eq!(face_text(&icon), "", "{name} shows its icon alone");
    }
    let minis = root
        .query_selector_all(".ambre-prose-minis-4 .ambre-prose-mini")
        .unwrap();
    assert_eq!(minis.length(), 4, "four margins");
    assert!(
        root.query_selector(".ambre-prose-hint").unwrap().is_some(),
        "the note"
    );
    root.remove();
}

/// `PROSE-UI-322` to `PROSE-UI-326`: Page setup... opens the page and the
/// default styles over a caret, both open, and moves the focus to the first
/// control of the page. It writes nothing, moves no caret and opens no
/// dialog. Closing it brings back the sections of the caret.
#[wasm_bindgen_test]
async fn page_setup_shows_the_page_over_the_caret_and_writes_nothing() {
    use ambre_chrome::CommandHandler;
    use ambre_prose::ui::commands::{FILE_MENU, PAGE_SETUP};
    use ambre_prose::ui::panel::{self, PageSetup};
    assert_eq!(FILE_MENU.setup_rows, [PAGE_SETUP]);
    let signals = ProseSignals::new();
    signals
        .page
        .set(Some(ambre_prose::logic::document::PageFormat::default()));
    let caret = Some(ambre_core::index::Pos::new(2));
    signals.caret.set(caret);
    let root = mount_prose_panel(signals);
    leptos::task::tick().await;
    let handler = chrome::ProseHandler {
        format: signals.format,
        at_caret: signals.at_caret,
        intent: signals.intent,
        page_setup: signals.page_setup,
        style_ask: signals.style_ask,
        headings_list: signals.headings_list,
        now: || Instant::<Authored>::new(0),
        zone: ambre_prose::message::TimeZone::default,
    };
    assert!(
        handler.on_command(PAGE_SETUP).is_empty(),
        "no dialog, no command"
    );
    assert_eq!(signals.page_setup.get_untracked(), PageSetup::Shown);
    leptos::task::tick().await;
    assert_eq!(
        section_heads(&root),
        ["Page", "Default styles", "Styles"].map(str::to_owned)
    );
    assert_eq!(folded(&root, panel::PAGE), Some(false));
    assert_eq!(folded(&root, panel::DEFAULT_STYLES), Some(false));
    // The focus lands on the first control of the page, a frame later.
    let frame = js_sys::Promise::new(&mut |resolve, _| {
        let _ = web_sys::window().unwrap().request_animation_frame(&resolve);
    });
    wasm_bindgen_futures::JsFuture::from(frame).await.unwrap();
    let focused = web_sys::window()
        .unwrap()
        .document()
        .unwrap()
        .active_element()
        .unwrap();
    assert!(
        focused
            .closest(&format!("[data-section=\"{}\"]", panel::PAGE.as_str()))
            .unwrap()
            .is_some(),
        "the focus is in the page section"
    );
    assert_eq!(signals.caret.get_untracked(), caret, "the caret stays");
    assert_eq!(signals.page_write.get_untracked(), None, "nothing written");
    assert_eq!(signals.format.get_untracked(), None);
    assert_eq!(signals.text_write.get_untracked(), None);
    // A key closes it: the sections of the caret come back.
    signals.page_setup.set(PageSetup::Closed);
    leptos::task::tick().await;
    assert_eq!(
        section_heads(&root).first().map(String::as_str),
        Some("Style")
    );
    root.remove();
}

/// Mount the panel with its subtitle line.
fn mount_prose_panel_with_subtitle(signals: ProseSignals) -> web_sys::Element {
    use ambre_chrome::{ContextPanel, DockSide, Fold, PanelPrefs, PanelWidth};
    let prefs = PanelPrefs::new(DockSide::Right, PanelWidth::DEFAULT, Fold::Open);
    // The panel builds its effects under the mount, whose start sets up the
    // executor they run on.
    mount_in_container(move || {
        let content = chrome::prose_panel(signals);
        view! { <ContextPanel prefs=prefs title=content.title subtitle=content.subtitle sections=content.sections cover=RwSignal::new(ambre_client_core::cover::Cover::default()) /> }
    })
}

/// The text of the one element of the head `selector` names.
fn head_text(root: &web_sys::Element, selector: &str) -> String {
    root.query_selector(selector)
        .unwrap()
        .and_then(|e| e.text_content())
        .unwrap_or_default()
}

/// `CHROME-411`: a command shows one icon in the context panel, the context
/// bar and the context menu. A command the panel and the menu share draws
/// the glyph of its menu entry in the panel. The bar draws it too.
#[wasm_bindgen_test]
async fn a_command_shows_one_icon_in_the_panel_the_bar_and_the_menu() {
    use ambre_prose::chrome::{MenuSelection, context_entries};
    let signals = ProseSignals::new();
    signals.toolbar.set(ambre_prose::ui::toolbar::ToolbarState {
        anchor: Some(ambre_core::Point::new(
            ambre_core::Px::<ambre_core::View>::new(200.0),
            ambre_core::Px::<ambre_core::View>::new(100.0),
        )),
        active: None,
        values: None,
        held: ambre_prose::ui::panel::TextSelected::Held,
        picture: None,
        copying: ambre_prose::ui::format_copy::FormatCopy::Off,
    });
    let panel = mount_prose_panel(signals);
    let bar = mount_in_container(
        move || view! { <chrome::ProseFormatBar signals=signals cover=RwSignal::new(ambre_client_core::cover::Cover::default()) /> },
    );
    leptos::task::tick().await;
    // The paths of a glyph. The DOM wraps them in groups and closes each tag
    // in its own way, so the markup differs while the drawing is the same.
    let paths = |markup: &str| -> Vec<String> {
        markup
            .split("d=\"")
            .skip(1)
            .filter_map(|rest| rest.split('"').next().map(str::to_owned))
            .collect()
    };
    let glyph = |root: &web_sys::Element, marker: &str| {
        root.query_selector(&format!("[data-reach=\"{marker}\"] svg"))
            .unwrap()
            .map(|svg| paths(&svg.inner_html()))
    };
    let mut shared = 0;
    for entry in context_entries(MenuSelection::Text, None) {
        let ambre_chrome::MenuEntry::Item(item) = entry else {
            continue;
        };
        let marker = ambre_chrome::commands::Reach::Command(item.command()).marker();
        let Some(in_panel) = glyph(&panel, &marker) else {
            continue;
        };
        let menu = item
            .icon()
            .expect("a menu row the panel shares draws an icon");
        assert_eq!(
            in_panel,
            paths(menu.data),
            "{:?}: the panel and the menu",
            item.command()
        );
        if let Some(in_bar) = glyph(&bar, &marker) {
            assert_eq!(
                in_bar,
                paths(menu.data),
                "{:?}: the bar and the menu",
                item.command()
            );
        }
        shared += 1;
    }
    assert!(
        shared >= 5,
        "the marks, the link, the comment and clearing: {shared}"
    );
    panel.remove();
    bar.remove();
}

/// `PROSE-UI-321`, `PROSE-UI-332`: no control of the panel reaches the
/// suggestion mode, over the page, a caret or a selection. The mode chip of
/// the status bar, the chord and the palette each hand the view the toggle.
#[wasm_bindgen_test]
async fn the_suggestion_mode_leaves_the_panel_for_the_chip_the_chord_and_the_palette() {
    use ambre_chrome::{CommandHandler, KeyRoute, KeyTarget};
    use ambre_prose::ui::annotate::AnnotationIntent;
    use ambre_prose::ui::commands::SUGGEST_CHANGES;
    let signals = ProseSignals::new();
    let root = mount_prose_panel(signals);
    let marker = ambre_chrome::commands::Reach::Command(SUGGEST_CHANGES).marker();
    let in_panel = || {
        root.query_selector(&format!("[data-reach=\"{marker}\"]"))
            .unwrap()
            .is_some()
    };
    leptos::task::tick().await;
    assert!(!in_panel(), "nothing in focus");
    signals.caret.set(Some(ambre_core::index::Pos::new(0)));
    leptos::task::tick().await;
    assert!(!in_panel(), "a caret");
    signals.toolbar.set(ambre_prose::ui::toolbar::ToolbarState {
        anchor: Some(ambre_core::Point::default()),
        active: None,
        values: None,
        held: ambre_prose::ui::panel::TextSelected::Held,
        picture: None,
        copying: ambre_prose::ui::format_copy::FormatCopy::Off,
    });
    leptos::task::tick().await;
    assert!(!in_panel(), "a selection");
    root.remove();

    // The chip of the status bar.
    let bar = mount_in_container(move || view! { <chrome::ProseModeChip signals=signals /> });
    leptos::task::tick().await;
    let chip: web_sys::HtmlElement = bar
        .query_selector(&format!("[data-reach=\"{marker}\"]"))
        .unwrap()
        .expect("the chip")
        .dyn_into()
        .unwrap();
    assert!(chip.tab_index() >= 0, "the chip takes the focus");
    chip.click();
    assert_eq!(
        signals.intent.get_untracked(),
        Some(AnnotationIntent::ToggleSuggesting)
    );
    signals.intent.set(None);
    bar.remove();

    // The chord and the palette take the chip's path.
    let handler = chrome::ProseHandler {
        format: signals.format,
        at_caret: signals.at_caret,
        intent: signals.intent,
        page_setup: signals.page_setup,
        style_ask: signals.style_ask,
        headings_list: signals.headings_list,
        now: || Instant::<Authored>::new(0),
        zone: ambre_prose::message::TimeZone::default,
    };
    assert!(matches!(
        handler.on_key(SUGGEST_CHANGES, KeyTarget::Canvas),
        KeyRoute::Run(actions) if actions.is_empty()
    ));
    assert_eq!(
        signals.intent.get_untracked(),
        Some(AnnotationIntent::ToggleSuggesting)
    );
    signals.intent.set(None);
    assert!(handler.on_command(SUGGEST_CHANGES).is_empty());
    assert_eq!(
        signals.intent.get_untracked(),
        Some(AnnotationIntent::ToggleSuggesting)
    );
}

/// `CHROME-455`, `CHROME-456`: an alignment chord takes the key from the
/// browser over the page and in a chrome field alike. So `Ctrl+Shift+R`
/// reloads nothing and `Ctrl+Shift+J` opens no console. Over the page it
/// hands the view its id; a chrome field aligns nothing.
#[wasm_bindgen_test]
fn the_alignment_chords_take_the_key_from_the_browser() {
    use ambre_chrome::{CommandHandler, KeyRoute, KeyTarget};
    use ambre_prose::ui::commands::ALIGNMENTS;
    let signals = ProseSignals::new();
    let handler = chrome::ProseHandler {
        format: signals.format,
        at_caret: signals.at_caret,
        intent: signals.intent,
        page_setup: signals.page_setup,
        style_ask: signals.style_ask,
        headings_list: signals.headings_list,
        now: || Instant::<Authored>::new(0),
        zone: ambre_prose::message::TimeZone::default,
    };
    for (id, _) in ALIGNMENTS {
        assert!(
            matches!(handler.on_key(id, KeyTarget::TextField), KeyRoute::Run(actions) if actions.is_empty()),
            "{id:?} in a chrome field"
        );
        assert_eq!(
            signals.format.get_untracked(),
            None,
            "{id:?} in a chrome field"
        );
        assert!(
            matches!(handler.on_key(id, KeyTarget::Canvas), KeyRoute::Run(actions) if actions.is_empty()),
            "{id:?} over the page"
        );
        assert_eq!(signals.format.get_untracked(), Some(id));
        signals.format.set(None);
        assert!(handler.on_command(id).is_empty());
        assert_eq!(
            signals.format.get_untracked(),
            Some(id),
            "{id:?} from the palette"
        );
        signals.format.set(None);
    }
}

/// `PROSE-UI-329`, `PROSE-UI-275`: the status bar shows the mode chip in
/// both modes. It reads `Editing`, then `Suggesting` pressed in a live
/// region, so a folded panel never hides the mode.
#[wasm_bindgen_test]
async fn the_mode_chip_reads_editing_or_suggesting() {
    use ambre_prose::message::EditMode;
    use ambre_prose::ui::commands::SUGGEST_CHANGES;
    let signals = ProseSignals::new();
    let root = mount_in_container(move || view! { <chrome::ProseModeChip signals=signals /> });
    leptos::task::tick().await;
    let marker = ambre_chrome::commands::Reach::Command(SUGGEST_CHANGES).marker();
    let chip = || -> web_sys::Element {
        root.query_selector(&format!("[role=\"status\"] [data-reach=\"{marker}\"]"))
            .unwrap()
            .expect("the chip shows in both modes")
    };
    assert_eq!(face_text(&chip()), "Editing");
    assert_eq!(
        chip().get_attribute("aria-pressed").as_deref(),
        Some("false")
    );
    signals.mode.set(EditMode::Suggesting);
    leptos::task::tick().await;
    assert_eq!(face_text(&chip()), "Suggesting");
    assert_eq!(
        chip().get_attribute("aria-pressed").as_deref(),
        Some("true")
    );
    signals.mode.set(EditMode::Editing);
    leptos::task::tick().await;
    assert_eq!(face_text(&chip()), "Editing");
    root.remove();
}

/// The selection the panel tests raise: an anchor, and the values `values`
/// the Logic thread read for it.
fn selection_with(signals: ProseSignals, values: ambre_prose::message::SelectionValues) {
    signals.toolbar.set(ambre_prose::ui::toolbar::ToolbarState {
        anchor: Some(ambre_core::Point::default()),
        values: Some(values.clone()),
        active: Some(ambre_prose::message::ActiveMarks {
            values,
            ..ambre_prose::message::ActiveMarks::default()
        }),
        held: ambre_prose::ui::panel::TextSelected::Held,
        picture: None,
        copying: ambre_prose::ui::format_copy::FormatCopy::Off,
    });
}

/// The radio of a segmented control labelled `label`.
fn radio(root: &web_sys::Element, label: &str) -> web_sys::HtmlElement {
    root.query_selector(&format!("[role=\"radio\"][aria-label=\"{label}\"]"))
        .unwrap()
        .unwrap()
        .dyn_into()
        .unwrap()
}

/// With a selection the panel shows four sections: text, paragraph,
/// paragraph style and actions. Each control reads the value the Logic
/// thread read, and hands each write to the view as one value
/// (`PROSE-UI-258`, `PROSE-UI-259`, `PROSE-UI-189`, `PROSE-UI-260`).
#[wasm_bindgen_test]
async fn with_a_selection_the_panel_shows_each_text_and_paragraph_control() {
    use ambre_chrome::commands::Reading;
    use ambre_prose::message::{Align, ListStyle, ParagraphStyle};
    use ambre_prose::message::{HeadingLevel, ParagraphKind, SelectionValues};
    use ambre_prose::ui::panel::{self, PickedSelection, TextValue};
    let signals = ProseSignals::new();
    selection_with(
        signals,
        SelectionValues {
            align: Reading::Uniform(Align::Center),
            kind: Reading::Uniform(Some(ParagraphKind::Heading(HeadingLevel::H2))),
            ..SelectionValues::default()
        },
    );
    let root = mount_prose_panel(signals);
    leptos::task::tick().await;
    assert_eq!(ambre_chrome::repeated_title(&root), None);
    assert_eq!(ambre_chrome::native_controls(&root), Vec::<String>::new());
    assert_eq!(
        ambre_chrome::unreached_controls(&root),
        Vec::<String>::new()
    );
    let markers = ambre_chrome::reach_markers(&root);
    for id in [
        panel::FONT,
        panel::SIZE,
        panel::COLOUR,
        panel::HIGHLIGHT,
        panel::ALIGN,
        panel::LINE_SPACING,
        panel::INDENT_LEFT,
        panel::INDENT_FIRST,
        panel::INDENT_OUT,
        panel::INDENT_IN,
        panel::KIND,
    ] {
        let reach = ambre_chrome::commands::Reach::Property(id);
        assert!(
            markers.iter().any(|m| reach.matches_marker(m)),
            "{id:?} shows"
        );
    }
    for id in panel::ACTION_COMMANDS {
        let reach = ambre_chrome::commands::Reach::Command(id);
        assert!(
            markers.iter().any(|m| reach.matches_marker(m)),
            "{id:?} shows"
        );
    }
    assert_eq!(
        radio(&root, "Centre")
            .get_attribute("aria-checked")
            .as_deref(),
        Some("true")
    );
    // The paragraph style is one list in text (`PROSE-UI-331`).
    assert_eq!(
        root.query_selector("[aria-label=\"Style\"] .ambre-select-value")
            .unwrap()
            .unwrap()
            .text_content()
            .as_deref(),
        Some("Heading 2")
    );

    // A pick carries the selection the view published (`PROSE-UI-281`).
    let block = ambre_prose::message::BlockId::new(
        ambre_core::PeerId::new(1),
        ambre_core::OpCounter::new(0),
    );
    let picked = PickedSelection {
        anchor: (block, ambre_core::index::Pos::new(0)),
        focus: (block, ambre_core::index::Pos::new(5)),
    };
    signals.selection.set(Some(picked));
    radio(&root, "Justify").click();
    assert_eq!(
        signals.text_write.get_untracked().and_then(|w| w.selection),
        Some(picked),
        "the write keeps the selection of its pick"
    );
    assert_eq!(
        signals.text_write.get_untracked().map(|w| w.value),
        Some(TextValue::Paragraph(ParagraphStyle {
            align: Some(Align::Justify),
            ..ParagraphStyle::default()
        }))
    );
    let bullets: web_sys::HtmlElement = root
        .query_selector("[aria-label=\"Bulleted list\"]")
        .unwrap()
        .unwrap()
        .dyn_into()
        .unwrap();
    bullets.click();
    assert_eq!(
        signals.text_write.get_untracked().map(|w| w.value),
        Some(TextValue::Kind(ParagraphKind::List(ListStyle::Bullet)))
    );
    let more: web_sys::HtmlElement = root
        .query_selector("[aria-label=\"Left indent: more\"]")
        .unwrap()
        .unwrap()
        .dyn_into()
        .unwrap();
    more.click();
    let left = match signals.text_write.get_untracked().map(|w| w.value) {
        Some(TextValue::Paragraph(style)) => style.indent_left,
        _ => None,
    }
    .expect("an indent is one paragraph write")
    .in_unit::<ambre_core::Mm>();
    assert!((left.get() - 1.0).abs() < 0.01, "one millimetre: {left:?}");
    // One step in hands the step, which the view sends over the selection
    // (`PROSE-UI-267`).
    let step = ambre_chrome::commands::Reach::Property(panel::INDENT_IN).marker();
    let button: web_sys::HtmlElement = root
        .query_selector(&format!("[data-reach=\"{step}\"]"))
        .unwrap()
        .unwrap()
        .dyn_into()
        .unwrap();
    button.click();
    assert_eq!(
        signals.text_write.get_untracked().map(|w| w.value),
        Some(TextValue::Indent(ambre_prose::message::IndentStep::In))
    );
    // The link opens the field of the bar; nothing is written yet.
    signals.text_write.set(None);
    let link = ambre_chrome::commands::Reach::Command(ambre_prose::ui::commands::LINK).marker();
    let button: web_sys::HtmlElement = root
        .query_selector(&format!("[data-reach=\"{link}\"]"))
        .unwrap()
        .unwrap()
        .dyn_into()
        .unwrap();
    button.click();
    assert_eq!(
        signals.prompt.get_untracked(),
        Some(ambre_prose::ui::toolbar::BarPrompt::Link)
    );
    assert_eq!(signals.text_write.get_untracked().map(|w| w.value), None);
    root.remove();
}

/// A list button pressed over paragraphs that are already its list takes
/// the list off, back to body paragraphs. Over a mixed selection it makes
/// them all its list (`PROSE-UI-406`).
#[wasm_bindgen_test]
async fn a_list_button_takes_its_list_off_a_paragraph_that_is_one() {
    use ambre_chrome::commands::Reading;
    use ambre_prose::message::{ListStyle, OrderedStyle, ParagraphKind, SelectionValues};
    use ambre_prose::ui::panel::TextValue;
    let numbered = ParagraphKind::List(ListStyle::Ordered(OrderedStyle::Decimal));
    let signals = ProseSignals::new();
    selection_with(
        signals,
        SelectionValues {
            kind: Reading::Uniform(Some(numbered)),
            ..SelectionValues::default()
        },
    );
    let root = mount_prose_panel(signals);
    leptos::task::tick().await;
    let button = |root: &web_sys::Element| -> web_sys::HtmlElement {
        root.query_selector("[aria-label=\"Numbered list\"]")
            .unwrap()
            .unwrap()
            .dyn_into()
            .unwrap()
    };
    assert_eq!(
        button(&root).get_attribute("aria-pressed").as_deref(),
        Some("true")
    );
    button(&root).click();
    assert_eq!(
        signals.text_write.get_untracked().map(|w| w.value),
        Some(TextValue::Kind(ParagraphKind::Body)),
        "a numbered paragraph goes back to a body paragraph"
    );
    signals.text_write.set(None);
    selection_with(
        signals,
        SelectionValues {
            kind: Reading::Mixed,
            ..SelectionValues::default()
        },
    );
    leptos::task::tick().await;
    button(&root).click();
    assert_eq!(
        signals.text_write.get_untracked().map(|w| w.value),
        Some(TextValue::Kind(numbered)),
        "a mixed selection becomes the list"
    );
    // The bulleted list takes itself off the same way.
    signals.text_write.set(None);
    selection_with(
        signals,
        SelectionValues {
            kind: Reading::Uniform(Some(ParagraphKind::List(ListStyle::Bullet))),
            ..SelectionValues::default()
        },
    );
    leptos::task::tick().await;
    let bullets: web_sys::HtmlElement = root
        .query_selector("[aria-label=\"Bulleted list\"]")
        .unwrap()
        .unwrap()
        .dyn_into()
        .unwrap();
    bullets.click();
    assert_eq!(
        signals.text_write.get_untracked().map(|w| w.value),
        Some(TextValue::Kind(ParagraphKind::Body)),
        "a bulleted paragraph goes back to a body paragraph"
    );
    root.remove();
}

/// `PROSE-UI-494`, `PROSE-UI-495`, `PROSE-UI-498`: with a picture selected the alignment
/// control shows where the picture stands and offers no Justify. A pick
/// writes on that picture, and no paragraph. It follows an alignment that
/// changed elsewhere, and goes back to the paragraph with the selection.
#[wasm_bindgen_test]
async fn the_alignment_control_reads_and_writes_the_selected_picture() {
    use ambre_chrome::commands::Reading;
    use ambre_prose::message::{Align, ImageAlign, SelectionValues};
    use ambre_prose::ui::panel::TextValue;
    use ambre_prose::ui::picture_handles::SelectedPicture;
    let signals = ProseSignals::new();
    selection_with(
        signals,
        SelectionValues {
            align: Reading::Uniform(Align::Justify),
            ..SelectionValues::default()
        },
    );
    let root = mount_prose_panel(signals);
    let checked =
        |label: &str| radio(&root, label).get_attribute("aria-checked").as_deref() == Some("true");
    let picture = |align| SelectedPicture {
        block: ambre_prose::message::BlockId::new(
            ambre_core::PeerId::new(1),
            ambre_core::OpCounter::new(4),
        ),
        align,
    };
    for (align, shown) in [
        (ImageAlign::Block, "Align left"),
        (ImageAlign::Left, "Align left"),
        (ImageAlign::Center, "Centre"),
        (ImageAlign::Right, "Align right"),
    ] {
        signals
            .toolbar
            .update(|bar| bar.picture = Some(picture(Some(align))));
        leptos::task::tick().await;
        for label in ["Align left", "Centre", "Align right"] {
            assert_eq!(checked(label), label == shown, "{label} on {align:?}");
        }
        assert!(
            root.query_selector("[role=\"radio\"][aria-label=\"Justify\"]")
                .unwrap()
                .is_none(),
            "a box has no justified place"
        );
    }
    radio(&root, "Centre").click();
    assert_eq!(
        signals.text_write.get_untracked().map(|w| w.value),
        Some(TextValue::Picture(
            picture(Some(ImageAlign::Right)),
            Align::Center
        ))
    );
    signals.toolbar.update(|bar| bar.picture = None);
    leptos::task::tick().await;
    assert!(checked("Justify"), "the paragraph is shown again");
    root.remove();
}

/// A mixed reading shows no value as chosen, and says mixed
/// (`PROSE-UI-258`).
#[wasm_bindgen_test]
async fn a_mixed_paragraph_reads_mixed_in_the_panel() {
    use ambre_chrome::commands::Reading;
    use ambre_prose::message::SelectionValues;
    let signals = ProseSignals::new();
    selection_with(
        signals,
        SelectionValues {
            align: Reading::Mixed,
            ..SelectionValues::default()
        },
    );
    let root = mount_prose_panel(signals);
    leptos::task::tick().await;
    for label in ["Align left", "Centre", "Align right", "Justify"] {
        assert_eq!(
            radio(&root, label).get_attribute("aria-checked").as_deref(),
            Some("false")
        );
    }
    assert!(root.query_selector(".ambre-kit-mixed").unwrap().is_some());
    root.remove();
}

/// `PROSE-UI-300`: a selection that names no font, size or line spacing of
/// its own reads the document's, as the mockup names the face it sees.
/// `PROSE-UI-301`: the highlight closes the colour row, after the text
/// colour, so no row of its own pushes the sections below.
#[wasm_bindgen_test]
async fn a_selection_with_no_value_of_its_own_reads_the_document_defaults() {
    use ambre_prose::ui::panel;
    let signals = ProseSignals::new();
    signals
        .fonts
        .set(Some(ambre_prose::logic::document::DocFonts {
            body: ambre_core::FontFamily::Other("Noto Serif".to_owned()),
            ..ambre_prose::logic::document::DocFonts::default()
        }));
    selection_with(signals, ambre_prose::message::SelectionValues::default());
    let root = mount_prose_panel(signals);
    leptos::task::tick().await;
    let shown = |id| {
        root.query_selector(&format!(
            "[data-reach=\"{}\"] .ambre-select-value",
            ambre_chrome::commands::Reach::Property(id).marker()
        ))
        .unwrap()
        .and_then(|e| e.text_content())
        .unwrap_or_default()
    };
    assert_eq!(shown(panel::FONT), "Noto Serif");
    // The size names its unit (`PROSE-UI-348`).
    assert_eq!(shown(panel::SIZE), "11 pt");
    // The seeded spacing is no listed choice, so it reads as its own.
    assert_eq!(shown(panel::LINE_SPACING), "1.1");
    // The highlight sits in the row of the text colour, after it.
    let highlight = root
        .query_selector(&format!(
            "[data-reach=\"{}\"]",
            ambre_chrome::commands::Reach::Property(panel::HIGHLIGHT).marker()
        ))
        .unwrap()
        .expect("the highlight shows");
    let row = highlight.parent_element().expect("a row");
    let colour = row
        .query_selector(&format!(
            "[data-reach=\"{}\"]",
            ambre_chrome::commands::Reach::Property(panel::COLOUR).marker()
        ))
        .unwrap()
        .expect("the text colour shares the row");
    assert_eq!(
        colour.next_element_sibling().as_ref(),
        Some(&highlight),
        "the highlight follows the text colour"
    );
    root.remove();
}

/// `PROSE-UI-300`: a document spacing that is no choice of the list reads
/// as the default, never as a mixed one. A Word file may hold 1.08.
#[wasm_bindgen_test]
async fn a_document_spacing_no_choice_offers_reads_as_the_default() {
    use ambre_prose::ui::panel;
    let signals = ProseSignals::new();
    signals
        .fonts
        .set(Some(ambre_prose::logic::document::DocFonts {
            line_height: ambre_prose::message::LineSpacingMultiple::new(1.08)
                .expect("a ratio above zero"),
            ..ambre_prose::logic::document::DocFonts::default()
        }));
    selection_with(signals, ambre_prose::message::SelectionValues::default());
    let root = mount_prose_panel(signals);
    leptos::task::tick().await;
    let shown = root
        .query_selector(&format!(
            "[data-reach=\"{}\"] .ambre-select-value",
            ambre_chrome::commands::Reach::Property(panel::LINE_SPACING).marker()
        ))
        .unwrap()
        .and_then(|e| e.text_content())
        .unwrap_or_default();
    assert_eq!(shown, "Default");
    root.remove();
}

/// With no text selected the panel shows the body font of the document
/// (`PROSE-UI-261`).
#[wasm_bindgen_test]
async fn with_no_selection_the_panel_shows_the_default_fonts() {
    use ambre_prose::ui::panel;
    let signals = ProseSignals::new();
    signals
        .fonts
        .set(Some(ambre_prose::logic::document::DocFonts {
            body: ambre_core::FontFamily::from_label("Lora"),
            heading: None,
            ..ambre_prose::logic::document::DocFonts::default()
        }));
    let root = mount_prose_panel(signals);
    leptos::task::tick().await;
    let markers = ambre_chrome::reach_markers(&root);
    let reach = ambre_chrome::commands::Reach::Property(panel::BODY_FONT);
    assert!(
        markers.iter().any(|m| reach.matches_marker(m)),
        "the body font shows"
    );
    let titles: Vec<String> = {
        let list = root.query_selector_all(".ambre-ctx-section-head").unwrap();
        (0..list.length())
            .filter_map(|i| list.item(i))
            .filter_map(|n| n.text_content())
            .collect()
    };
    assert!(
        titles.iter().any(|t| t.contains("Default styles")),
        "{titles:?}"
    );
    assert_eq!(
        ambre_chrome::unreached_controls(&root),
        Vec::<String>::new()
    );
    root.remove();
}

/// `PROSE-UI-392`: each Default styles field names its face, then the size
/// the body draws at or the weight the headings draw at. The mockup reads
/// them as `Noto Serif 11` and `Noto Sans 600`.
#[wasm_bindgen_test]
async fn the_default_styles_fields_read_the_face_then_the_size_or_the_weight() {
    let signals = ProseSignals::new();
    signals
        .fonts
        .set(Some(ambre_prose::logic::document::DocFonts {
            body: ambre_core::FontFamily::from_label("Noto Serif"),
            heading: Some(ambre_core::FontFamily::Sans),
            size: ambre_core::FontSize::from_whole_points(11),
            ..ambre_prose::logic::document::DocFonts::default()
        }));
    let root = mount_prose_panel(signals);
    leptos::task::tick().await;
    let shown = |field: &str| {
        root.query_selector(&format!("[aria-label=\"{field}\"] .ambre-select-value"))
            .unwrap()
            .expect("the field shows")
            .text_content()
    };
    assert_eq!(shown("Body font").as_deref(), Some("Noto Serif 11"));
    assert_eq!(shown("Heading font").as_deref(), Some("Noto Sans 700"));
    root.remove();
}

/// The heading picker shows "Body font" while the document names no
/// heading font. A family hands its pick to the view, and the "Body font"
/// entry hands the deletion of the key (`PROSE-UI-266`).
#[wasm_bindgen_test]
async fn the_heading_font_picker_names_the_body_font_and_hands_each_pick() {
    use ambre_prose::message::DefaultFont;
    use ambre_prose::ui::panel::TextValue;
    let signals = ProseSignals::new();
    signals
        .fonts
        .set(Some(ambre_prose::logic::document::DocFonts {
            body: ambre_core::FontFamily::from_label("Lora"),
            heading: None,
            ..ambre_prose::logic::document::DocFonts::default()
        }));
    let root = mount_prose_panel(signals);
    leptos::task::tick().await;
    let field = "[aria-label=\"Heading font\"]";
    let shown = root
        .query_selector(&format!("{field} .ambre-select-value"))
        .unwrap()
        .expect("the heading picker shows")
        .text_content();
    assert_eq!(shown.as_deref(), Some("Body font 700"));
    let option = |n: usize| -> web_sys::HtmlElement {
        root.query_selector(&format!("{field} [role=\"option\"]:nth-child({n})"))
            .unwrap()
            .expect("an entry")
            .dyn_into()
            .unwrap()
    };
    assert_eq!(
        option(1).get_attribute("aria-selected").as_deref(),
        Some("true")
    );
    option(3).click();
    assert_eq!(
        signals.text_write.get_untracked().map(|w| w.value),
        Some(TextValue::DefaultFont(DefaultFont::Heading(Some(
            ambre_core::FontFamily::Serif
        ))))
    );
    signals
        .fonts
        .set(Some(ambre_prose::logic::document::DocFonts {
            body: ambre_core::FontFamily::from_label("Lora"),
            heading: Some(ambre_core::FontFamily::Serif),
            ..ambre_prose::logic::document::DocFonts::default()
        }));
    leptos::task::tick().await;
    assert_eq!(
        option(3).get_attribute("aria-selected").as_deref(),
        Some("true")
    );
    option(1).click();
    assert_eq!(
        signals.text_write.get_untracked().map(|w| w.value),
        Some(TextValue::DefaultFont(DefaultFont::Heading(None)))
    );
    root.remove();
}

/// `CHROME-180`, `PROSE-UI-282`: the comment of the creation bar lands where
/// a control of the format bar leaves its id, and sends nothing itself. The
/// view then opens its field over a selection alone.
#[wasm_bindgen_test]
fn the_comment_of_the_creation_bar_reaches_the_view() {
    use ambre_chrome::CommandHandler;
    use ambre_prose::ui::commands::COMMENT;
    let signals = ProseSignals::new();
    let handler = chrome::ProseHandler {
        format: signals.format,
        at_caret: signals.at_caret,
        intent: signals.intent,
        page_setup: signals.page_setup,
        style_ask: signals.style_ask,
        headings_list: signals.headings_list,
        now: || Instant::<Authored>::new(0),
        zone: ambre_prose::message::TimeZone::default,
    };
    assert!(handler.on_command(COMMENT).is_empty());
    assert_eq!(signals.format.get_untracked(), Some(COMMENT));
}

/// `CHROME-298`, `CHROME-299`, `CHROME-304`: Import... and its chord open one
/// picker for every format Prose reads. The bytes of the file name the
/// reader, whatever the name of the file.
#[wasm_bindgen_test]
fn import_and_its_chord_open_one_picker_and_the_bytes_name_the_reader() {
    use ambre_chrome::{CommandHandler, FileAccept, KeyRoute, KeyTarget, ShellAction};
    use ambre_prose::message::{ImportFormat, ProseCommand};
    use ambre_prose::ui::commands::IMPORT;
    let signals = ProseSignals::new();
    let handler = chrome::ProseHandler {
        format: signals.format,
        at_caret: signals.at_caret,
        intent: signals.intent,
        page_setup: signals.page_setup,
        style_ask: signals.style_ask,
        headings_list: signals.headings_list,
        now: || Instant::<Authored>::new(0),
        zone: ambre_prose::message::TimeZone::default,
    };
    let picked = |actions: Vec<ShellAction<ProseCommand>>| {
        let pick = match actions.as_slice() {
            [ShellAction::PickFile(pick)] => Some(pick),
            _ => None,
        }
        .expect("one picker");
        {
            assert_eq!(pick.accept, FileAccept::TextDocument);
            let docx = include_bytes!("../../ambre-docx/tests/fixtures/pandoc/headers.docx");
            let read = |bytes: &[u8]| {
                match (pick.read)(bytes.to_vec().into()) {
                    ProseCommand::Interop(ambre_bus::interop::InteropRequest::Import(import)) => {
                        Some(import.format)
                    }
                    _ => None,
                }
                .expect("an import")
            };
            assert_eq!(read(docx), ImportFormat::Word);
            assert_eq!(read(b"<!doctype html><p>a</p>"), ImportFormat::Html);
            assert_eq!(read(b"# A title"), ImportFormat::Markdown);
        }
    };
    picked(handler.on_command(IMPORT));
    let actions = match handler.on_key(IMPORT, KeyTarget::Canvas) {
        KeyRoute::Run(actions) => Some(actions),
        KeyRoute::Yield => None,
    }
    .expect("the chord runs the entry");
    picked(actions);
}

/// `CHROME-214`, `CHROME-353`, `CHROME-355`: over a selection of text, the
/// page menu lists the clipboard, then bold, italic and the link. The comment
/// and clearing the formatting follow. Each row shows its icon and the chord
/// its command declares, and the note of a selection ends the menu. A caret
/// alone shows the clipboard, cut and copy disabled (`CHROME-358`). Its note
/// says that only the clipboard applies.
#[wasm_bindgen_test]
fn the_page_menu_lists_the_rows_of_the_mockup_and_ends_on_its_note() {
    use ambre_chrome::{MenuEntry, MenuNote};
    use ambre_prose::ui::commands as c;
    let entries = chrome::context_entries(chrome::MenuSelection::Text, None);
    let rows: Vec<Option<ambre_core::StaticKey<ambre_core::Commands>>> = entries
        .iter()
        .filter_map(|e| match e {
            MenuEntry::Item(item) => Some(Some(item.command())),
            MenuEntry::Separator => Some(None),
            MenuEntry::Note(_) => None,
        })
        .collect();
    assert_eq!(
        rows,
        [
            Some(c::CUT),
            Some(c::COPY),
            Some(c::PASTE),
            None,
            Some(c::BOLD),
            Some(c::ITALIC),
            Some(c::LINK),
            None,
            Some(c::COMMENT_SELECTION),
            Some(c::CLEAR_FORMATTING),
        ]
    );
    for entry in &entries {
        if let MenuEntry::Item(item) = entry {
            assert!(item.icon().is_some(), "{:?} has an icon", item.command());
            let declared = ambre_commands::find(c::COMMANDS, item.command())
                .and_then(ambre_commands::Command::chip);
            assert_eq!(item.shortcut(), declared, "{:?}", item.command());
        }
    }
    assert!(matches!(
        entries.last(),
        Some(MenuEntry::Note(MenuNote::AfterClipboard))
    ));

    let caret = chrome::context_entries(chrome::MenuSelection::Caret, None);
    let ids: Vec<_> = caret
        .iter()
        .filter_map(|e| match e {
            MenuEntry::Item(item) => Some((item.command(), item.availability())),
            _ => None,
        })
        .collect();
    let (off, on) = (
        ambre_chrome::Availability::Disabled,
        ambre_chrome::Availability::Enabled,
    );
    assert_eq!(ids, [(c::CUT, off), (c::COPY, off), (c::PASTE, on)]);
    assert!(matches!(
        caret.last(),
        Some(MenuEntry::Note(MenuNote::ClipboardOnly))
    ));
}

/// `PROSE-UI-349`: the lists and the indent steps are two joined groups on
/// one line, and the superscript and the subscript one joined group.
#[wasm_bindgen_test]
async fn the_lists_the_steps_and_the_scripts_join_their_icons() {
    use ambre_prose::ui::panel;
    let signals = ProseSignals::new();
    selection_with(signals, ambre_prose::message::SelectionValues::default());
    let root = mount_prose_panel(signals);
    leptos::task::tick().await;
    let groups = |selector: &str| {
        root.query_selector(selector)
            .unwrap()
            .expect("the control")
            .query_selector_all(".ambre-joined")
            .unwrap()
            .length()
    };
    let lists = ambre_chrome::commands::Reach::Property(panel::KIND).marker();
    let row = root
        .query_selector(&format!(".ambre-joined-row [data-reach=\"{lists}\"]"))
        .unwrap()
        .expect("a list in a joined row")
        .closest(".ambre-joined-row")
        .unwrap()
        .expect("the joined row");
    assert_eq!(row.query_selector_all(".ambre-joined").unwrap().length(), 2);
    let script = ambre_chrome::commands::Reach::Property(panel::SCRIPT).marker();
    assert_eq!(groups(&format!("[data-reach=\"{script}\"]")), 1);
}

/// `CHROME-573`, `CHROME-574`: the palette of Prose shows `/table` and
/// `/separator` on the two inserts of the slash menu. It shows `Ctrl+K K`
/// on Link, in the key cap where a chord sits.
#[wasm_bindgen_test]
fn the_palette_shows_the_slash_word_of_an_insert_and_the_two_steps_of_link() {
    use ambre_prose::ui::commands::{
        COMMANDS, INSERT_PICTURE, INSERT_SEPARATOR, INSERT_TABLE, LINK,
    };
    let owner = Owner::new();
    owner.set();
    let open = RwSignal::new(ambre_chrome::Openness::Open);
    let root = mount_in_container(move || {
        view! {
            <ambre_chrome::CommandPalette
                open=open
                table=COMMANDS
                on_command=Callback::new(move |_| {})
            />
        }
    });
    let chip_of = |id| {
        let title = ambre_commands::find(COMMANDS, id)
            .expect("declared")
            .title
            .en;
        let rows = root.query_selector_all(".ambre-palette-row").expect("rows");
        (0..rows.length())
            .filter_map(|i| rows.item(i))
            .filter_map(|n| n.dyn_into::<web_sys::Element>().ok())
            .find(|row| {
                row.query_selector(".ambre-palette-label")
                    .ok()
                    .flatten()
                    .and_then(|l| l.text_content())
                    .as_deref()
                    == Some(title)
            })
            .and_then(|row| row.query_selector(".ambre-palette-kbd").ok().flatten())
            .and_then(|chip| chip.text_content())
    };
    assert_eq!(chip_of(INSERT_TABLE).as_deref(), Some("/table"));
    assert_eq!(chip_of(INSERT_SEPARATOR).as_deref(), Some("/separator"));
    assert_eq!(chip_of(LINK).as_deref(), Some("Ctrl+K K"));
    assert_eq!(chip_of(INSERT_PICTURE), None, "no item of the menu yet");
    root.remove();
}

/// `CHROME-281`: each glyph the table of Prose declares resolves to its
/// asset. Each row of the palette then shows the glyph of its command,
/// `Import a file...` among them.
#[wasm_bindgen_test]
fn each_glyph_the_table_declares_resolves() {
    let lost: Vec<&str> = ambre_prose::ui::commands::COMMANDS
        .iter()
        .filter(|c| c.icon.is_some() && chrome::icon_of(c).is_none())
        .map(|c| c.title.en)
        .collect();
    assert!(lost.is_empty(), "no glyph for {lost:?}");
}

/// `PROSE-UI-391`: with a caret and no selection, the indents of the panel
/// read in the unit of the ruler, before any read of the marks.
#[wasm_bindgen_test]
async fn a_caret_reads_the_indents_in_the_unit_of_the_ruler() {
    use ambre_client_core::MeasureSystem;
    let signals = ProseSignals::new();
    signals.caret.set(Some(ambre_core::index::Pos::new(0)));
    let root = mount_prose_panel(signals);
    let unit = || {
        root.query_selector("[aria-label=\"Left indent\"] ~ .ambre-stepper-unit")
            .unwrap()
            .expect("the indent shows its unit")
            .text_content()
            .unwrap()
    };
    for (measure, word) in [
        (MeasureSystem::UsCustomary, "in"),
        (MeasureSystem::Metric, "cm"),
    ] {
        signals.ruler.update(|r| r.measure = measure);
        leptos::task::tick().await;
        assert_eq!(unit(), word, "{measure:?}");
    }
    root.remove();
}
