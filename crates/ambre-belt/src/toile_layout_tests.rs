//! A frame that lays out its content, from the panel and the keys.

use super::*;

/// A point of the first card of the row, and one of the second card. A new
/// board shows four board units on three pixels.
const SEATS: [(f64, f64); 2] = [(242.0, 180.0), (324.0, 180.0)];

/// A card as the panel shows it.
#[derive(Debug)]
struct Shown {
    x: f64,
    width: f64,
    takes_edits: bool,
}

/// Presses the card at `at`, then reads it from the panel.
async fn card_at(page: &Page, at: (f64, f64)) -> Shown {
    deselect(page).await;
    click(page, at).await;
    page.wait_announced("Rectangle").await;
    let read = page
        .browser
        .wait_for(
            "the place of the card",
            "const field = n => [...document.querySelectorAll('.ambre-ctx-panel input')] \
               .find(i => i.getAttribute('aria-label') === n); \
             const [x, w] = [field('X'), field('Width')]; \
             return x?.value && w?.value \
               ? [Number(x.value), Number(w.value), !x.matches(':disabled')] : null;",
            STEP,
        )
        .await;
    Shown {
        x: read[0].as_f64().expect("an abscissa"),
        width: read[1].as_f64().expect("a width"),
        takes_edits: read[2].as_bool().expect("a state"),
    }
}

/// `TOILE-UI-575`, `TOILE-UI-577`, `TOILE-UI-578`: a press on In a row lines
/// up the two cards of a frame, 16 apart. The panel then takes no edit of
/// their place. The right arrow swaps them and the left one swaps them back. Free
/// places leaves each card where it is and gives its place back to the user.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_frame_lines_up_its_cards_and_an_arrow_swaps_them() {
    const LEFT: &str = "\u{e012}";
    const RIGHT: &str = "\u{e014}";
    /// An empty part of the frame, under the row.
    const GROUND: (f64, f64) = (400.0, 380.0);
    let page = Page::new_document("toile").await;
    draw_rect(&page, (260.0, 220.0), (320.0, 260.0)).await;
    draw_rect(&page, (430.0, 300.0), (510.0, 340.0)).await;
    deselect(&page).await;
    page.browser.perform(json!([key("f")])).await;
    page.browser
        .wait_for(
            "the frame tool",
            "return document.getElementById('ambre-canvas').style.cursor === 'crosshair';",
            STEP,
        )
        .await;
    let (ox, oy) = page.canvas_origin().await;
    page.browser
        .perform(json!([drag(
            (ox + 200.0, oy + 150.0),
            (ox + 560.0, oy + 400.0),
            8
        )]))
        .await;
    page.wait_announced("Frame").await;

    press_entry(&page, PANEL, "In a row").await;
    let first = card_at(&page, SEATS[0]).await;
    let second = card_at(&page, SEATS[1]).await;
    let shown = format!("{first:?} {second:?}");
    assert!(
        (second.x - first.x - first.width - 16.0).abs() < 0.5,
        "{shown}"
    );
    assert!(!first.takes_edits && !second.takes_edits, "{shown}");

    // The narrow card goes to the end, then back to the head of the row.
    for (from, arrow, leads) in [
        (SEATS[0], RIGHT, second.width),
        (SEATS[1], LEFT, first.width),
    ] {
        card_at(&page, from).await;
        page.focus_canvas().await;
        page.browser.perform(json!([key(arrow)])).await;
        let deadline = std::time::Instant::now() + STEP;
        while (card_at(&page, SEATS[0]).await.width - leads).abs() > 0.5 {
            assert!(std::time::Instant::now() < deadline, "the order stays");
        }
    }

    deselect(&page).await;
    click(&page, GROUND).await;
    page.wait_announced("Frame").await;
    press_entry(&page, PANEL, "Free places").await;
    let deadline = std::time::Instant::now() + STEP;
    loop {
        let card = card_at(&page, SEATS[1]).await;
        assert!((card.x - second.x).abs() < 0.5, "the card moved: {card:?}");
        if card.takes_edits {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the frame keeps the place"
        );
    }
}
