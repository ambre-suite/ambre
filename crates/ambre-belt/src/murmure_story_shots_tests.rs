//! The pictures of the screens of a channel in the real app (the Murmure
//! channels and pins specs). They show its pins, its topic, its departures and
//! its hidden group. No CI job runs them. The recipe murmure-story-shots does,
//! and a person looks at them beside the Murmure spaces mockup under
//! `research/mockups`.

use super::message_link::menu_row;
use super::private_channel::{channel_act, create_private, invite_into};
use super::*;
use crate::murmure_shots::tests::{DEVICES, Device, THEMES, app_theme, capture, emulate, to_list};

/// A name and a topic at the edge of what a member may write.
const LONG_NAME: &str = "website-launch-press-kit-photos-texts-and-translations";
const LONG_TOPIC: &str = "Everything about the launch of January 12: the press kit, the \
    photos, the texts, the translations and who signs each of them off";

/// The screens, in the order the pages reach them.
const SCREENS: [&str; 16] = [
    "sidebar",
    "hidden",
    "new-private",
    "ready",
    "pins",
    "pins-empty",
    "menu",
    "topic",
    "topic-list",
    "long",
    "leave",
    "next-owner",
    "erase",
    "direct-menu",
    "direct-name",
    "direct-leave",
];

/// Clicks each of `selectors` in turn, once it shows.
async fn click_each(page: &Page, selectors: &[&str]) {
    for selector in selectors {
        click_shown(page, selector).await;
    }
}

/// Opens the menu of the channel `name`, then its act `act`.
async fn act(page: &Page, name: &str, act: &str) {
    open(page, name).await;
    let row = format!(".murmure-channel-act[data-act=\"{act}\"]");
    click_each(page, &[".murmure-channel-menu-toggle", &row]).await;
    if act != "pins" {
        // The leave of a private channel waits for the list of its members.
        page.browser
            .wait_for(
                "the dialog of the act",
                "return !!document.querySelector('dialog[open]');",
                STEP,
            )
            .await;
    }
}

/// Gives the open channel the topic `topic` in the new category `category`.
async fn place(page: &Page, topic: &str, category: &str) {
    channel_act(page, "place").await;
    type_in(page, ".murmure-placing-topic", topic).await;
    click_each(
        page,
        &[
            ".murmure-placing .ambre-select-trigger",
            ".murmure-placing .ambre-select-option:last-child",
        ],
    )
    .await;
    type_in(page, ".murmure-placing-category", category).await;
    press(page, &[ENTER]).await;
    page.browser
        .wait_for(
            "the topic saved",
            "return !document.querySelector('dialog[open]');",
            STEP,
        )
        .await;
}

/// Types `text` in the field `selector`.
async fn type_in(page: &Page, selector: &str, text: &str) {
    private_channel::tap(page, selector).await;
    let keys: Vec<String> = text.chars().map(String::from).collect();
    press(page, &keys.iter().map(String::as_str).collect::<Vec<_>>()).await;
}

/// Puts `page` on `screen`. `other` is who the direct message is with.
async fn reach(page: &Page, screen: &str, other: &str) {
    match screen {
        "sidebar" | "hidden" => {
            open(page, "design").await;
            to_list(page).await;
            if screen == "hidden" {
                click_shown(
                    page,
                    ".murmure-section[data-group=hidden] .murmure-section-title",
                )
                .await;
            }
        }
        "new-private" => {
            to_list(page).await;
            click_shown(
                page,
                ".murmure-section[data-group=private] .murmure-section-add",
            )
            .await;
        }
        "ready" => open(page, "budget-2027").await,
        "pins" => {
            open(page, "design").await;
            click_shown(page, ".murmure-pins-toggle").await;
        }
        "pins-empty" => act(page, LONG_NAME, "pins").await,
        "menu" => {
            open(page, "design").await;
            click_shown(page, ".murmure-channel-menu-toggle").await;
        }
        "topic" => act(page, "design", "place").await,
        "topic-list" => {
            act(page, "leadership", "place").await;
            click_shown(page, ".murmure-placing .ambre-select-trigger").await;
        }
        "long" => open(page, LONG_NAME).await,
        "leave" => act(page, "reading", "leave").await,
        "next-owner" => act(page, "leadership", "leave").await,
        "erase" => act(page, "budget-2027", "leave").await,
        "direct-menu" => {
            open(page, other).await;
            click_shown(page, ".murmure-channel-menu-toggle").await;
        }
        "direct-name" => act(page, other, "name").await,
        "direct-leave" => act(page, other, "leave").await,
        _ => panic!("no screen {screen}"),
    }
}

/// Closes what a screen left open, as Escape and its controls do.
async fn close(page: &Page, screen: &str) {
    if screen == "hidden" {
        click_shown(
            page,
            ".murmure-section[data-group=hidden] .murmure-section-title",
        )
        .await;
    }
    if screen == "menu" || screen == "direct-menu" {
        press(page, &["\u{E00C}"]).await;
    }
    page.browser
        .wait_for(
            "no panel and no dialog",
            "const d = document.querySelector('dialog[open]'); \
             const c = d && d.querySelector('.ambre-btn-secondary, .murmure-new-channel-cancel'); \
             if (c) { c.click(); return false; } \
             const p = document.querySelector('.murmure-pins .murmure-thread-close'); \
             if (p) { p.click(); return false; } \
             if (document.querySelector('.murmure-channel-act')) return false; \
             return !d;",
            STEP,
        )
        .await;
}

/// Writes the picture `name` of `page` in `dir`.
async fn shoot(page: &Page, dir: &std::path::Path, name: &str, device: &Device, theme: &str) {
    // The page lays out the new screen and paints its canvas again.
    tokio::time::sleep(std::time::Duration::from_millis(900)).await;
    let png = capture(&page.browser, None).await;
    let file = dir.join(format!("{name}-{}-{theme}.png", device.name));
    std::fs::write(file, png).expect("a picture written");
}

/// Writes a picture of `page` as it stands, on each device and in each theme.
async fn shoot_all(page: &Page, dir: &std::path::Path, name: &str) {
    for theme in THEMES {
        emulate(&page.browser, &DEVICES[0], theme).await;
        app_theme(page, theme).await;
        for device in &DEVICES {
            emulate(&page.browser, device, theme).await;
            shoot(page, dir, name, device, theme).await;
        }
    }
}

/// Deletes the public channel `design` of `page`, and writes the trash that
/// names it.
async fn trash(page: &Page, dir: &std::path::Path) {
    emulate(&page.browser, &DEVICES[0], "light").await;
    open(page, "design").await;
    channel_act(page, "delete").await;
    page.wait_toast("is in the trash").await;
    page.browser.goto(&format!("{}/", page.origin)).await;
    private_channel::tap(page, "button.ambre-home-nav:last-of-type").await;
    shoot_all(page, dir, "trash").await;
}

/// Writes the card that asks for an invite link, in place of a document.
async fn link_card(dir: &std::path::Path) {
    let owner = Page::new_document("prose").await;
    let bob = user();
    let page = Page::home(owner.relay()).await;
    page.sign_in(&bob).await;
    owner.share_with(&bob).await;
    let link = owner.invite_link().await;
    let address = link.split('#').next().expect("a path");
    page.browser
        .goto(&format!("{}{address}", page.origin))
        .await;
    page.browser
        .wait_for(
            "the card",
            "return !!document.querySelector('.ambre-gone-card');",
            STEP,
        )
        .await;
    shoot_all(&page, dir, "link-card").await;
}

/// Writes the pictures of [`SCREENS`], then those of a direct message one side
/// left, from each side.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "writes the pictures of the channel screens for a person; run just murmure-story-shots"]
async fn write_the_story_shots() {
    let dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/murmure-story-shots");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a directory for the pictures");
    let tag = uuid::Uuid::new_v4().simple().to_string();
    let named = |name: &str| format!("{name} {}", &tag[..4]);
    let (lea, karim) = (named("L\u{e9}a Martin"), named("Karim Bensa\u{ef}d"));
    let relay = Arc::new(Relay::start().await);
    let page = murmure(Arc::clone(&relay), &lea).await;
    let other = murmure(Arc::clone(&relay), &karim).await;

    space_with_channel(&page, "North Studio", "design", &karim, &other).await;
    click_shown(&page, ".murmure-invite-link-close").await;
    open(&other, "design").await;
    send(
        &page,
        CHANNEL,
        "The review moves to Thursday, 3 pm, in room 4.",
    )
    .await;
    menu_row(&page, "The review moves", "Pin to the channel").await;
    send(
        &other,
        CHANNEL,
        "Option B. The count sits next to the name.",
    )
    .await;
    read_latest(&page, CHANNEL, "Option B").await;
    menu_row(&page, "Option B", "Pin to the channel").await;
    place(&page, "Final reviews on Tuesday", "Product").await;
    prompt(&page, ".murmure-space", "murmure-new-channel", LONG_NAME).await;
    open(&page, LONG_NAME).await;
    place(&page, LONG_TOPIC, "Marketing").await;
    prompt(&page, ".murmure-space", "murmure-new-channel", "wasm").await;
    act(&page, "wasm", "hide").await;
    click_shown(&page, ".murmure-hide-confirm").await;
    create_private(&page, "leadership").await;
    send(&page, CHANNEL, "The budget is due on Friday.").await;
    invite_into(&page, &other, "leadership").await;
    create_private(&page, "budget-2027").await;
    // The first message to a member confirms their key, and the invite that
    // follows then asks nothing.
    message_member(&other, &lea).await;
    assert_eq!(wait_direct(&page).await, karim);
    create_private(&other, "reading").await;
    invite_into(&other, &page, "reading").await;
    open(&page, &karim).await;
    send(&page, CHANNEL, "Can you look at the two options?").await;
    // Two channels hold something new for the sidebar.
    open(&other, "leadership").await;
    send(&other, CHANNEL, "I send it tonight.").await;

    for theme in THEMES {
        emulate(&page.browser, &DEVICES[0], theme).await;
        app_theme(&page, theme).await;
        for device in &DEVICES {
            emulate(&page.browser, device, theme).await;
            for screen in SCREENS {
                reach(&page, screen, &karim).await;
                shoot(&page, &dir, screen, device, theme).await;
                close(&page, screen).await;
            }
        }
    }

    emulate(&page.browser, &DEVICES[0], "light").await;
    open(&other, &lea).await;
    act(&page, &karim, "leave").await;
    private_channel::tap(&page, ".ambre-departure-confirm").await;
    for (side, name, shown) in [
        (&page, "direct-left", ".murmure-gone .murmure-write-to"),
        (&other, "direct-alone", ".murmure-alone"),
    ] {
        side.browser
            .wait_for(
                name,
                &format!("return !!document.querySelector('{shown}');"),
                STEP,
            )
            .await;
        shoot_all(side, &dir, name).await;
    }
    trash(&page, &dir).await;
    link_card(&dir).await;
    println!("MURMURE-STORY-SHOTS {}", dir.display());
}

/// Writes the alert of a call over a Prose document, under a short name and under a long one.
/// Then it writes the line of the call nobody answered.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "writes the pictures of a ring for a person; run just murmure-story-shots"]
async fn write_the_ring_shots() {
    let dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/murmure-story-shots");
    std::fs::create_dir_all(&dir).expect("a directory for the pictures");
    let tag = uuid::Uuid::new_v4().simple().to_string();
    let sfu = crate::call::Sfu::start(None).await;
    for (name, caller) in [
        ("ring", "L\u{e9}a Martin"),
        (
            "ring-long",
            "Maximilien-Alexandre de la Rochefoucauld-Montbel",
        ),
    ] {
        let relay = Arc::new(Relay::start_with(&sfu.relay_env()).await);
        let ada = format!("{caller} {}", &tag[..4]);
        let (ada_page, bob_page) = ring::the_document_of(relay, &ada, &user()).await;
        ring::ring(&ada_page, &bob_page, &ada).await;
        shoot_all(&bob_page, &dir, name).await;
        private_channel::tap(&ada_page, ".murmure-channel-header .murmure-call-hang-up").await;
        bob_page.wait_toast("called you at").await;
        shoot_all(&bob_page, &dir, &format!("{name}-missed")).await;
    }
}

/// Writes the choice of what a channel notifies of. The pictures show its row in the menu, then
/// the dialog on a channel and on a direct message. The sidebar comes last, once the channel
/// notifies of nothing: a member wrote to everyone there, which the badge still counts.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "writes the pictures of the levels of a channel for a person; run just murmure-story-shots"]
async fn write_the_level_shots() {
    let dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/murmure-story-shots");
    std::fs::create_dir_all(&dir).expect("a directory for the pictures");
    let tag = uuid::Uuid::new_v4().simple().to_string();
    let named = |name: &str| format!("{name} {}", &tag[..4]);
    let (lea, karim) = (named("L\u{e9}a Martin"), named("Karim Bensa\u{ef}d"));
    let relay = Arc::new(Relay::start().await);
    let page = murmure(Arc::clone(&relay), &lea).await;
    let other = murmure(relay, &karim).await;
    space_with_channel(&page, "North Studio", "design", &karim, &other).await;
    click_shown(&page, ".murmure-invite-link-close").await;
    prompt(&page, ".murmure-space", "murmure-new-channel", LONG_NAME).await;
    open(&other, "design").await;
    message_member(&other, &lea).await;
    assert_eq!(wait_direct(&page).await, karim);
    for theme in THEMES {
        emulate(&page.browser, &DEVICES[0], theme).await;
        app_theme(&page, theme).await;
        for device in &DEVICES {
            emulate(&page.browser, device, theme).await;
            open(&page, "design").await;
            click_shown(&page, ".murmure-channel-menu-toggle").await;
            shoot(&page, &dir, "level-menu", device, theme).await;
            press(&page, &["\u{E00C}"]).await;
            for (screen, channel) in [
                ("level-channel", "design"),
                ("level-long", LONG_NAME),
                ("level-direct", karim.as_str()),
            ] {
                act(&page, channel, "notify").await;
                shoot(&page, &dir, screen, device, theme).await;
                private_channel::tap(&page, ".murmure-levels-close").await;
            }
        }
    }
    emulate(&page.browser, &DEVICES[0], "light").await;
    app_theme(&page, "light").await;
    act(&page, "design", "notify").await;
    private_channel::tap(&page, "dialog[open] .murmure-level[data-level=none]").await;
    shoot(&page, &dir, "level-chosen", &DEVICES[0], "light").await;
    private_channel::tap(&page, ".murmure-levels-close").await;
    open(&page, LONG_NAME).await;
    leave_pane(&other).await;
    open(&other, "design").await;
    super::opposites::mention_everyone(&other, "the review starts").await;
    page.browser
        .wait_for(
            "the mention counted at Nothing",
            "return document.querySelector('.murmure-mention-badge')?.textContent;",
            STEP,
        )
        .await;
    for theme in THEMES {
        for device in &DEVICES {
            emulate(&page.browser, device, theme).await;
            app_theme(&page, theme).await;
            to_list(&page).await;
            shoot(&page, &dir, "level-sidebar", device, theme).await;
        }
    }
}
