// ambre-app/src/shell/phone_sheets_tests.rs
//
// Browser-tier tests of the phone sheets of Prose, Trame and Toile, under the
// shell stylesheet. They hold the held panel, the insert button, the pinch
// chip, the Insert sheet and the quick sheet. Each test mounts the surfaces
// of the page into an iframe of the width it reads.

use ambre_bus::DocType;
use ambre_chrome::commands::Reach;
use ambre_chrome::{
    AppShell, CanvasOverlay, ContextPanel, ContextRegion, Fold, Header, PanelContent, PanelPrefs,
    PanelSection, PanelWidth, PhoneSheet, QuickEntry, Selection, Toolbar,
};
use ambre_core::{Commands, StaticKey};
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use wasm_bindgen_test::wasm_bindgen_test;

use super::prose_phone::{laid_out, styled_frame};

/// The signals a mounted page hands its phone surfaces, which a test drives.
pub(super) struct Page {
    frame: web_sys::HtmlIFrameElement,
    pub(super) inner: web_sys::Document,
    pub(super) selection: RwSignal<Selection>,
    pub(super) sheet: RwSignal<PhoneSheet>,
    /// The line that heads the sheet, none at first.
    lead: RwSignal<Option<String>>,
    ran: RwSignal<Option<StaticKey<Commands>>>,
    tool: RwSignal<ambre_toile::ui::Tool>,
    /// What the panel and the bar of the board show.
    pub(super) board: RwSignal<Option<ambre_toile::ui::style::StyleModel>>,
    _handle: super::test_mount::Mounted,
}

impl Page {
    /// The element `selector` names, or a panic naming it.
    pub(super) fn el(&self, selector: &str) -> web_sys::HtmlElement {
        self.inner
            .query_selector(selector)
            .unwrap()
            .unwrap_or_else(|| panic!("no {selector}"))
            .dyn_into()
            .unwrap()
    }

    /// Whether `selector` takes a box.
    pub(super) fn shown(&self, selector: &str) -> bool {
        laid_out(&self.frame, &self.inner, selector)
    }

    /// The trimmed text of each element `selector` names, in order.
    fn texts(&self, selector: &str) -> Vec<String> {
        let nodes = self.inner.query_selector_all(selector).unwrap();
        (0..nodes.length())
            .filter_map(|i| nodes.item(i))
            .map(|n| n.text_content().unwrap_or_default().trim().to_owned())
            .collect()
    }

    /// The `data-reach` of each element `selector` names, in order.
    fn reaches(&self, selector: &str) -> Vec<String> {
        let nodes = self.inner.query_selector_all(selector).unwrap();
        (0..nodes.length())
            .filter_map(|i| nodes.item(i))
            .filter_map(|n| n.dyn_into::<web_sys::Element>().ok())
            .filter_map(|el| el.get_attribute("data-reach"))
            .collect()
    }
}

impl Drop for Page {
    fn drop(&mut self) {
        self.frame.remove();
    }
}

/// Assert that the sheet of the panel takes `share` of the content under the
/// header, as the mockup draws it for its state (`CHROME-167`).
fn assert_sheet_height(p: &Page, share: f64, kind: DocType) {
    let header = p.el(".ambre-header").get_bounding_client_rect().bottom();
    let height = p.el(".ambre-ctx-panel").get_bounding_client_rect().height();
    let expected = (super::prose_phone::HEIGHT - header) * share;
    assert!(
        (height - expected).abs() < 1.0,
        "{kind:?}: the sheet is {height} px high for {expected} px"
    );
}

/// The page of `kind` in a frame of `width` pixels, as the shell mounts it.
/// It holds the panel back, and lays out the creation bar and the phone
/// surfaces. `quick` lists the entries of the quick sheet of Trame and Toile.
pub(super) async fn page(kind: DocType, width: u32, quick: Option<Vec<QuickEntry>>) -> Page {
    let (frame, inner) = styled_frame(width);
    let selection = RwSignal::new(Selection::Empty);
    let sheet = RwSignal::new(PhoneSheet::Closed);
    let lead = RwSignal::new(None::<String>);
    let ran = RwSignal::new(None::<StaticKey<Commands>>);
    let tool = RwSignal::new(ambre_toile::ui::Tool::Select);
    let board = RwSignal::new(None);
    let cover = RwSignal::new(ambre_client_core::cover::Cover::default());
    let prefs = PanelPrefs::new(
        ambre_chrome::DockSide::default(),
        PanelWidth::DEFAULT,
        Fold::Open,
    );
    let content = PanelContent {
        title: Signal::stored("Cells".to_owned()),
        subtitle: Signal::stored("B2:D5 \u{b7} 12 cells".to_owned()),
        sections: Signal::stored(vec![PanelSection::new(
            StaticKey::new("t.cells"),
            "Cells",
            icondata::MdiViewDashboardOutline,
            || view! { <p>"Fill"</p> }.into_any(),
        )]),
        aside: None,
    };
    let on_command = Callback::new(move |id| ran.set(Some(id)));
    let handle = super::test_mount::mount_owned(inner.body().unwrap(), move || {
        // The surfaces are built under the owner of the mount, so its drop
        // cleans their listeners.
        let surfaces = super::app_root::phone_surfaces(super::app_root::PhoneSurfaces {
            kind,
            selection: selection.into(),
            sheet,
            content,
            on_command,
            tool,
            board,
            prose: ambre_prose::chrome::ProseSignals::new(),
            prose_zoom: RwSignal::new(ambre_core::Scale::ONE),
            board_zoom: RwSignal::new(ambre_core::Scale::ONE),
            quick: quick.map(Signal::stored),
        });
        view! {
            <AppShell rows=ambre_chrome::ShellRows {
                toolbar: ambre_chrome::RowShown::Absent,
                formula_bar: ambre_chrome::RowShown::Absent,
                tabs: ambre_chrome::RowShown::Absent,
            }>
                <Header slot>"Ambre"</Header>
                <Toolbar slot>""</Toolbar>
                <ContextRegion slot>
                    <ContextPanel
                        prefs=prefs
                        title=content.title
                        subtitle=content.subtitle
                        sections=content.sections
                        cover=cover
                        sheet=Some(sheet)
                        lead=lead
                    />
                </ContextRegion>
                <CanvasOverlay slot>
                    {super::app_root::creation_bar(kind, tool, on_command, cover)}
                    {surfaces.run()}
                </CanvasOverlay>
            </AppShell>
        }
        .into_any()
    });
    leptos::task::tick().await;
    Page {
        frame,
        inner,
        selection,
        sheet,
        lead,
        ran,
        tool,
        board,
        _handle: handle,
    }
}

/// `CHROME-481`: on a phone, the date the relay deletes the document heads
/// its document sheet, over the sections. A selection sheet and a wider
/// window show none of it.
#[wasm_bindgen_test]
async fn the_document_sheet_of_a_phone_opens_on_the_expiry() {
    let words = "Kept until 8\u{a0}Jan\u{a0}2027: this instance deletes a document 30 days after its creation.";
    let p = page(DocType::Trame, 370, None).await;
    p.lead.set(Some(words.to_owned()));
    ambre_chrome::show_panel();
    leptos::task::tick().await;
    assert_eq!(p.sheet.get_untracked(), PhoneSheet::Document);
    assert!(p.shown(".ambre-ctx-lead"), "the document sheet states it");
    assert_eq!(p.texts(".ambre-ctx-lead"), [words]);
    let lead = p.el(".ambre-ctx-lead").get_bounding_client_rect();
    let head = p.el(".ambre-ctx-head").get_bounding_client_rect();
    let sections = p.el(".ambre-ctx-sections").get_bounding_client_rect();
    assert!(
        lead.top() >= head.bottom() - 0.5,
        "under the head of the sheet"
    );
    assert!(lead.bottom() <= sections.top() + 0.5, "over the sections");
    p.sheet.set(PhoneSheet::Selection);
    leptos::task::tick().await;
    assert!(
        !p.shown(".ambre-ctx-lead"),
        "a selection sheet leaves it out"
    );
    drop(p);

    let desk = page(DocType::Trame, 800, None).await;
    desk.lead.set(Some(words.to_owned()));
    leptos::task::tick().await;
    assert!(desk.shown(".ambre-ctx-panel"));
    assert!(
        !desk.shown(".ambre-ctx-lead"),
        "a wider window shows the chip instead"
    );
    drop(desk);

    // The header of a phone shows the chip inside the warning window alone,
    // as the days left.
    let (frame, inner) = styled_frame(370);
    let now = js_sys::Date::now() as u64;
    let day = 86_400_000_u64;
    let month = ambre_core::TimeSpan::<ambre_core::Sec>::new(30 * 86_400);
    let chip = move |expires: u64| {
        crate::limits::chip_view(
            ambre_core::Instant::<ambre_core::Relayed>::new(expires),
            month,
            crate::limits::ChipPlace::Header,
        )
    };
    let _mounted = super::test_mount::mount_owned(inner.body().unwrap(), move || {
        view! { <header class="ambre-header">{chip(now + 20 * day)}{chip(now + 3 * day - 60_000)}</header> }
    });
    leptos::task::tick().await;
    assert!(
        !laid_out(&frame, &inner, ".ambre-expiry:not(.ambre-expiry-soon)"),
        "no date on a phone"
    );
    assert!(
        laid_out(&frame, &inner, ".ambre-expiry-soon"),
        "the days left show"
    );
    assert!(!laid_out(
        &frame,
        &inner,
        ".ambre-expiry-soon .ambre-expiry-lead"
    ));
    frame.remove();
}

/// `CHROME-628`: on a phone, the sheet of the document heads its title
/// alone, and the sheet of the selection keeps its line under the title.
#[wasm_bindgen_test]
async fn the_document_sheet_heads_its_title_alone() {
    let p = page(DocType::Trame, 370, None).await;
    ambre_chrome::show_panel();
    leptos::task::tick().await;
    assert_eq!(p.sheet.get_untracked(), PhoneSheet::Document);
    assert!(p.shown(".ambre-ctx-title"), "the title heads the sheet");
    assert!(
        !p.shown(".ambre-ctx-subtitle"),
        "the document sheet shows no line under its title"
    );
    p.sheet.set(PhoneSheet::Selection);
    leptos::task::tick().await;
    assert!(
        p.shown(".ambre-ctx-subtitle"),
        "the selection sheet keeps its line"
    );
    drop(p);
}

/// `CHROME-470`, `CHROME-471`, `CHROME-472`, `CHROME-476`: on a phone, a page
/// with nothing selected shows no panel and no creation bar. It shows the
/// insert button, 52 px square and 16 px from the right edge, and the pinch
/// chip in Prose and Toile alone. A request opens the sheet of the panel,
/// with its grab bar. Its scrim starts under the header, and a press of the
/// scrim closes the sheet. A wider window keeps the panel and the
/// creation bar, and shows none of the phone surfaces.
#[wasm_bindgen_test]
async fn a_phone_page_holds_its_panel_and_shows_the_insert_button() {
    for kind in [DocType::Prose, DocType::Trame, DocType::Toile] {
        let desk = page(kind, 800, None).await;
        assert!(
            desk.shown(".ambre-ctx-panel"),
            "{kind:?}: a desktop keeps its panel"
        );
        assert!(
            desk.shown(".ambre-creation-bar"),
            "{kind:?}: and its creation bar"
        );
        assert!(!desk.shown(".ambre-fab"), "{kind:?}: no insert button");
        assert!(!desk.shown(".ambre-sheet-grab"), "{kind:?}: no grab bar");
        assert!(
            desk.inner.query_selector(".ambre-pinch").unwrap().is_none()
                || !desk.shown(".ambre-pinch")
        );
        drop(desk);

        let p = page(kind, 370, None).await;
        assert!(
            !p.shown(".ambre-ctx-panel"),
            "{kind:?}: the panel is held back"
        );
        assert!(
            !p.shown(".ambre-creation-bar"),
            "{kind:?}: no creation bar on a phone"
        );
        assert!(p.shown(".ambre-fab"), "{kind:?}: the insert button shows");
        let fab = p.el(".ambre-fab").get_bounding_client_rect();
        assert!(
            (fab.width() - 52.0).abs() < 0.5,
            "{kind:?}: width {}",
            fab.width()
        );
        assert!(
            (fab.height() - 52.0).abs() < 0.5,
            "{kind:?}: height {}",
            fab.height()
        );
        assert!(
            (370.0 - fab.right() - 16.0).abs() < 0.5,
            "{kind:?}: right {}",
            fab.right()
        );
        if kind == DocType::Trame {
            assert!(
                p.inner.query_selector(".ambre-pinch").unwrap().is_none(),
                "Trame shows no chip"
            );
        } else {
            assert!(p.shown(".ambre-pinch"), "{kind:?}: the pinch chip shows");
            let chip = p.texts(".ambre-pinch").concat();
            assert!(
                chip.contains("100% \u{b7} pinch to zoom"),
                "{kind:?}: {chip}"
            );
        }

        // The properties button sends this request (`CHROME-268`).
        ambre_chrome::show_panel();
        leptos::task::tick().await;
        assert_eq!(p.sheet.get_untracked(), PhoneSheet::Document);
        assert!(
            p.shown(".ambre-ctx-panel"),
            "{kind:?}: the request opens the sheet"
        );
        assert_sheet_height(&p, 0.58, kind);
        assert!(
            p.shown(".ambre-ctx-panel .ambre-sheet-grab"),
            "{kind:?}: its grab bar"
        );
        assert!(
            p.shown(".ambre-ctx-sheet-close"),
            "{kind:?}: its close button"
        );
        assert!(
            !p.shown(".ambre-fab"),
            "{kind:?}: the insert button gives way"
        );
        let scrim = p.el(".ambre-sheet-scrim[data-open=\"true\"]");
        let header = p.el(".ambre-header").get_bounding_client_rect();
        assert!(
            (scrim.get_bounding_client_rect().top() - header.bottom()).abs() < 0.5,
            "{kind:?}: the scrim leaves the header bare"
        );
        scrim.click();
        leptos::task::tick().await;
        assert_eq!(
            p.sheet.get_untracked(),
            PhoneSheet::Closed,
            "{kind:?}: the scrim closes it"
        );
        assert!(!p.shown(".ambre-ctx-panel"));
        assert!(
            p.shown(".ambre-fab"),
            "{kind:?}: the insert button comes back"
        );
    }
}

/// `CHROME-473`, `CHROME-476`: the insert button opens the Insert sheet over
/// a scrim, with a grab bar and a close button. It holds one labelled tile
/// per command of the creation bar, in the order of the table, four to a
/// row. A tile runs its command, a tool of the board arms it, and the sheet
/// closes. The close button and the scrim close it too.
#[wasm_bindgen_test]
async fn the_insert_button_opens_a_sheet_of_labelled_tiles() {
    for kind in [DocType::Trame, DocType::Toile] {
        let p = page(kind, 370, None).await;
        assert!(!p.shown(".ambre-insert-sheet"), "{kind:?}: closed at first");
        p.el(".ambre-fab").click();
        leptos::task::tick().await;
        assert!(
            p.shown(".ambre-insert-sheet"),
            "{kind:?}: the press opens it"
        );
        assert!(p.shown(".ambre-insert-sheet .ambre-sheet-grab"));
        assert!(p.shown(".ambre-insert-sheet .ambre-phone-sheet-close"));
        assert!(p.shown(".ambre-sheet-scrim[data-open=\"true\"]"));
        assert_eq!(
            p.texts(".ambre-insert-sheet .ambre-phone-sheet-title"),
            ["Insert"]
        );
        assert!(!p.shown(".ambre-fab"), "{kind:?}: the button gives way");

        let table = super::app_root::palette_table(kind);
        let names: Vec<String> = ambre_chrome::creation_entries(table)
            .iter()
            .map(|c| c.title.pick(&ambre_chrome::language()).into_string())
            .collect();
        assert!(!names.is_empty());
        assert_eq!(
            p.texts(".ambre-insert-tile"),
            names,
            "{kind:?}: one tile per mode"
        );
        let tiles = p.inner.query_selector_all(".ambre-insert-tile").unwrap();
        let tops: Vec<f64> = (0..tiles.length())
            .filter_map(|i| tiles.item(i))
            .filter_map(|n| n.dyn_into::<web_sys::Element>().ok())
            .map(|el| {
                assert!(
                    el.query_selector("svg").unwrap().is_some(),
                    "each tile has a glyph"
                );
                el.get_bounding_client_rect().top()
            })
            .collect();
        if tops.len() > 4 {
            assert!((tops[0] - tops[3]).abs() < 0.5, "{kind:?}: four to a row");
            assert!(tops[4] > tops[3], "{kind:?}: the fifth starts a row");
        }

        p.el(".ambre-phone-sheet-close").click();
        leptos::task::tick().await;
        assert!(
            !p.shown(".ambre-insert-sheet"),
            "{kind:?}: the close button closes it"
        );
        p.el(".ambre-fab").click();
        leptos::task::tick().await;
        p.el(".ambre-sheet-scrim[data-open=\"true\"]").click();
        leptos::task::tick().await;
        assert!(
            !p.shown(".ambre-insert-sheet"),
            "{kind:?}: the scrim closes it"
        );

        p.el(".ambre-fab").click();
        leptos::task::tick().await;
        let first = ambre_chrome::creation_entries(table)
            .first()
            .map(|c| c.id)
            .unwrap();
        let tile = format!(
            ".ambre-insert-tile[data-reach=\"{}\"]",
            Reach::Command(first).marker()
        );
        if kind == DocType::Toile {
            p.tool.set(ambre_toile::ui::Tool::Hand);
            p.el(&tile).click();
            leptos::task::tick().await;
            assert_eq!(
                p.tool.get_untracked(),
                ambre_toile::ui::Tool::Select,
                "the tool arms"
            );
        } else {
            p.el(&tile).click();
            leptos::task::tick().await;
            assert_eq!(
                p.ran.get_untracked(),
                Some(first),
                "the tile runs its command"
            );
        }
        assert!(
            !p.shown(".ambre-insert-sheet"),
            "{kind:?}: a tile closes the sheet"
        );
        assert!(p.shown(".ambre-fab"));
    }
}

/// `CHROME-474`, `CHROME-475`: on a phone, a selection in Trame and Toile
/// raises the quick sheet. It shows a grab bar, the title and the count of
/// the selection, and Show all. Each entry of the context bar is a button
/// with its glyph and its name. A command entry runs its command. Show all,
/// the grab bar and a property entry open the sheet of the panel, and the
/// quick sheet gives way. A wider window shows no quick sheet.
#[wasm_bindgen_test]
async fn a_selection_raises_the_quick_sheet_and_show_all_opens_the_panel() {
    use ambre_trame::ui::commands as trame;
    use ambre_trame::ui::panel as trame_panel;
    let trame_entries = ambre_trame::chrome::quick_entries(
        ambre_trame::chrome::StyleState::new(),
        ambre_trame::chrome::DataSignals::new(),
    );
    let bar = RwSignal::new(Some(ambre_toile::ui::floatbar::FloatBar {
        at: ambre_core::Point::new(
            ambre_core::Px::<ambre_core::Css>::new(100.0),
            ambre_core::Px::<ambre_core::Css>::new(100.0),
        ),
        count: ambre_core::Count::new(2),
        groups: ambre_toile::ui::menu::GroupHeld::NoGroup,
        locks: ambre_toile::ui::menu::LockMix::Unlocked,
        fill: None,
        mixed: ambre_toile::ui::style::MixedFlags::default(),
        lead: None,
    }));
    let model = RwSignal::new(Some(ambre_toile::ui::style::StyleModel {
        chart: None,
        wire: None,
        base: ambre_toile::message::ElementStyle::default(),
        mixed: ambre_toile::ui::style::MixedFlags::default(),
        on: ambre_toile::ui::style::Styled::Elements(Vec::new()),
        placement: None,
        lone: None,
        kinds: Vec::new(),
        drawn_size: None,
        text: None,
        marks: Default::default(),
        layout: None,
        combines: Default::default(),
        locks: Default::default(),
    }));
    let toile_entries = ambre_toile::chrome::quick_entries(bar, model);
    let cases = [
        (
            DocType::Trame,
            trame_entries.get_untracked(),
            vec![
                Reach::Command(trame::BOLD),
                Reach::Property(trame_panel::FILL),
                Reach::Property(trame_panel::NUMBER_FORMAT),
                Reach::Command(trame::MERGE),
                Reach::Command(trame::SORT_RANGE_ASC),
            ],
        ),
        (
            DocType::Toile,
            toile_entries.get_untracked(),
            vec![
                Reach::Property(ambre_toile::ui::panel::FILL),
                Reach::Property(ambre_toile::ui::panel::STROKE),
                Reach::Command(ambre_toile::ui::menu::DUPLICATE),
                Reach::Command(ambre_toile::ui::menu::BRING_FRONT),
                Reach::Command(ambre_toile::ui::menu::LOCK),
                Reach::Command(ambre_toile::ui::menu::DELETE),
            ],
        ),
    ];
    for (kind, entries, order) in cases {
        let desk = page(kind, 800, Some(entries.clone())).await;
        desk.selection.set(Selection::Held);
        leptos::task::tick().await;
        assert!(
            !desk.shown(".ambre-quick-sheet"),
            "{kind:?}: no quick sheet on a desktop"
        );
        drop(desk);

        let p = page(kind, 370, Some(entries)).await;
        assert!(
            !p.shown(".ambre-quick-sheet"),
            "{kind:?}: nothing selected, no quick sheet"
        );
        p.selection.set(Selection::Held);
        leptos::task::tick().await;
        assert!(
            p.shown(".ambre-quick-sheet"),
            "{kind:?}: a selection raises it"
        );
        assert!(
            !p.shown(".ambre-fab"),
            "{kind:?}: the insert button gives way"
        );
        assert!(
            !p.shown(".ambre-ctx-panel"),
            "{kind:?}: the panel stays held"
        );
        assert!(p.shown(".ambre-quick-sheet .ambre-sheet-grab"));
        assert!(p.shown(".ambre-quick-all"), "{kind:?}: Show all");
        assert_eq!(
            p.el(".ambre-quick-all")
                .get_attribute("aria-label")
                .as_deref(),
            Some("Show all")
        );
        assert_eq!(
            p.texts(".ambre-phone-sheet-count"),
            ["B2:D5 \u{b7} 12 cells"]
        );
        assert!(p.texts(".ambre-quick-sheet .ambre-phone-sheet-title")[0].starts_with("Cells"));
        let markers: Vec<String> = order.iter().map(|r| r.marker()).collect();
        assert_eq!(
            p.reaches(".ambre-quick-entry"),
            markers,
            "{kind:?}: the bar, in order"
        );
        for name in p.texts(".ambre-quick-entry span") {
            assert!(!name.is_empty(), "{kind:?}: each entry is named");
        }
        // The entries of Trame read the short names of the mockup's chips.
        if kind == DocType::Trame {
            assert_eq!(
                p.texts(".ambre-quick-entry span"),
                ["Bold", "Fill", "Format", "Merge cells", "Sort A to Z"]
            );
        }
        assert_eq!(
            p.inner
                .query_selector_all(".ambre-quick-entry svg")
                .unwrap()
                .length() as usize,
            order.len(),
            "{kind:?}: each entry has a glyph"
        );

        let command = order.iter().find_map(|r| match r {
            Reach::Command(id) => Some(*id),
            Reach::Property(_) => None,
        });
        let command = command.unwrap();
        p.el(&format!(
            ".ambre-quick-entry[data-reach=\"{}\"]",
            Reach::Command(command).marker()
        ))
        .click();
        leptos::task::tick().await;
        assert_eq!(
            p.ran.get_untracked(),
            Some(command),
            "{kind:?}: a command entry runs it"
        );
        assert_eq!(p.sheet.get_untracked(), PhoneSheet::Closed);

        // A property entry opens the panel sheet, as Show all and the grab
        // bar do.
        let property = order
            .iter()
            .find(|r| matches!(r, Reach::Property(_)))
            .map(|r| format!(".ambre-quick-entry[data-reach=\"{}\"]", r.marker()));
        let opener = [
            ".ambre-quick-all".to_owned(),
            ".ambre-quick-sheet .ambre-sheet-grab".to_owned(),
        ]
        .into_iter()
        .chain(property);
        for selector in opener {
            p.el(&selector).click();
            leptos::task::tick().await;
            assert_eq!(
                p.sheet.get_untracked(),
                PhoneSheet::Selection,
                "{kind:?}: {selector} opens it"
            );
            assert_sheet_height(&p, 0.62, kind);
            assert!(
                p.shown(".ambre-ctx-panel"),
                "{kind:?}: the whole panel shows"
            );
            assert!(
                !p.shown(".ambre-quick-sheet"),
                "{kind:?}: the quick sheet gives way"
            );
            p.el(".ambre-ctx-sheet-close").click();
            leptos::task::tick().await;
            assert!(
                p.shown(".ambre-quick-sheet"),
                "{kind:?}: the close brings it back"
            );
        }
    }
}

/// `CHROME-477`: a phone shows neither the range bar of Trame nor the
/// selection bar of Toile, whose entries the quick sheet carries. A wider
/// window shows both over the selection.
#[wasm_bindgen_test]
async fn a_phone_shows_no_floating_context_bar() {
    for (width, shown) in [(370, false), (800, true)] {
        let (frame, inner) = styled_frame(width);
        let at = ambre_core::Point::new(
            ambre_core::Px::<ambre_core::View>::new(200.0),
            ambre_core::Px::<ambre_core::View>::new(150.0),
        );
        let anchor = RwSignal::new(Some(ambre_trame::ui::panel::RangeBarAnchor {
            at,
            over: ambre_trame::ui::panel::BarOver::Range,
            right: ambre_core::Px::new(4000.0),
        }));
        let bar = RwSignal::new(Some(ambre_toile::ui::floatbar::FloatBar {
            at: ambre_core::Point::new(
                ambre_core::Px::<ambre_core::Css>::new(200.0),
                ambre_core::Px::<ambre_core::Css>::new(150.0),
            ),
            count: ambre_core::Count::new(1),
            groups: ambre_toile::ui::menu::GroupHeld::NoGroup,
            locks: ambre_toile::ui::menu::LockMix::Unlocked,
            fill: None,
            mixed: ambre_toile::ui::style::MixedFlags::default(),
            lead: None,
        }));
        let model = RwSignal::new(None::<ambre_toile::ui::style::StyleModel>);
        let cover = RwSignal::new(ambre_client_core::cover::Cover::default());
        let on_command = Callback::new(|_: StaticKey<Commands>| {});
        let handle = super::test_mount::mount_owned(inner.body().unwrap(), move || {
            view! {
                <ambre_trame::chrome::RangeBar
                    anchor=anchor
                    style=ambre_trame::chrome::StyleState::new()
                    theme=RwSignal::new(ambre_canvas::Theme::Light)
                    on_command=on_command
                    on_style=Callback::new(|_| {})
                />
                <ambre_toile::chrome::SelectionToolbar
                    bar=bar
                    model=model
                    on_command=on_command
                    edits=RwSignal::new(Vec::new())
                    cover=cover
                />
            }
        });
        leptos::task::tick().await;
        let boxed = |selector: &str| {
            inner
                .query_selector(selector)
                .unwrap()
                .unwrap_or_else(|| panic!("no {selector}"))
                .get_bounding_client_rect()
                .width()
                > 0.0
        };
        assert_eq!(
            boxed(".ambre-range-bar .ambre-format-bar"),
            shown,
            "range bar at {width} px"
        );
        assert_eq!(boxed(".ambre-selbar"), shown, "selection bar at {width} px");
        drop(handle);
        frame.remove();
    }
}

/// A focused text field in the frame of `p`. It stands in for the text pipe
/// of Prose, the cell editor of Trame or a text of Toile. Its focus keeps
/// the system keyboard up.
fn focused_field(p: &Page) -> web_sys::HtmlElement {
    let field: web_sys::HtmlElement = p
        .inner
        .create_element("textarea")
        .unwrap()
        // The frame is another realm: an `instanceof` check against this
        // window's `HTMLElement` fails, so the cast is unchecked.
        .unchecked_into();
    p.inner.body().unwrap().append_child(&field).unwrap();
    field.focus().unwrap();
    assert!(holds_focus(p, &field), "the field takes the focus");
    field
}

/// Whether `field` holds the focus of the frame of `p`.
fn holds_focus(p: &Page, field: &web_sys::HtmlElement) -> bool {
    p.inner.active_element().is_some_and(|el| el == **field)
}

/// `CHROME-489`: on a phone, each path that opens the sheet of the panel
/// takes the focus off the text field that holds it. The properties button
/// and the context menu send a request. Show all and a format button open
/// the sheet of the selection. A wider window keeps its focus.
#[wasm_bindgen_test]
async fn the_open_sheet_takes_the_focus_off_the_page() {
    for kind in [DocType::Prose, DocType::Trame, DocType::Toile] {
        for (width, phone) in [(370, true), (800, false)] {
            let p = page(kind, width, None).await;
            let field = focused_field(&p);
            ambre_chrome::show_panel();
            leptos::task::tick().await;
            assert_ne!(p.sheet.get_untracked(), PhoneSheet::Closed);
            assert_eq!(
                holds_focus(&p, &field),
                !phone,
                "{kind:?}: a request at {width} px"
            );
            p.sheet.set(PhoneSheet::Closed);
            leptos::task::tick().await;
            field.focus().unwrap();
            assert!(holds_focus(&p, &field), "{kind:?}: a closed sheet");
            p.sheet.set(PhoneSheet::Selection);
            leptos::task::tick().await;
            assert_eq!(
                holds_focus(&p, &field),
                !phone,
                "{kind:?}: the sheet of the selection at {width} px"
            );
        }
    }
}

/// `CHROME-490`: on a phone, over a selection, no bar of the shell shows
/// over the selection, where the system raises its menu. The format bar of
/// Prose takes no box, and its text bar meets the bottom edge. The quick
/// sheet of Trame and Toile meets the bottom edge.
#[wasm_bindgen_test]
async fn a_phone_lays_the_context_bar_on_the_bottom_edge() {
    use super::prose_phone::HEIGHT;
    use ambre_prose::ui::toolbar::ToolbarState;
    let selection_y = 120.0_f32;
    let (frame, inner) = styled_frame(370);
    let signals = ambre_prose::chrome::ProseSignals::new();
    signals.toolbar.set(ToolbarState {
        anchor: Some(ambre_core::Point::new(
            ambre_core::Px::<ambre_core::View>::new(200.0),
            ambre_core::Px::<ambre_core::View>::new(selection_y),
        )),
        active: None,
        values: None,
        held: ambre_prose::ui::panel::TextSelected::Held,
        picture: None,
        contents: None,
        copying: ambre_prose::ui::format_copy::FormatCopy::Off,
    });
    let cover = RwSignal::new(ambre_client_core::cover::Cover::default());
    let handle = super::test_mount::mount_owned(inner.body().unwrap(), move || {
        view! {
            <ambre_prose::chrome::ProseFormatBar signals=signals cover=cover />
            <ambre_prose::chrome::ProseTextBar signals=signals />
        }
    });
    leptos::task::tick().await;
    assert!(
        !laid_out(&frame, &inner, ".ambre-format-bar"),
        "Prose: no bar over the selection"
    );
    let text_bar = inner
        .query_selector(".ambre-prose-text-bar")
        .unwrap()
        .expect("a selection raises the text bar")
        .get_bounding_client_rect();
    assert!(
        (text_bar.bottom() - HEIGHT).abs() < 0.5,
        "Prose: the text bar ends at {} for {HEIGHT}",
        text_bar.bottom()
    );
    assert!(
        text_bar.top() > f64::from(selection_y),
        "Prose: the text bar starts under the selection"
    );
    drop(handle);
    frame.remove();

    let trame = ambre_trame::chrome::quick_entries(
        ambre_trame::chrome::StyleState::new(),
        ambre_trame::chrome::DataSignals::new(),
    );
    let bar = RwSignal::new(Some(ambre_toile::ui::floatbar::FloatBar {
        at: ambre_core::Point::new(
            ambre_core::Px::<ambre_core::Css>::new(100.0),
            ambre_core::Px::<ambre_core::Css>::new(100.0),
        ),
        count: ambre_core::Count::new(1),
        groups: ambre_toile::ui::menu::GroupHeld::NoGroup,
        locks: ambre_toile::ui::menu::LockMix::Unlocked,
        fill: None,
        mixed: ambre_toile::ui::style::MixedFlags::default(),
        lead: None,
    }));
    let model = RwSignal::new(None::<ambre_toile::ui::style::StyleModel>);
    let toile = ambre_toile::chrome::quick_entries(bar, model);
    for (kind, entries) in [
        (DocType::Trame, trame.get_untracked()),
        (DocType::Toile, toile.get_untracked()),
    ] {
        let p = page(kind, 370, Some(entries)).await;
        p.selection.set(Selection::Held);
        leptos::task::tick().await;
        let sheet = p.el(".ambre-quick-sheet").get_bounding_client_rect();
        assert!(
            (sheet.bottom() - HEIGHT).abs() < 0.5,
            "{kind:?}: the quick sheet ends at {} for {HEIGHT}",
            sheet.bottom()
        );
    }
}

/// `trame-cell-editing`: on a phone the dropdown of a list cell is a sheet along
/// the foot of the window. It shows a grab bar, the name of the cell, and
/// rows a finger hits (44 px). A wider window opens it under the cell, at the point
/// the view gave, with no grab bar.
#[wasm_bindgen_test]
async fn the_list_of_a_cell_is_a_sheet_on_a_phone() {
    use ambre_core::index::Pos;
    use ambre_trame::message::TrameEvent;
    use ambre_trame::ui::cell_list::CellList;
    for width in [370, 900] {
        let (frame, inner) = styled_frame(width);
        let mut shown = CellList::Closed;
        let _ = shown.ask(ambre_core::Point::new(
            ambre_core::Px::<ambre_core::Css>::new(120.0),
            ambre_core::Px::<ambre_core::Css>::new(90.0),
        ));
        let _ = shown.absorb(&TrameEvent::CellList {
            row: Pos::new(1),
            col: Pos::new(2),
            values: vec!["Paid".to_owned(), "Due".to_owned()],
            current: String::new(),
        });
        let list = RwSignal::new(shown);
        let handle = super::test_mount::mount_owned(inner.body().unwrap(), move || {
            view! {
                <ambre_trame::chrome::CellListPopover
                    list=list
                    on_data=Callback::new(|_| {})
                />
            }
        });
        leptos::task::tick().await;
        let el = |selector: &str| -> web_sys::Element {
            inner.query_selector(selector).unwrap().unwrap_or_else(|| {
                panic!("no {selector} in {}", inner.body().unwrap().inner_html())
            })
        };
        let sheet = el(".ambre-trame-list").get_bounding_client_rect();
        let row = el(".ambre-trame-list-item").get_bounding_client_rect();
        let grab = laid_out(&frame, &inner, ".ambre-trame-list .ambre-sheet-grab");
        let head = laid_out(&frame, &inner, ".ambre-trame-list-head");
        if width == 370 {
            let foot = inner.document_element().unwrap().client_height();
            assert!(
                (sheet.bottom() - f64::from(foot)).abs() < 1.0,
                "on the foot"
            );
            assert!(sheet.left().abs() < 1.0 && (sheet.width() - 370.0).abs() < 1.0);
            assert!(grab && head, "a grab bar and the name of the cell");
            assert!(row.height() >= 44.0, "a row a finger hits");
            assert!(
                el(".ambre-trame-list-title")
                    .text_content()
                    .unwrap()
                    .starts_with("C2")
            );
        } else {
            assert!((sheet.left() - 120.0).abs() < 1.0, "under the cell");
            assert!(sheet.top() >= 90.0 && sheet.top() < 96.0);
            assert!(!grab && !head, "no sheet chrome on a desktop");
        }
        drop(handle);
        frame.remove();
    }
}
