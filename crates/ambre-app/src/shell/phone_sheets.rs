// ambre-app/src/shell/phone_sheets.rs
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
use leptos::mount::mount_to;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use wasm_bindgen_test::wasm_bindgen_test;

use super::prose_phone::{laid_out, styled_frame};

/// The signals a mounted page hands its phone surfaces, which a test drives.
struct Page {
    frame: web_sys::HtmlIFrameElement,
    inner: web_sys::Document,
    selection: RwSignal<Selection>,
    sheet: RwSignal<PhoneSheet>,
    ran: RwSignal<Option<StaticKey<Commands>>>,
    tool: RwSignal<ambre_toile::ui::Tool>,
    _handle: leptos::mount::UnmountHandle<leptos::tachys::view::any_view::AnyViewState>,
}

impl Page {
    /// The element `selector` names, or a panic naming it.
    fn el(&self, selector: &str) -> web_sys::HtmlElement {
        self.inner
            .query_selector(selector)
            .unwrap()
            .unwrap_or_else(|| panic!("no {selector}"))
            .dyn_into()
            .unwrap()
    }

    /// Whether `selector` takes a box.
    fn shown(&self, selector: &str) -> bool {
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

/// The page of `kind` in a frame of `width` pixels, as the shell mounts it.
/// It holds the panel back, and lays out the creation bar and the phone
/// surfaces. `quick` lists the entries of the quick sheet of Trame and Toile.
async fn page(kind: DocType, width: u32, quick: Option<Vec<QuickEntry>>) -> Page {
    let (frame, inner) = styled_frame(width);
    let selection = RwSignal::new(Selection::Empty);
    let sheet = RwSignal::new(PhoneSheet::Closed);
    let ran = RwSignal::new(None::<StaticKey<Commands>>);
    let tool = RwSignal::new(ambre_toile::ui::Tool::Select);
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
    };
    let on_command = Callback::new(move |id| ran.set(Some(id)));
    let surfaces = super::app_root::phone_surfaces(super::app_root::PhoneSurfaces {
        kind,
        selection: selection.into(),
        sheet,
        content,
        on_command,
        tool,
        prose: ambre_prose::chrome::ProseSignals::new(),
        prose_zoom: RwSignal::new(ambre_core::Scale::ONE),
        board_zoom: RwSignal::new(ambre_core::Scale::ONE),
        quick: quick.map(Signal::stored),
    });
    let handle = mount_to(inner.body().unwrap(), move || {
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
        ran,
        tool,
        _handle: handle,
    }
}

/// `CHROME-465`, `CHROME-466`, `CHROME-467`, `CHROME-471`: on a phone, a page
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
        assert_eq!(p.sheet.get_untracked(), PhoneSheet::Open);
        assert!(
            p.shown(".ambre-ctx-panel"),
            "{kind:?}: the request opens the sheet"
        );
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
        let scrim = p.el(".ambre-sheet-scrim[data-sheet=\"open\"]");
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

/// `CHROME-468`, `CHROME-471`: the insert button opens the Insert sheet over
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
        assert!(p.shown(".ambre-sheet-scrim[data-sheet=\"open\"]"));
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
        p.el(".ambre-sheet-scrim[data-sheet=\"open\"]").click();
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

/// `CHROME-469`, `CHROME-470`: on a phone, a selection in Trame and Toile
/// raises the quick sheet. It shows a grab bar, the title and the count of
/// the selection, and Show all. Each entry of the context bar is a button
/// with its glyph and its name. A command entry runs its command. Show all,
/// the grab bar and a property entry open the sheet of the panel, and the
/// quick sheet gives way. A wider window shows no quick sheet.
#[wasm_bindgen_test]
async fn a_selection_raises_the_quick_sheet_and_show_all_opens_the_panel() {
    use ambre_trame::ui::commands as trame;
    use ambre_trame::ui::panel as trame_panel;
    let trame_entries = ambre_trame::chrome::quick_entries(ambre_trame::chrome::StyleState::new());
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
    }));
    let model = RwSignal::new(Some(ambre_toile::ui::style::StyleModel {
        base: ambre_toile::message::ElementStyle::default(),
        mixed: ambre_toile::ui::style::MixedFlags::default(),
        kind: ambre_toile::ui::style::Styled::Elements,
        placement: None,
        lone: None,
        kinds: Vec::new(),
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

        let opener = [
            ".ambre-quick-all".to_owned(),
            ".ambre-quick-sheet .ambre-sheet-grab".to_owned(),
            format!(".ambre-quick-entry[data-reach=\"{}\"]", markers[0]),
        ];
        for selector in opener {
            p.el(&selector).click();
            leptos::task::tick().await;
            assert_eq!(
                p.sheet.get_untracked(),
                PhoneSheet::Open,
                "{kind:?}: {selector} opens it"
            );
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
