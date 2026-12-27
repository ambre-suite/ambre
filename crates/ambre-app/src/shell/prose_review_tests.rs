//! The review of a text document, from the press to the document.

use super::prose_page::Page;
use ambre_bus::Role;
use ambre_chrome::commands::ModifierKeys;
use ambre_core::id::{Id, User};
use ambre_core::index::{Pos, Span};
use ambre_core::{
    Authored, DisplayName, FixedBytes, Instant, PeerId, SessionNonce, ThreadState, Validated,
};
use ambre_prose::logic::ProseState;
use ambre_prose::message::{CommentThread, DocChar, ProseCommand};
use leptos::prelude::GetUntracked as _;
use wasm_bindgen_test::wasm_bindgen_test;

const NONE: ambre_core::Flags<ModifierKeys> = ModifierKeys::NONE;
const PRIMARY: ambre_core::Flags<ModifierKeys> = ModifierKeys::PRIMARY;
const PANEL: &str = ".ambre-ctx-panel";
const BUTTON: &str = ".ambre-ctx-head .ambre-review-button";
const CARD: &str = ".ambre-review-thread";
const WORDS: &str = ".ambre-review-thread .ambre-review-text";
const TAB: &str = ".ambre-review [role='radio']";
const ACT: &str = ".ambre-review-thread .ambre-action";
const FIELD: &str = ".ambre-review-thread input";
const MORE: &str = ".ambre-review-thread [aria-label='More']";

fn now() -> Instant<Authored> {
    Instant::<Authored>::new(1_000)
}

/// Hand the page what Bob, another member, does in the document.
async fn bob(page: &mut Page, commands: Vec<ProseCommand>) {
    let peer = PeerId::new(3);
    let user = Id::<User>::from_bytes([3; 16]);
    let mut state = ProseState::with_peer(peer).expect("a document");
    state
        .import_snapshot(&page.state.export_snapshot())
        .expect("the document opens");
    state.set_user_id(user);
    state.set_display_name(Validated::<DisplayName>::parse("Bob").expect("a name"));
    for command in commands {
        state.handle_view_command(command);
    }
    let nonce = FixedBytes::<SessionNonce>::from_array([0; 16]);
    page.state.admit_signer(peer, Some(user), nonce);
    let update = state.export_snapshot();
    let mut events = page.state.import_snapshot(&update).expect("it merges");
    // The lists that name an author come once Sync vouched for them.
    events.extend(page.state.authored_lists());
    page.answer(events);
    page.settle().await;
}

/// Bob comments `text` on the first `end` characters of paragraph `at`.
fn comment(page: &Page, at: usize, end: u32, text: &str) -> ProseCommand {
    ProseCommand::AddComment {
        block_id: page.state.root_blocks()[at],
        range: Span::new(Pos::<DocChar>::ZERO, Pos::<DocChar>::new(end)),
        text: text.to_owned(),
        now: now(),
    }
}

fn threads(page: &Page) -> Vec<CommentThread> {
    page.state.comments()
}

/// A page with two threads of Bob, the lower paragraph first, and its review.
async fn reviewed() -> Page {
    let mut page = Page::with(&["Red card", "Nine o'clock"]).await;
    let asks = vec![
        comment(&page, 2, 4, "Or half past?"),
        comment(&page, 1, 3, "Always?"),
    ];
    bob(&mut page, asks).await;
    page.press_on(BUTTON).await;
    page
}

/// Answer the first thread.
async fn reply(page: &mut Page, text: &str) {
    page.type_in(FIELD, text).await;
    page.press_key_in(FIELD, "Enter", NONE).await;
}

/// `PROSE-UI-663`, `PROSE-UI-660`: the button of the panel counts the open
/// threads. It shows them in the order of the text and brings the sections
/// back.
#[wasm_bindgen_test]
async fn the_button_shows_the_review_and_hides_it() {
    let mut page = reviewed().await;
    assert_eq!(page.texts(&format!("{BUTTON} .ambre-review-count")), ["2"]);
    assert_eq!(page.texts(WORDS), ["Always?", "Or half past?"]);
    let head = page.texts(".ambre-ctx-head").join(" ");
    assert!(
        head.contains("Review") && head.contains("1 person"),
        "{head}"
    );
    page.press_on(BUTTON).await;
    assert_eq!(page.count(CARD), 0);
    page.choose_in_palette("Show the review").await;
    assert_eq!(page.count(CARD), 2);
    // A command whose answer is a section closes the review.
    page.choose_in_palette("Page setup").await;
    assert_eq!(page.count(CARD), 0);
}

/// `PROSE-FEAT-188`: the comment of the format bar opens a field over the
/// selected text, and Enter opens a thread on it, which the review counts.
#[wasm_bindgen_test]
async fn a_comment_from_the_format_bar_opens_a_thread() {
    const PROMPT: &str = ".ambre-format-prompt";
    let mut page = Page::with(&["Red card"]).await;
    page.press_key("Home", PRIMARY).await;
    page.press_key("ArrowDown", NONE).await;
    for _ in 0..3 {
        page.press_key("ArrowRight", ModifierKeys::SHIFT).await;
    }
    page.press_on(".ambre-prose-format-bar [aria-label^='Comment']")
        .await;
    page.type_in(PROMPT, "Always?").await;
    page.press_key_in(PROMPT, "Enter", NONE).await;
    page.press_on(BUTTON).await;
    assert_eq!(page.texts(WORDS), ["Always?"]);
    let thread = threads(&page).remove(0);
    let marked = (thread.anchor_start.get(), thread.anchor_end.get());
    assert_eq!(marked, (0, 3));
}

/// `PROSE-UI-231`: Bob writes in another thread and above, and the field of
/// the user keeps its text and the keyboard. Enter posts it.
#[wasm_bindgen_test]
async fn a_reply_being_typed_survives_its_thread_moving() {
    let mut page = reviewed().await;
    let second = page.all(FIELD).remove(1);
    second.focus().expect("the field takes the keyboard");
    page.type_in(&format!("{CARD} + {CARD} input"), "Half past")
        .await;
    let first = threads(&page)[0].clone();
    let ask = ProseCommand::ReplyToComment {
        comment_id: first.comment_id,
        text: "Yes".to_owned(),
        now: now(),
    };
    bob(&mut page, vec![ask]).await;
    assert_eq!(page.count(WORDS), 3);
    let after = page.all(FIELD).remove(1);
    assert!(after.is_same_node(Some(&second)), "the card is drawn again");
    assert_eq!(
        leptos::prelude::document().active_element().as_ref(),
        Some(second.as_ref())
    );
    page.press_key_in(&format!("{CARD} + {CARD} input"), "Enter", NONE)
        .await;
    let texts = page.texts(WORDS);
    assert!(texts.contains(&"Half past".to_owned()), "{texts:?}");
}

/// `PROSE-UI-232`: Bob resolves the thread a reply is typed in. The view
/// keeps the text and says why, until the user dismisses it.
#[wasm_bindgen_test]
async fn a_reply_that_was_not_posted_is_kept() {
    let mut page = reviewed().await;
    page.type_in(FIELD, "Not always").await;
    let open = page.texts(WORDS);
    let comment_id = threads(&page)
        .iter()
        .find(|thread| thread.replies[0].text == open[0])
        .expect("the first thread")
        .comment_id;
    bob(&mut page, vec![ProseCommand::ResolveComment { comment_id }]).await;
    const KEPT: &str = ".ambre-review-ask[role='status']";
    let kept = page.texts(KEPT).join(" ");
    assert!(
        kept.contains("not posted") && kept.contains("Not always"),
        "{kept}"
    );
    page.press_labelled(&format!("{KEPT} button"), "Dismiss")
        .await;
    assert_eq!(page.count(KEPT), 0);
}

/// `PROSE-UI-665`, `PROSE-UI-657`, `PROSE-UI-658`, `PROSE-FEAT-506`: Resolve
/// takes a thread to its own list, which says who resolved it, and Reopen
/// brings it back. With every thread resolved, nothing is left to review.
#[wasm_bindgen_test]
async fn a_thread_is_resolved_and_reopened_from_its_list() {
    let mut page = reviewed().await;
    page.press_labelled(ACT, "Resolve").await;
    assert_eq!(page.texts(WORDS), ["Or half past?"]);
    page.press_labelled(ACT, "Resolve").await;
    let panel = page.texts(PANEL).join(" ");
    assert!(panel.contains("Nothing to review"), "{panel}");
    page.press_labelled(TAB, "Resolved 2").await;
    let lines = page.texts(".ambre-review-thread .ambre-review-line");
    assert_eq!(lines, ["Resolved by you", "Resolved by you"]);
    page.press_labelled(ACT, "Reopen").await;
    assert_eq!(page.texts(WORDS), ["Or half past?"]);
    let open = threads(&page)
        .iter()
        .filter(|t| t.resolved == ThreadState::Open)
        .count();
    assert_eq!(open, 1);
}

/// `PROSE-UI-667`, `PROSE-UI-684`: the author edits their reply in place, from
/// its menu, and the message then says so.
/// The menu of a message of Bob offers no edit.
#[wasm_bindgen_test]
async fn the_author_edits_their_reply() {
    const EDITED: &str = ".ambre-review-message .ambre-review-edited";
    const MENU: &str = ".ambre-review-menu button";
    let mut page = reviewed().await;
    reply(&mut page, "Allways red").await;
    page.press_on(MORE).await;
    assert_eq!(page.texts(MENU), ["Delete the thread"]);
    let mine = page.all(MORE).remove(1);
    mine.click();
    page.settle().await;
    assert_eq!(
        page.texts(MENU),
        ["Edit", "Delete this message", "Delete the thread"]
    );
    page.press_labelled(MENU, "Edit").await;
    assert_eq!(page.count(EDITED), 0, "nobody corrected a message yet");
    page.type_in(".ambre-review-edit input", "Always red").await;
    page.press_labelled(ACT, "Save").await;
    assert_eq!(page.texts(WORDS)[1], "Always red");
    assert_eq!(page.texts(EDITED), ["edited"], "the corrected one alone");
    let marked = page.all(".ambre-review-message").remove(1);
    assert_eq!(
        marked
            .query_selector_all(".ambre-review-edited")
            .map(|m| m.length()),
        Ok(1)
    );
    let texts: Vec<_> = threads(&page)
        .into_iter()
        .flat_map(|t| t.replies)
        .map(|r| r.text)
        .collect();
    assert!(texts.contains(&"Always red".to_owned()), "{texts:?}");
}

/// `PROSE-UI-666`, `PROSE-UI-661`: a deletion asks once. Keep and Escape write nothing, and
/// Delete takes the message, then the thread.
#[wasm_bindgen_test]
async fn a_message_and_a_thread_are_deleted_after_one_question() {
    const MENU: &str = ".ambre-review-menu button";
    let mut page = reviewed().await;
    reply(&mut page, "Oops").await;
    for (entry, at, left) in [("Delete this message", 1, 2), ("Delete the thread", 0, 1)] {
        for answer in ["Keep", "Escape", "Delete"] {
            let more = page.all(MORE).remove(at);
            more.click();
            page.settle().await;
            page.press_labelled(MENU, entry).await;
            assert_eq!(page.count(".ambre-review-ask"), 1);
            page.sent.clear();
            if answer == "Escape" {
                page.press_key_in(".ambre-review-ask button", answer, NONE)
                    .await;
            } else {
                page.press_labelled(".ambre-review-ask button", answer)
                    .await;
            }
            assert_eq!(page.count(".ambre-review-ask"), 0);
            assert_eq!(page.sent.is_empty(), answer != "Delete", "{answer}");
        }
        assert_eq!(page.count(WORDS), left, "{entry}");
    }
    assert_eq!(threads(&page).len(), 1);
}

/// `PROSE-UI-664`: one press accepts every suggested change, and one rejects
/// them. The section leaves with the last change.
#[wasm_bindgen_test]
async fn one_press_decides_every_change() {
    for (label, text) in [("Accept all", "Hello you"), ("Reject all", "Hello")] {
        let mut page = Page::with(&["Hello"]).await;
        page.choose_in_palette("Suggest changes").await;
        page.press_key("End", PRIMARY).await;
        page.write(" you").await;
        // The list of the changes waits for a pause of the typing.
        super::page::wait(700).await;
        page.settle_later().await;
        page.press_on(BUTTON).await;
        page.press_labelled(".ambre-ctx-section .ambre-action", label)
            .await;
        assert_eq!(page.text(), text, "{label}");
        let panel = page.texts(PANEL).join(" ");
        assert!(panel.contains("Nothing to review"), "{panel}");
        assert!(!panel.contains("Suggested changes"), "{panel}");
    }
}

/// `PROSE-UI-665`: a thread whose text is gone has its own list, and leaves
/// the document from it.
#[wasm_bindgen_test]
async fn a_thread_with_no_text_has_its_list() {
    let mut page = Page::with(&["Red card"]).await;
    let ask = comment(&page, 1, 8, "Always?");
    bob(&mut page, vec![ask]).await;
    page.press_on(BUTTON).await;
    page.press_key("Home", PRIMARY).await;
    page.press_key("End", ModifierKeys::PRIMARY.with(ModifierKeys::SHIFT))
        .await;
    page.press_key("Backspace", NONE).await;
    super::page::wait(700).await;
    page.settle_later().await;
    page.press_labelled(TAB, "Text deleted 1").await;
    let card = page.texts(CARD).join(" ");
    assert!(card.contains("The commented text was deleted"), "{card}");
    page.press_labelled(ACT, "Delete the thread").await;
    page.press_labelled(".ambre-review-ask button", "Delete")
        .await;
    assert_eq!(threads(&page), []);
}

/// `PROSE-UI-662`: a reader reads the review, and gets no
/// control that writes.
#[wasm_bindgen_test]
async fn a_reader_reads_the_review() {
    let mut page = reviewed().await;
    page.give_role(Role::Viewer).await;
    assert_eq!(page.count(WORDS), 2);
    assert_eq!((page.count(ACT), page.count(FIELD)), (0, 0));
    assert_eq!(page.count(MORE), 0);
    assert_eq!(page.prose.review.get_untracked().people().get(), 1);
}

/// `PROSE-UI-659`: a press on a thread brings its words into the window, and
/// sends no edit.
#[wasm_bindgen_test]
async fn a_press_on_a_thread_goes_to_its_words() {
    let lines: Vec<_> = (0..120).map(|n| format!("Line {n}")).collect();
    let lines: Vec<_> = lines.iter().map(String::as_str).collect();
    let mut page = Page::with(&lines).await;
    let ask = comment(&page, 110, 4, "Which one?");
    bob(&mut page, vec![ask]).await;
    page.press_on(BUTTON).await;
    let top = |page: &Page| page.view(|view| view.state().viewport.scroll_y.get());
    let before = top(&page);
    page.sent.clear();
    page.press_on(".ambre-review-words").await;
    assert!(top(&page) > before + 100.0, "the page did not move");
    let wrote = |c: &ProseCommand| {
        !matches!(
            c,
            ProseCommand::ShowBlock { .. } | ProseCommand::ShowPages { .. }
        )
    };
    assert!(!page.sent.iter().any(wrote), "{:?}", page.sent);
}
