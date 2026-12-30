//! The version history of a document, from the presses of a real page. The
//! sheet stands for the three applications, whose shell is one.

use super::super::trame_page::Page;
use ambre_bus::{Role, VersionAnswer, VersionFailure, VersionList, VersionRequest};
use ambre_chrome::commands::ModifierKeys;
use ambre_core::id::{self, Document, Id};
use ambre_core::{Authored, DocVersion, DocVersionKind, Instant, Validated};
use wasm_bindgen::JsCast;
use wasm_bindgen_test::wasm_bindgen_test;

const ROWS: &str = ".ambre-version[data-version] b";
const DAY: u64 = 24 * 60 * 60 * 1_000;

/// A version marked `ago` milliseconds before now by Bruno, whom the page no
/// longer counts among its members.
fn version(name: Option<&str>, ago: u64) -> DocVersion {
    DocVersion {
        id: Id::mint(),
        at: Instant::<Authored>::new(js_sys::Date::now() as u64 - ago),
        kind: if name.is_some() {
            DocVersionKind::Saved
        } else {
            DocVersionKind::Automatic
        },
        name: name.map(|name| Validated::parse(name).unwrap()),
        by: None,
        author: Some(Validated::parse("Bruno").unwrap()),
    }
}

/// The page of a sheet whose Ambre menu opened the list of `versions`.
async fn listing(versions: &[DocVersion]) -> Page {
    let mut page = Page::with(&[(0, 0, "Rooms")]).await;
    page.press_on(".ambre-brand .ambre-header-menu-button")
        .await;
    page.press_on(".ambre-menu-history").await;
    assert_eq!(
        std::mem::take(&mut page.versions),
        [VersionRequest::Watch(VersionList::Shown)]
    );
    page.tell_version(VersionAnswer::Listed(versions.to_vec()))
        .await;
    page
}

/// Press the entry `class` of the menu of `version`.
async fn choose(page: &mut Page, version: Id<id::DocVersion>, class: &str) {
    let row = format!("[data-version=\"{version}\"]");
    page.press_on(&format!("{row} .ambre-header-menu-button"))
        .await;
    page.press_on(&format!("{row} .{class}")).await;
}

/// Press `version` in the list, and open it as the Logic thread does.
async fn open(page: &mut Page, version: Id<id::DocVersion>) -> Id<Document> {
    page.press_on(&format!("[data-version=\"{version}\"] .ambre-version-open"))
        .await;
    assert_eq!(
        std::mem::take(&mut page.versions),
        [VersionRequest::Open { version }]
    );
    let view = Id::<Document>::mint();
    page.read.clear();
    page.tell_version(VersionAnswer::Opened {
        version,
        outcome: Ok(view),
    })
    .await;
    view
}

fn shown(page: &Page, selector: &str) -> bool {
    page.all(selector).iter().any(|el| el.offset_width() > 0)
}

/// `CHROME-379`, `VERSION-019`: the entry of the Ambre menu puts the list in
/// the place of the context panel, by day. The close, the panel chord and a
/// command of the panel each give the place back.
#[wasm_bindgen_test]
async fn the_ambre_menu_opens_the_version_history() {
    let versions = [
        version(None, 0),
        version(Some("Sent to the customer"), 60_000),
        version(Some("First draft"), 40 * DAY),
    ];
    let mut page = listing(&versions).await;
    assert_eq!(
        page.texts(ROWS),
        ["Automatic version", "Sent to the customer", "First draft"]
    );
    let days = page.texts(".ambre-version-day");
    assert_eq!(days[0], "Today");
    assert_ne!(days.last().unwrap(), "Today");
    assert_eq!(page.all(".ambre-version-day")[0].tag_name(), "H3");
    let detail = page.texts(".ambre-version[data-version] small").remove(1);
    assert!(detail.ends_with(", Bruno"), "{detail}");
    page.press_on(".ambre-version-named input").await;
    assert_eq!(page.texts(ROWS), ["Sent to the customer", "First draft"]);

    page.press_on(".ambre-version-close").await;
    assert!(page.all(".ambre-versions").is_empty());
    assert_eq!(
        std::mem::take(&mut page.versions),
        [VersionRequest::Watch(VersionList::Hidden)]
    );
    // The palette lists it, and the chord of the panel gives the place back.
    page.choose_in_palette("Version history").await;
    assert_eq!(page.all(".ambre-versions").len(), 1);
    let panel = page.el(".ambre-ctx-panel:not(.ambre-versions)");
    let fold = panel.get_attribute("data-fold");
    page.press_key(".", ModifierKeys::PRIMARY).await;
    assert!(page.all(".ambre-versions").is_empty());
    assert_eq!(panel.get_attribute("data-fold"), fold, "as it was");
    page.choose_in_palette("Version history").await;
    ambre_chrome::show_panel();
    page.settle().await;
    assert!(page.all(".ambre-versions").is_empty());
}

/// `VERSION-022`: the button and the menu of a version open the form that
/// names it, from the keyboard too.
#[wasm_bindgen_test]
async fn a_member_names_a_version() {
    let automatic = version(None, 0);
    let mut page = listing(std::slice::from_ref(&automatic)).await;
    page.press_on(".ambre-version-save").await;
    let field = page.el(".ambre-version-form input");
    let save = |page: &Page| -> web_sys::HtmlButtonElement {
        page.el(".ambre-version-form button[type=submit]")
            .unchecked_into()
    };
    assert!(save(&page).disabled(), "no name yet");
    page.type_in(".ambre-version-form input", "Sent").await;
    assert!(!save(&page).disabled());
    save(&page).click();
    page.settle().await;
    let name = Validated::parse("Sent").unwrap();
    assert_eq!(
        std::mem::take(&mut page.versions),
        [VersionRequest::Save { name }]
    );
    assert!(
        page.texts(".ambre-toast-message")
            .contains(&"Version saved".to_owned())
    );
    assert!(!field.is_connected());

    choose(&mut page, automatic.id, "ambre-version-rename").await;
    let field = page.el(".ambre-version-form input");
    let _ = page
        .press_key_on(&field, "Escape", ModifierKeys::NONE)
        .await;
    assert!(page.all(".ambre-version-form").is_empty());
    assert_eq!(page.all(".ambre-versions").len(), 1, "the list stays");
    choose(&mut page, automatic.id, "ambre-version-rename").await;
    page.type_in(".ambre-version-form input", "Signed").await;
    save(&page).click();
    page.settle().await;
    let name = Validated::parse("Signed").unwrap();
    assert_eq!(
        page.versions,
        [VersionRequest::Rename {
            version: automatic.id,
            name
        }]
    );
}

/// `VERSION-010`: a named version leaves the list from its menu, and comes
/// back from the notice. An automatic one offers no delete.
#[wasm_bindgen_test]
async fn a_member_deletes_a_version_and_takes_it_back() {
    let versions = [version(None, 0), version(Some("Sent"), 0)];
    let mut page = listing(&versions).await;
    let version = versions[1].id;
    let automatic = format!("[data-version=\"{}\"]", versions[0].id);
    page.press_on(&format!("{automatic} .ambre-header-menu-button"))
        .await;
    assert_eq!(
        page.texts(&format!("{automatic} [role=menuitem]")),
        ["Name this version", "Make a copy"]
    );
    page.press_on(&format!("{automatic} .ambre-version-copy"))
        .await;
    page.versions.clear();
    choose(&mut page, version, "ambre-version-delete").await;
    assert_eq!(
        std::mem::take(&mut page.versions).last(),
        Some(&VersionRequest::Delete { version })
    );
    page.press_labelled(".ambre-toast-action", "Undo").await;
    assert_eq!(page.versions, [VersionRequest::PutBack { version }]);
}

/// `VERSION-005`, `VERSION-007`: the page of an open version names it, reads
/// only and shows it on the canvas. Back shows the document, which its user
/// writes again.
#[wasm_bindgen_test]
async fn an_open_version_reads_only() {
    let listed = version(Some("Sent"), 0);
    let mut page = listing(std::slice::from_ref(&listed)).await;
    let view = open(&mut page, listed.id).await;
    assert_eq!(page.read, [view], "the canvas reads the version");
    assert_eq!(std::mem::take(&mut page.versions), [VersionRequest::Show]);
    assert_eq!(page.texts(".ambre-version-header b"), ["Sent"]);
    let detail = page.texts(".ambre-version-header small").remove(0);
    assert!(
        detail.starts_with("Today, ") && detail.ends_with(", Bruno. Read only."),
        "{detail}"
    );
    assert!(page.all(".ambre-doc-name").is_empty());
    assert!(page.all(".ambre-creation-bar").is_empty());
    page.sent.clear();
    page.press_key("a", ModifierKeys::NONE).await;
    page.press_key("Delete", ModifierKeys::NONE).await;
    assert!(page.writes().is_empty());
    assert_eq!(page.text(0, 0), "Rooms");

    page.read.clear();
    page.press_on(".ambre-version-back").await;
    assert_eq!(page.versions, [VersionRequest::Close]);
    assert_eq!(page.read, [page.document_id()]);
    assert_eq!(page.all(".ambre-doc-name").len(), 1);
    assert_eq!(page.all(".ambre-creation-bar").len(), 1);
    assert_eq!(page.all(".ambre-versions").len(), 1, "the list stays");
}

/// `VERSION-008`, `VERSION-011`: the restore asks first. Its notice takes it
/// back.
#[wasm_bindgen_test]
async fn a_member_restores_a_version_and_takes_it_back() {
    let listed = version(Some("Sent"), 0);
    let mut page = listing(std::slice::from_ref(&listed)).await;
    open(&mut page, listed.id).await;
    page.versions.clear();
    page.press_on(".ambre-version-header .ambre-version-restore")
        .await;
    assert_eq!(page.texts("dialog[open] h3"), ["Restore \"Sent\"?"]);
    page.press_labelled("dialog[open] button", "Cancel").await;
    assert!(page.versions.is_empty());
    page.press_on(".ambre-version-header .ambre-version-restore")
        .await;
    page.press_on("dialog[open] .ambre-version-confirm").await;
    assert_eq!(
        std::mem::take(&mut page.versions),
        [VersionRequest::Restore]
    );
    page.tell_version(VersionAnswer::Restored(Ok(()))).await;
    assert_eq!(std::mem::take(&mut page.versions), [VersionRequest::Close]);
    assert!(page.all(".ambre-version-header").is_empty());
    page.press_labelled(".ambre-toast-action", "Undo").await;
    assert_eq!(page.versions, [VersionRequest::UndoRestore]);
}

/// `VERSION-004`: a viewer opens and copies a version, and no control of
/// theirs changes the list or the document.
#[wasm_bindgen_test]
async fn a_viewer_reads_and_copies() {
    let listed = version(Some("Sent"), 0);
    let mut page = listing(std::slice::from_ref(&listed)).await;
    page.give_role(Role::Viewer).await;
    assert!(page.all(".ambre-version-save").is_empty());
    let row = format!("[data-version=\"{}\"]", listed.id);
    page.press_on(&format!("{row} .ambre-header-menu-button"))
        .await;
    assert_eq!(
        page.texts(&format!("{row} [role=menuitem]")),
        ["Make a copy"]
    );
    page.press_on(&format!("{row} .ambre-version-copy")).await;
    let copied = Id::<Document>::mint();
    page.versions.clear();
    page.tell_version(VersionAnswer::Opened {
        version: listed.id,
        outcome: Ok(copied),
    })
    .await;
    assert_eq!(page.copied, [copied]);
    assert_eq!(std::mem::take(&mut page.versions), [VersionRequest::Close]);
    let view = open(&mut page, listed.id).await;
    assert!(page.all(".ambre-version-restore").is_empty());
    page.press_on(".ambre-version-header .ambre-version-copy-open")
        .await;
    assert_eq!(page.copied, [copied, view]);
    // An editor again, behind the version: the document waits for them.
    page.give_role(Role::Editor).await;
    assert!(shown(&page, ".ambre-version-header .ambre-version-restore"));
    assert!(page.all(".ambre-creation-bar").is_empty());
}

/// `VERSION-006`: a version that does not open says why in the list.
#[wasm_bindgen_test]
async fn a_version_that_does_not_open_says_so() {
    let listed = version(None, 0);
    let mut page = listing(std::slice::from_ref(&listed)).await;
    let version = listed.id;
    page.press_on(&format!("[data-version=\"{version}\"] .ambre-version-open"))
        .await;
    page.tell_version(VersionAnswer::Opened {
        version,
        outcome: Err(VersionFailure::NotFetched),
    })
    .await;
    assert_eq!(
        page.texts(".ambre-version-trouble"),
        ["Connect once to open old versions."]
    );
    assert_eq!(page.all(".ambre-doc-name").len(), 1);
}
