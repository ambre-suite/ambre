use crate::page::{Page, STEP};
use crate::prose::tests::{click_page, type_text, wait_counted};

/// Waits until the element `selector` names reads `text`.
async fn wait_reads(page: &Page, selector: &str, text: &str) {
    page.browser
        .wait_for(
            &format!("{selector} to read {text:?}"),
            &format!(
                "const el = document.querySelector({selector:?}); \
                 return !!el && el.innerText.includes({text:?});"
            ),
            STEP,
        )
        .await;
}

/// `VERSION-005`, `VERSION-008`: in the served build, a member names a
/// version, reads it after an edit and restores it. The old state comes from
/// the versions module, which the converter thread loads on the first ask.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_saved_version_opens_and_comes_back() {
    let page = Page::new_document("prose").await;
    click_page(&page).await;
    type_text(&page, "One two three").await;
    wait_counted(&page, "3 words").await;
    page.command("Version history").await;
    page.press_on(".ambre-version-save").await;
    page.browser
        .wait_for(
            "the field of the name",
            "const f = document.activeElement; return !!f?.closest('.ambre-version-form');",
            STEP,
        )
        .await;
    page.type_keys("First draft\u{E007}").await;
    wait_reads(&page, "[data-version]", "First draft").await;

    // A press on the page puts the caret after its text.
    click_page(&page).await;
    type_text(&page, " four five").await;
    wait_counted(&page, "5 words").await;
    page.press_on("[data-version] .ambre-version-open").await;
    wait_reads(&page, ".ambre-version-header", "First draft").await;
    wait_reads(&page, ".ambre-version-header", "Read only").await;
    wait_counted(&page, "3 words").await;

    page.press_on(".ambre-version-restore").await;
    page.press_on(".ambre-version-confirm").await;
    page.browser
        .wait_for(
            "the document in place of its version",
            "return !document.querySelector('.ambre-version-header');",
            STEP,
        )
        .await;
    wait_counted(&page, "3 words").await;
}
