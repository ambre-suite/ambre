// ambre-app/src/shell/narrow_tests.rs
// Browser-tier tests of the shell stylesheet at a set width. A width query
// reads the viewport of the frame it runs in. So each test mounts into an
// iframe of the width it reads.

use ambre_chrome::commands::{Command, Home};
use ambre_chrome::{ContextMenu, MenuEntry};
use ambre_core::{Categories, Commands, StaticKey};
use leptos::mount::mount_to;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use wasm_bindgen_test::wasm_bindgen_test;

/// The page point at `(x, y)`, in CSS px.
fn css_point(x: f32, y: f32) -> ambre_core::Point<ambre_core::Px<ambre_core::Css>> {
    ambre_core::Point::new(
        ambre_core::Px::<ambre_core::Css>::new(x),
        ambre_core::Px::<ambre_core::Css>::new(y),
    )
}

/// The shell stylesheet, as the page loads it.
const STYLES: &str = include_str!("../../styles.css");

/// The design tokens, as the page loads them.
const TOKENS: &str = include_str!("../../../ambre-canvas/src/theme.css");

/// The frame's height, which a pinned sheet's bottom edge meets.
const HEIGHT: f64 = 300.0;

/// Open a context menu at `(150, 60)` in a frame of `width` pixels. Return the
/// menu's left, right and bottom edges, in the frame's coordinates.
async fn menu_edges_at(width: u32) -> (f64, f64, f64) {
    let frame: web_sys::HtmlIFrameElement = document()
        .create_element("iframe")
        .unwrap()
        .dyn_into()
        .unwrap();
    let style = format!("width:{width}px;height:{HEIGHT}px;border:0");
    frame.set_attribute("style", &style).unwrap();
    document().body().unwrap().append_child(&frame).unwrap();
    let inner = frame.content_document().unwrap();
    let sheet = inner.create_element("style").unwrap();
    sheet.set_text_content(Some(STYLES));
    inner.head().unwrap().append_child(&sheet).unwrap();

    let pos = RwSignal::new(Some(css_point(150.0, 60.0)));
    let copy = Command {
        id: StaticKey::<Commands>::new("clipboard.copy"),
        title: ambre_chrome::commands::TitleWords {
            en: "Copy",
            fr: "Copy",
        },
        icon: None,
        trigger: ambre_chrome::commands::Trigger::Chords,
        keybindings: &[],
        category: StaticKey::<Categories>::new("edit"),
        home: Home::ContextMenu,
        description: None,
    };
    let entries = Signal::stored(vec![MenuEntry::command(&copy, &ambre_chrome::language())]);
    let handle = mount_to(inner.body().unwrap(), move || {
        view! { <ContextMenu pos=pos entries=entries on_command=Callback::new(|_| {}) /> }
    });
    leptos::task::tick().await;
    let _ = frame.offset_width();

    // The layout box, not the painted one: the menu scales in as it opens,
    // and the transform would move the painted edges for 90 ms.
    let menu: web_sys::HtmlElement = inner
        .query_selector(".ambre-ctx-menu")
        .unwrap()
        .expect("the menu is on screen")
        .dyn_into()
        .unwrap();
    let (left, top) = (f64::from(menu.offset_left()), f64::from(menu.offset_top()));
    let edges = (
        left,
        left + f64::from(menu.offset_width()),
        top + f64::from(menu.offset_height()),
    );
    pos.set(None);
    leptos::task::tick().await;
    drop(handle);
    frame.remove();
    edges
}

/// On a phone the menu is a sheet on the bottom edge, whatever the click
/// point (`CHROME-032`). A tablet keeps it floating where the click was.
#[wasm_bindgen_test]
async fn a_phone_menu_is_a_sheet_on_the_bottom_edge() {
    for width in [360, 599] {
        let (left, right, bottom) = menu_edges_at(width).await;
        assert_eq!(left, 0.0, "a {width} px phone");
        assert_eq!(right, f64::from(width), "a {width} px phone");
        assert_eq!(bottom, HEIGHT, "a {width} px phone");
    }
    let (left, right, bottom) = menu_edges_at(600).await;
    assert_eq!(left, 150.0, "the narrowest tablet floats at the click");
    assert!(
        right < 600.0 && bottom < HEIGHT,
        "the narrowest tablet floats"
    );
}

/// The edges of the canvas and of the context panel, in a frame of `width`
/// pixels, with the panel docked to `side`.
struct PanelEdges {
    canvas: web_sys::DomRect,
    panel: web_sys::DomRect,
    header: web_sys::DomRect,
    formula: web_sys::DomRect,
    status: web_sys::DomRect,
    /// The strips of the canvas a fit keeps clear of, from the cover the
    /// panel published of itself (`CHROME-171`).
    clear: ambre_client_core::cover::Clearance,
}

/// Lay out a document page in a frame of `width` pixels, and read the edges.
/// The page holds a formula bar, a status bar and a context panel docked to
/// `side`.
async fn panel_edges_at(width: u32, side: ambre_chrome::DockSide) -> PanelEdges {
    use ambre_chrome::{
        AppShell, ContextPanel, ContextRegion, Fold, FormulaBar, Header, PanelPrefs, PanelSection,
        PanelWidth, StatusBar, Toolbar,
    };
    let frame: web_sys::HtmlIFrameElement = document()
        .create_element("iframe")
        .unwrap()
        .dyn_into()
        .unwrap();
    let style = format!("width:{width}px;height:{HEIGHT}px;border:0");
    frame.set_attribute("style", &style).unwrap();
    document().body().unwrap().append_child(&frame).unwrap();
    let inner = frame.content_document().unwrap();
    let sheet = inner.create_element("style").unwrap();
    sheet.set_text_content(Some(STYLES));
    inner.head().unwrap().append_child(&sheet).unwrap();
    let html = inner.document_element().unwrap();
    html.set_attribute("style", "height:100%").unwrap();
    inner
        .body()
        .unwrap()
        .set_attribute("style", "margin:0;height:100%")
        .unwrap();

    let prefs = PanelPrefs::new(side, PanelWidth::DEFAULT, Fold::Open);
    let cover = RwSignal::new(ambre_client_core::cover::Cover::default());
    let sections = vec![PanelSection::new(
        ambre_core::StaticKey::new("t.board"),
        "Board",
        icondata::MdiViewDashboardOutline,
        || view! { <p>"Grid"</p> }.into_any(),
    )];
    let handle = mount_to(inner.body().unwrap(), move || {
        view! {
            <AppShell rows=ambre_chrome::ShellRows {
                toolbar: ambre_chrome::RowShown::Absent,
                formula_bar: ambre_chrome::RowShown::Shown,
                tabs: ambre_chrome::RowShown::Absent,
            }>
                <Header slot>"Ambre"</Header>
                <Toolbar slot>""</Toolbar>
                <FormulaBar slot>"B2"</FormulaBar>
                <ContextRegion slot>
                    <ContextPanel prefs=prefs title="Board" sections=sections.clone() cover=cover />
                </ContextRegion>
                <StatusBar slot>"100%"</StatusBar>
            </AppShell>
        }
    });
    leptos::task::tick().await;
    let _ = frame.offset_width();
    // The panel measures itself once the page lays it out.
    for _ in 0..2 {
        let next = js_sys::Promise::new(&mut |resolve, _| {
            web_sys::window()
                .unwrap()
                .request_animation_frame(&resolve)
                .unwrap();
        });
        wasm_bindgen_futures::JsFuture::from(next).await.unwrap();
    }
    let rect = |sel: &str| {
        inner
            .query_selector(sel)
            .unwrap()
            .expect("on screen")
            .get_bounding_client_rect()
    };
    let canvas = rect(".ambre-content");
    let edges = PanelEdges {
        clear: cover
            .get_untracked()
            .clearance(ambre_chrome::cover::page_box(&canvas)),
        canvas,
        panel: rect(".ambre-ctx-panel"),
        header: rect(".ambre-header"),
        formula: rect(".ambre-formulabar"),
        status: rect(".ambre-statusbar"),
    };
    drop(handle);
    frame.remove();
    edges
}

/// On a desktop the panel docks to the side the user chose, the right by
/// default (`CHROME-193`). It sits beside the canvas, never over it
/// (`CHROME-198`): the canvas ends where the panel starts.
#[wasm_bindgen_test]
async fn a_desktop_panel_docks_beside_the_canvas_on_its_side() {
    use ambre_chrome::DockSide;
    let right = panel_edges_at(1280, DockSide::default()).await;
    assert_eq!(right.panel.right(), 1280.0, "the right by default");
    assert_eq!(
        right.canvas.right(),
        right.panel.left(),
        "the canvas ends at the panel"
    );
    assert_eq!(right.panel.width(), 284.0);
    let left = panel_edges_at(1280, DockSide::Left).await;
    assert_eq!(left.panel.left(), 0.0);
    assert_eq!(
        left.canvas.left(),
        left.panel.right(),
        "the canvas starts after the panel"
    );
    assert_eq!(left.canvas.right(), 1280.0);
}

/// On a desktop the panel runs from the foot of the header to the foot of
/// the page (`CHROME-384`). The formula bar and the status bar end where it
/// starts, as the canvas does. The rule holds on either side.
#[wasm_bindgen_test]
async fn the_panel_runs_full_height_and_the_bars_end_at_the_canvas() {
    use ambre_chrome::DockSide;
    let right = panel_edges_at(1280, DockSide::Right).await;
    assert_eq!(right.panel.top(), right.header.bottom(), "under the header");
    assert_eq!(right.panel.bottom(), HEIGHT, "to the foot of the page");
    assert_eq!(right.header.right(), 1280.0, "the header spans the page");
    for bar in [&right.formula, &right.status, &right.canvas] {
        assert_eq!(bar.left(), 0.0);
        assert_eq!(bar.right(), right.panel.left(), "it ends at the panel");
    }
    assert_eq!(right.status.bottom(), HEIGHT);
    assert_eq!(right.formula.top(), right.header.bottom());
    let left = panel_edges_at(1280, DockSide::Left).await;
    assert_eq!(left.panel.left(), 0.0);
    assert_eq!(left.panel.top(), left.header.bottom());
    assert_eq!(left.panel.bottom(), HEIGHT);
    for bar in [&left.formula, &left.status, &left.canvas] {
        assert_eq!(bar.left(), left.panel.right(), "it starts at the panel");
        assert_eq!(bar.right(), 1280.0);
    }
}

/// The panel publishes the box it covers (`CHROME-171`). A desktop panel
/// docks beside the canvas, so a fit keeps no strip for it. The sheet of a
/// phone covers the bottom of the canvas, so a fit keeps that strip clear.
/// The strip runs from the top of the sheet to the foot of the canvas. The
/// part of the sheet over the status bar covers no canvas.
#[wasm_bindgen_test]
async fn the_panel_publishes_its_cover_and_a_fit_clears_the_sheet_alone() {
    use ambre_chrome::DockSide;
    use ambre_client_core::cover::{COVER_GAP, Clearance};
    for side in [DockSide::Right, DockSide::Left] {
        let desk = panel_edges_at(1280, side).await;
        assert_eq!(desk.clear, Clearance::default(), "{side:?} on a desktop");
        let phone = panel_edges_at(360, side).await;
        let sheet = phone.canvas.bottom() - phone.panel.top() + f64::from(COVER_GAP.get());
        assert!(
            phone.canvas.bottom() > phone.panel.top(),
            "the sheet covers the canvas"
        );
        assert!(
            (f64::from(phone.clear.bottom.get()) - sheet).abs() < 0.5,
            "{side:?} on a phone: {:?}, sheet {sheet}",
            phone.clear
        );
        assert_eq!(phone.clear.top, ambre_core::Px::<ambre_core::Css>::ZERO);
    }
}

/// On a phone the panel is a sheet on the bottom edge, whatever its side
/// (`CHROME-167`).
#[wasm_bindgen_test]
async fn a_phone_panel_is_a_sheet_on_the_bottom_edge_whatever_its_side() {
    use ambre_chrome::DockSide;
    for side in [DockSide::Right, DockSide::Left] {
        for width in [360, 599] {
            let edges = panel_edges_at(width, side).await;
            assert_eq!(edges.panel.left(), 0.0, "{side:?} at {width} px");
            assert_eq!(
                edges.panel.right(),
                f64::from(width),
                "{side:?} at {width} px"
            );
            assert_eq!(edges.panel.bottom(), HEIGHT, "{side:?} at {width} px");
        }
    }
}

/// What the creation bar of one page shows, laid out with a context panel
/// docked to `side`, in a frame 1280 pixels wide.
struct CreationEdges {
    canvas: web_sys::DomRect,
    bar: web_sys::DomRect,
    /// The command each entry of the bar reaches, in order.
    reaches: Vec<String>,
    /// The box the bar published of itself (`CHROME-171`).
    covered: Option<ambre_client_core::cover::Covered>,
    /// Each button of the bar, in order: its box, its `aria-pressed` and its
    /// ground.
    buttons: Vec<CreationButton>,
    /// For each rule of the bar, how many buttons come before it.
    rules: Vec<usize>,
    /// The computed corner radius of the bar.
    radius: String,
    /// The accent of the theme, as a computed colour.
    accent: String,
}

/// One button of the creation bar, as the browser lays it out.
struct CreationButton {
    width: f64,
    height: f64,
    pressed: Option<String>,
    /// Whether the button opens a list: the note swatches, or a menu of the
    /// board (`CHROME-389`, `CHROME-390`).
    opener: bool,
    /// Whether the entry opens a menu of the bar, and draws its arrow.
    split: bool,
    /// Whether the button is the arrow of Shapes, beside the shape in hand.
    arrow: bool,
    ground: String,
}

/// Lay out the creation bar of a page of `kind` in the content cell, as the
/// shell does, beside a context panel docked to `side`.
async fn creation_edges(kind: ambre_bus::DocType, side: ambre_chrome::DockSide) -> CreationEdges {
    use ambre_chrome::{
        AppShell, CanvasOverlay, ContextPanel, ContextRegion, Fold, Header, PanelPrefs,
        PanelSection, PanelWidth, Toolbar,
    };
    let frame: web_sys::HtmlIFrameElement = document()
        .create_element("iframe")
        .unwrap()
        .dyn_into()
        .unwrap();
    frame
        .set_attribute("style", &format!("width:1280px;height:{HEIGHT}px;border:0"))
        .unwrap();
    document().body().unwrap().append_child(&frame).unwrap();
    let inner = frame.content_document().unwrap();
    // The bar sits on the scales of the design tokens, as the page loads
    // them before the shell stylesheet.
    let sheet = inner.create_element("style").unwrap();
    sheet.set_text_content(Some(&format!("{TOKENS}\n{STYLES}")));
    inner.head().unwrap().append_child(&sheet).unwrap();
    inner
        .document_element()
        .unwrap()
        .set_attribute("style", "height:100%")
        .unwrap();
    inner
        .body()
        .unwrap()
        .set_attribute("style", "margin:0;height:100%")
        .unwrap();
    let prefs = PanelPrefs::new(side, PanelWidth::DEFAULT, Fold::Open);
    let cover = RwSignal::new(ambre_client_core::cover::Cover::default());
    let tool = RwSignal::new(ambre_toile::ui::Tool::Select);
    let sections = vec![PanelSection::new(
        ambre_core::StaticKey::new("t.board"),
        "Board",
        icondata::MdiViewDashboardOutline,
        || view! { <p>"Grid"</p> }.into_any(),
    )];
    let on_command = Callback::new(|_: StaticKey<Commands>| {});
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
                    <ContextPanel prefs=prefs title="Board" sections=sections.clone() cover=cover />
                </ContextRegion>
                <CanvasOverlay slot>
                    {super::app_root::creation_bar(kind, tool, on_command, cover)}
                </CanvasOverlay>
            </AppShell>
        }
    });
    leptos::task::tick().await;
    let _ = frame.offset_width();
    for _ in 0..2 {
        let next = js_sys::Promise::new(&mut |resolve, _| {
            web_sys::window()
                .unwrap()
                .request_animation_frame(&resolve)
                .unwrap();
        });
        wasm_bindgen_futures::JsFuture::from(next).await.unwrap();
    }
    let bar = inner
        .query_selector(".ambre-creation-bar")
        .unwrap()
        .expect("the page lays out a creation bar");
    let entries = bar.query_selector_all("[data-reach]").unwrap();
    let reaches = (0..entries.length())
        .filter_map(|i| entries.item(i))
        .filter_map(|node| node.dyn_into::<web_sys::Element>().ok())
        .filter_map(|el| el.get_attribute("data-reach"))
        .collect();
    let style = |el: &web_sys::Element| {
        frame
            .content_window()
            .unwrap()
            .get_computed_style(el)
            .unwrap()
            .unwrap()
    };
    let parts = bar.query_selector_all(".ambre-icon-button, .sep").unwrap();
    let (mut buttons, mut rules) = (Vec::new(), Vec::new());
    for el in (0..parts.length())
        .filter_map(|i| parts.item(i))
        .filter_map(|node| node.dyn_into::<web_sys::Element>().ok())
    {
        if el.class_list().contains("sep") {
            rules.push(buttons.len());
            continue;
        }
        let rect = el.get_bounding_client_rect();
        buttons.push(CreationButton {
            width: rect.width(),
            height: rect.height(),
            pressed: el.get_attribute("aria-pressed"),
            opener: el.has_attribute("aria-expanded"),
            split: el.closest(".ambre-creation-menu").ok().flatten().is_some()
                && el.closest("[data-split]").ok().flatten().is_none(),
            arrow: el.has_attribute("aria-expanded")
                && el.closest("[data-split]").ok().flatten().is_some(),
            ground: style(&el).get_property_value("background-color").unwrap(),
        });
    }
    let probe = inner.create_element("span").unwrap();
    probe
        .set_attribute("style", "background-color:var(--accent)")
        .unwrap();
    inner.body().unwrap().append_child(&probe).unwrap();
    let accent = style(&probe)
        .get_property_value("background-color")
        .unwrap();
    let radius = style(&bar).get_property_value("border-radius").unwrap();
    let edges = CreationEdges {
        buttons,
        rules,
        radius,
        accent,
        canvas: inner
            .query_selector(".ambre-content")
            .unwrap()
            .expect("on screen")
            .get_bounding_client_rect(),
        bar: bar.get_bounding_client_rect(),
        reaches,
        covered: cover
            .get_untracked()
            .of(ambre_client_core::cover::Surface::CreationBar),
    };
    drop(handle);
    frame.remove();
    edges
}

/// `CHROME-285`, `CHROME-286`, `CHROME-287`, `CHROME-289`: under the shell
/// stylesheet each bar takes the sizes of the mockup. Prose marks text and
/// Toile marks Select on the accent, and Trame marks no mode. Insert opens a
/// menu and is no mode, so it sets no pressed state. Toile alone draws one
/// rule, after the eight modes, their two openers and Insert.
#[wasm_bindgen_test]
async fn the_creation_bar_takes_the_shape_of_the_mockup() {
    use ambre_bus::DocType;
    for kind in [DocType::Prose, DocType::Trame, DocType::Toile] {
        let edges = creation_edges(kind, ambre_chrome::DockSide::Right).await;
        assert!(!edges.buttons.is_empty(), "{kind:?}");
        assert!(
            (edges.bar.height() - 48.0).abs() < 0.5,
            "{kind:?}: a bar of 48 px, read {}",
            edges.bar.height()
        );
        assert_eq!(edges.radius, "12px", "{kind:?}");
        // An entry that opens a menu is wider by its arrow (`CHROME-501`).
        for (i, b) in edges.buttons.iter().enumerate() {
            // The arrow of Shapes is a narrow button of its own (`CHROME-291`).
            let wide = if b.arrow {
                b.width >= 20.0 && b.width < 30.0
            } else if b.split {
                b.width > 40.0 && b.width < 60.0
            } else {
                (b.width - 36.0).abs() < 0.5
            };
            assert!(
                wide && (b.height - 36.0).abs() < 0.5,
                "{kind:?}: button {i} is {} x {}",
                b.width,
                b.height
            );
        }
        let splits = edges.buttons.iter().filter(|b| b.split).count();
        assert_eq!(
            splits,
            if kind == DocType::Toile { 2 } else { 0 },
            "{kind:?}"
        );
        let pressed: Vec<Option<&str>> =
            edges.buttons.iter().map(|b| b.pressed.as_deref()).collect();
        match kind {
            DocType::Trame => assert!(pressed.iter().all(Option::is_none), "{pressed:?}"),
            _ => {
                assert_eq!(pressed.first(), Some(&Some("true")), "{kind:?}");
                assert!(
                    edges
                        .buttons
                        .iter()
                        .skip(1)
                        .all(|b| b.pressed.as_deref() == Some("false")
                            || (b.opener && b.pressed.is_none())),
                    "{kind:?}: {pressed:?}"
                );
            }
        }
        for (i, b) in edges.buttons.iter().enumerate() {
            let on = b.pressed.as_deref() == Some("true");
            assert_eq!(
                b.ground == edges.accent,
                on,
                "{kind:?}: button {i} on {} against the accent {}",
                b.ground,
                edges.accent
            );
        }
        let rules: &[usize] = match kind {
            DocType::Toile => &[11],
            _ => &[],
        };
        assert_eq!(edges.rules, rules, "{kind:?}");
    }
}

/// `CHROME-153`: Prose, Trame and Toile each lay out the one creation bar.
/// It sits centred at the bottom of the content, beside a panel on either side.
/// The bars share one height and one bottom edge. `CHROME-152`: each holds
/// every command its table homes in the creation bar, in order, and no other.
#[wasm_bindgen_test]
async fn the_three_pages_lay_out_one_creation_bar_at_one_place() {
    use ambre_bus::DocType;
    use ambre_chrome::DockSide;
    let mut shapes = Vec::new();
    for kind in [DocType::Prose, DocType::Trame, DocType::Toile] {
        for side in [DockSide::Right, DockSide::Left] {
            let edges = creation_edges(kind, side).await;
            let (canvas, bar) = (&edges.canvas, &edges.bar);
            let centre = |r: &web_sys::DomRect| r.left() + r.width() / 2.0;
            assert!(
                (centre(bar) - centre(canvas)).abs() < 1.0,
                "{kind:?} {side:?}: the bar is centred on the content"
            );
            let gap = canvas.bottom() - bar.bottom();
            assert!(
                gap > 0.0 && gap < 24.0,
                "{kind:?} {side:?}: the bar sits on the bottom edge, {gap} px above it"
            );
            assert!(
                bar.left() >= canvas.left() && bar.right() <= canvas.right(),
                "{kind:?} {side:?}: the panel covers none of the bar"
            );
            assert!(
                edges.covered.is_some(),
                "{kind:?} {side:?}: the bar publishes its box"
            );
            let homed = ambre_chrome::creation_entries(super::app_root::palette_table(kind));
            assert_eq!(
                edges.reaches.len(),
                homed.len(),
                "{kind:?}: {:?}",
                edges.reaches
            );
            for (mark, command) in edges.reaches.iter().zip(&homed) {
                assert!(
                    ambre_chrome::commands::Reach::Command(command.id).matches_marker(mark),
                    "{kind:?}: {mark} for {:?}",
                    command.id
                );
            }
            shapes.push((bar.height(), gap));
        }
    }
    let (height, gap) = shapes[0];
    for (h, g) in &shapes {
        assert!(
            (h - height).abs() < 0.5 && (g - gap).abs() < 0.5,
            "one shape: {shapes:?}"
        );
    }
}

/// What the shell stylesheet shows of a context menu in a frame of one
/// width. It holds the width, whether the chord, the head and the scrim
/// show, and the top edge of the scrim. It also holds the height of the
/// row and the size of its chord.
struct MenuLook {
    width: i32,
    row: f64,
    chord_size: String,
    chord: bool,
    head: bool,
    scrim: bool,
    scrim_top: Option<f64>,
}

/// Open a context menu of one chorded row in a frame of `width` pixels,
/// under the theme and the shell stylesheet, in `theme`. A title and a
/// count head it. Read what shows of it.
async fn menu_look_at(width: u32, theme: &str) -> MenuLook {
    const CHORDS: &[ambre_chrome::commands::KeyBinding] =
        &[ambre_chrome::commands::KeyBinding::primary(
            ambre_chrome::commands::KeyChar::C,
        )];
    let frame: web_sys::HtmlIFrameElement = document()
        .create_element("iframe")
        .unwrap()
        .dyn_into()
        .unwrap();
    let style = format!("width:{width}px;height:{HEIGHT}px;border:0");
    frame.set_attribute("style", &style).unwrap();
    document().body().unwrap().append_child(&frame).unwrap();
    let inner = frame.content_document().unwrap();
    let sheet = inner.create_element("style").unwrap();
    sheet.set_text_content(Some(&format!("{TOKENS}\n{STYLES}")));
    inner.head().unwrap().append_child(&sheet).unwrap();
    inner
        .document_element()
        .unwrap()
        .set_attribute("data-theme", theme)
        .unwrap();

    let pos = RwSignal::new(Some(css_point(20.0, 20.0)));
    let copy = Command {
        id: StaticKey::<Commands>::new("clipboard.copy"),
        title: ambre_chrome::commands::TitleWords {
            en: "Copy",
            fr: "Copy",
        },
        icon: None,
        trigger: ambre_chrome::commands::Trigger::Chords,
        keybindings: CHORDS,
        category: StaticKey::<Categories>::new("edit"),
        home: Home::ContextMenu,
        description: None,
    };
    let entries = Signal::stored(vec![
        MenuEntry::command_chorded(&copy, &ambre_chrome::language()),
        MenuEntry::note(ambre_chrome::MenuNote::AfterClipboard),
    ]);
    let title = Some(Signal::stored("Cells".to_owned()));
    let count = Some(Signal::stored("12 cells".to_owned()));
    let handle = mount_to(inner.body().unwrap(), move || {
        view! {
            <ContextMenu pos=pos entries=entries on_command=Callback::new(|_| {}) title=title count=count />
        }
    });
    leptos::task::tick().await;
    let _ = frame.offset_width();
    let shown = |sel: &str| {
        inner
            .query_selector(sel)
            .unwrap()
            .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok())
            .is_some_and(|e| e.offset_height() > 0)
    };
    let menu: web_sys::HtmlElement = inner
        .query_selector(".ambre-ctx-menu")
        .unwrap()
        .expect("the menu is on screen")
        .dyn_into()
        .unwrap();
    let view = frame.content_window().unwrap();
    let chord = inner
        .query_selector(".ambre-ctx-kbd .ambre-kbd")
        .unwrap()
        .expect("the chord");
    let look = MenuLook {
        width: menu.offset_width(),
        row: inner
            .query_selector(".ambre-ctx-item")
            .unwrap()
            .expect("the row")
            .get_bounding_client_rect()
            .height(),
        chord_size: view
            .get_computed_style(&chord)
            .unwrap()
            .unwrap()
            .get_property_value("font-size")
            .unwrap(),
        chord: shown(".ambre-ctx-kbd"),
        head: shown(".ambre-ctx-sheet-head"),
        scrim: shown(".ambre-ctx-scrim"),
        scrim_top: inner
            .query_selector(".ambre-ctx-scrim")
            .unwrap()
            .map(|e| e.get_bounding_client_rect().top()),
    };
    pos.set(None);
    leptos::task::tick().await;
    drop(handle);
    frame.remove();
    look
}

/// On a desktop the context menu floats at 252 pixels or more, its rows show
/// their chord, and it shows no sheet head (`CHROME-353`, `CHROME-356`). On a
/// phone a row shows no chord (`CHROME-354`). The sheet rises over a scrim,
/// headed by the title and the count of the selection (`CHROME-359`). The
/// scrim starts under the header, which it leaves bare (`CHROME-377`).
#[wasm_bindgen_test]
async fn the_menu_floats_at_the_mockup_width_and_rises_as_a_headed_sheet_on_a_phone() {
    let desk = menu_look_at(1280, "light").await;
    assert!(desk.width >= 252, "the desktop menu is {} px", desk.width);
    assert!(desk.chord, "a desktop row shows its chord");
    assert!(!desk.head && !desk.scrim, "a desktop menu floats");
    let phone = menu_look_at(360, "light").await;
    assert!(!phone.chord, "a phone row shows no chord");
    assert!(phone.head, "the phone sheet shows its head");
    assert!(phone.scrim, "the phone sheet lies over a scrim");
    assert_eq!(
        phone.scrim_top,
        Some(48.0),
        "the scrim leaves the header bare"
    );
}

/// On a desktop a chorded row of the context menu is 32 px tall
/// (`CHROME-598`). Its chord is set at 12 px (`CHROME-603`). Both themes
/// hold it.
#[wasm_bindgen_test]
async fn a_desktop_row_of_the_context_menu_is_32_px_tall() {
    for theme in ["light", "dark"] {
        let look = menu_look_at(1280, theme).await;
        assert!(look.chord, "{theme}: the row shows its chord");
        assert!(
            (look.row - 32.0).abs() <= 1.0,
            "{theme}: the row is {} px tall",
            look.row
        );
        assert_eq!(look.chord_size, "12px", "{theme}");
    }
}

/// `CHROME-757`: a menu of forty rows is no taller than the window, and
/// scrolls to its last row.
#[wasm_bindgen_test]
fn a_menu_taller_than_the_window_scrolls() {
    let rows = "<li class='ambre-ctx-item'>Row</li>".repeat(40);
    let menu = format!("<ul class='ambre-ctx-menu' style='left:0;top:0'>{rows}</ul>");
    let asked = [
        (".ambre-ctx-menu", "height"),
        (".ambre-ctx-menu", "overflow-y"),
    ];
    let found = computed_in(1280, &menu, &asked);
    assert_eq!(found, [format!("{HEIGHT}px"), "auto".into()]);
}

/// The computed value of each `(selector, property)` of `asked` in `markup`,
/// laid out under the shell stylesheet in a frame of `width`.
fn computed_in(width: u32, markup: &str, asked: &[(&str, &str)]) -> Vec<String> {
    let frame: web_sys::HtmlIFrameElement = document()
        .create_element("iframe")
        .unwrap()
        .dyn_into()
        .unwrap();
    frame
        .set_attribute(
            "style",
            &format!("width:{width}px;height:{HEIGHT}px;border:0"),
        )
        .unwrap();
    document().body().unwrap().append_child(&frame).unwrap();
    let inner = frame.content_document().unwrap();
    let sheet = inner.create_element("style").unwrap();
    sheet.set_text_content(Some(&format!("{TOKENS}\n{STYLES}")));
    inner.head().unwrap().append_child(&sheet).unwrap();
    inner.body().unwrap().set_inner_html(markup);
    let view = frame.content_window().unwrap();
    let out = asked
        .iter()
        .map(|(sel, property)| {
            let el = inner.query_selector(sel).unwrap().expect("in the markup");
            view.get_computed_style(&el)
                .unwrap()
                .unwrap()
                .get_property_value(property)
                .unwrap()
        })
        .collect();
    frame.remove();
    out
}

/// The computed `display` of each of `selectors` in `markup`.
fn displays(width: u32, markup: &str, selectors: &[&str]) -> Vec<String> {
    let asked: Vec<(&str, &str)> = selectors.iter().map(|s| (*s, "display")).collect();
    computed_in(width, markup, &asked)
}

/// `CHROME-497`. On a phone a status bar with no sheet tabs shows none. The
/// band of Trame keeps its tabs and its zoom, with no view toggle and no
/// figure. A desktop shows every part.
#[wasm_bindgen_test]
fn a_phone_keeps_the_status_bar_of_trame_alone_and_its_tabs_and_zoom() {
    let board = r#"<div class="ambre-statusbar"><span class="statusbar-stats"></span>
        <button class="statusbar-toggle">Grid</button></div>"#;
    let sheet = r#"<div class="ambre-statusbar"><div class="statusbar-tabs">
        <span class="tab active">Expenses</span></div><span class="statusbar-stats"></span>
        <button class="statusbar-toggle">Gridlines</button>
        <span class="statusbar-zoom"><button class="statusbar-zoom-btn">100%</button></span></div>"#;
    assert_eq!(displays(390, board, &[".ambre-statusbar"]), ["none"]);
    assert_eq!(displays(1280, board, &[".ambre-statusbar"]), ["flex"]);
    let parts = [
        ".ambre-statusbar",
        ".statusbar-tabs",
        ".statusbar-zoom",
        ".statusbar-toggle",
        ".statusbar-stats",
    ];
    assert_eq!(
        displays(390, sheet, &parts),
        ["flex", "flex", "flex", "none", "none"]
    );
    assert_eq!(
        displays(1280, sheet, &parts),
        ["flex", "flex", "flex", "flex", "flex"]
    );
}

/// The colour no ground and no border reads as.
const CLEAR: &str = "rgba(0, 0, 0, 0)";

/// `CHROME-492`: a button of a context bar is flat at rest, with no border
/// and no ground, as the mockup's floating bar draws it.
#[wasm_bindgen_test]
fn a_context_bar_draws_flat_buttons() {
    let bars = r#"<div class="ambre-format-bar"><button class="ambre-icon-button a"></button>
        <span class="ambre-select"><button class="ambre-select-trigger b"></button></span></div>
        <div class="ambre-selbar"><button class="ambre-icon-button c"></button></div>"#;
    let asked: Vec<(&str, &str)> = [".a", ".b", ".c"]
        .into_iter()
        .flat_map(|sel| [(sel, "background-color"), (sel, "border-top-color")])
        .collect();
    assert!(
        computed_in(1280, bars, &asked).iter().all(|v| v == CLEAR),
        "{:?}",
        computed_in(1280, bars, &asked)
    );
}

/// `CHROME-493`, `CHROME-495`, `CHROME-496`. In a section, the family and
/// the size share one box with one arrow. A segment bar is one joined box,
/// with no gap and no raised segment. A split button is one box, and its
/// halves draw no border of their own.
#[wasm_bindgen_test]
fn a_section_joins_the_font_the_segments_and_the_split_button() {
    let section = r#"<div class="ambre-ctx-section-body">
        <span class="ambre-font-field">
            <span class="ambre-kit-control"><span class="ambre-font"><span class="ambre-select">
                <button class="ambre-select-trigger family"><span>Noto Sans</span><svg class="fa"></svg></button>
            </span></span></span>
            <span class="ambre-kit-control"><span class="ambre-font-size"><span class="ambre-select">
                <button class="ambre-select-trigger size"><span>11</span><svg class="sa"></svg></button>
            </span></span></span>
        </span>
        <span class="ambre-segments"><button aria-checked="true" class="on"></button><button class="off"></button></span>
        <span class="ambre-kit-control ambre-split"><button class="ambre-icon-button half"></button><button class="ambre-icon-button arrow"></button></span>
        </div>"#;
    assert_eq!(
        computed_in(
            1280,
            section,
            &[
                (".ambre-font-field", "border-top-width"),
                (".family", "border-top-width"),
                (".size", "border-top-width"),
                (".fa", "display"),
                (".sa", "display"),
                (".ambre-segments", "column-gap"),
                (".on", "box-shadow"),
                (".ambre-split", "border-top-width"),
                (".half", "border-top-width"),
                (".arrow", "border-left-width"),
            ],
        ),
        [
            "1px", "0px", "0px", "none", "block", "0px", "none", "1px", "0px", "1px"
        ]
    );
}

/// `CHROME-504`: a list alone in a section spans both columns, and a font
/// list fills its control column.
#[wasm_bindgen_test]
fn a_lone_list_and_a_font_list_take_the_width_of_the_section() {
    let section = r#"<div class="ambre-ctx-section-body">
        <span class="ambre-select alone"></span>
        <div class="ambre-kit-field"><span class="ambre-kit-label">Font</span>
            <div class="ambre-kit-control"><span class="ambre-kit-font font"></span></div></div>
        </div>"#;
    assert_eq!(
        computed_in(
            1280,
            section,
            &[
                (".alone", "grid-column-start"),
                (".alone", "grid-column-end"),
                (".font", "flex-grow")
            ],
        ),
        ["1", "-1", "1"]
    );
}
