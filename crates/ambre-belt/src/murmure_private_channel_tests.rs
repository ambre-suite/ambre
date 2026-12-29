//! A private channel, from the dialog that creates it to the member who reads
//! it (the Murmure channels spec), under a real mouse and keyboard.

use super::*;

/// Clicks the middle of the control `selector` with the mouse, once it shows,
/// takes a press and nothing covers it.
pub(super) async fn tap(page: &Page, selector: &str) {
    let named = Value::String(selector.to_owned());
    let at = page
        .browser
        .wait_for(
            &format!("the control {named} under the mouse"),
            &format!(
                "const b = document.querySelector({named}); if (!b || b.disabled) return false; \
                 const r = b.getBoundingClientRect(); if (!r.width) return false; \
                 const x = r.x + r.width / 2, y = r.y + r.height / 2; \
                 return b.contains(document.elementFromPoint(x, y)) ? [x, y] : false;"
            ),
            STEP,
        )
        .await;
    let at = (
        at[0].as_f64().expect("an abscissa"),
        at[1].as_f64().expect("an ordinate"),
    );
    page.browser.perform(json!([drag(at, at, 0)])).await;
}

/// Creates the private channel `name` from the `+` of its group, and opens it.
pub(super) async fn create_private(page: &Page, name: &str) {
    tap(
        page,
        ".murmure-section[data-group=\"private\"] .murmure-section-add",
    )
    .await;
    tap(page, ".murmure-new-channel-field").await;
    let mut keys: Vec<String> = name.chars().map(String::from).collect();
    keys.push(ENTER.to_owned());
    press(page, &keys.iter().map(String::as_str).collect::<Vec<_>>()).await;
    open(page, name).await;
}

/// Invites the one other member of the space into the private channel `name`,
/// and opens it on their page.
pub(super) async fn invite_into(owner: &Page, invited: &Page, name: &str) {
    open(owner, name).await;
    tap(owner, ".murmure-invite-toggle").await;
    tap(owner, ".murmure-invite-picker .murmure-member-open").await;
    // Its name opens under a key the log vouches for (`SYNC-291`), and their page
    // walks that log at the first open. The entry has no name until then.
    let entry = entry_js("Private channel");
    let click = format!("const e = {entry}; if (!e) return false; e.click(); return true;");
    invited
        .browser
        .wait_for("the channel they were invited into", &click, STEP)
        .await;
    open(invited, name).await;
}

/// Presses the act `act` in the menu that the name of the channel opens.
pub(super) async fn channel_act(page: &Page, act: &str) {
    tap(page, ".murmure-channel-menu-toggle").await;
    tap(page, &format!(".murmure-channel-act[data-act=\"{act}\"]")).await;
}

/// `MURMURE-969`, `MURMURE-971`, `MURMURE-972`: Ada creates a private channel
/// from the `+` of the private group, and writes in it. Bob is a member of the
/// space, and sees nothing of it. She invites him, and he reads what she wrote
/// before. The member list of each names the two of them (`MURMURE-976`).
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_private_channel_shows_to_the_member_invited_alone() {
    let relay = Arc::new(Relay::start().await);
    let (ada, bob) = (user(), user());
    let ada_page = murmure(Arc::clone(&relay), &ada).await;
    let bob_page = murmure(Arc::clone(&relay), &bob).await;
    space_with_channel(&ada_page, "Belt", "general", &bob, &bob_page).await;
    open(&bob_page, "general").await;

    create_private(&ada_page, "budget").await;
    tap(&ada_page, ".murmure-channel-ready .murmure-ready-invite").await;
    tap(&ada_page, ".murmure-invite-toggle").await;
    send(&ada_page, CHANNEL, "Before the invite").await;
    ada_page
        .browser
        .wait_for(
            "no card over a channel with a message",
            "return !document.querySelector('.murmure-channel-ready');",
            STEP,
        )
        .await;

    // A message in the channel they share says Bob's page took in all that came
    // before it.
    open(&ada_page, "general").await;
    send(&ada_page, CHANNEL, "In the open").await;
    read_latest(&bob_page, CHANNEL, "In the open").await;
    let told = bob_page
        .browser
        .script(
            "return document.querySelector('.ambre-sidebar').textContent;",
            json!([]),
        )
        .await;
    assert!(
        !told.as_str().expect("the sidebar").contains("budget"),
        "{told}"
    );

    invite_into(&ada_page, &bob_page, "budget").await;
    read_latest(&bob_page, CHANNEL, "Before the invite").await;
    send(&bob_page, CHANNEL, "Now I read it").await;
    read_latest(&ada_page, CHANNEL, "Now I read it").await;

    // Each of them reads who holds the key, from the log their page walked.
    for page in [&ada_page, &bob_page] {
        tap(page, ".murmure-members-toggle").await;
        page.browser
            .wait_for(
                "the two who hold the key",
                "return document.querySelector('.murmure-members-claim') \
                   ?.textContent.includes('Only these 2 people hold the key of budget.') \
                   && document.querySelectorAll('.murmure-members-signed li').length === 2;",
                STEP,
            )
            .await;
    }
}

/// `SYNC-418`, `SYNC-421`, `SYNC-396`: Ada alone owns a private channel, and leaves it from
/// its menu. The dialog has her name Bob, who reads on and owns the channel
/// from then on. He deletes it, and the undo of the toast brings it back.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn the_only_owner_names_the_next_one_who_deletes_and_restores_the_channel() {
    let relay = Arc::new(Relay::start().await);
    let (ada, bob) = (user(), user());
    let ada_page = murmure(Arc::clone(&relay), &ada).await;
    let bob_page = murmure(Arc::clone(&relay), &bob).await;
    space_with_channel(&ada_page, "Belt", "general", &bob, &bob_page).await;
    open(&bob_page, "general").await;
    create_private(&ada_page, "budget").await;
    send(&ada_page, CHANNEL, "Before the leave").await;
    invite_into(&ada_page, &bob_page, "budget").await;
    read_latest(&bob_page, CHANNEL, "Before the leave").await;

    channel_act(&ada_page, "leave").await;
    tap(&ada_page, ".ambre-heir").await;
    tap(&ada_page, ".ambre-departure-confirm").await;
    let gone = format!("return !{};", entry_js("budget"));
    ada_page
        .browser
        .wait_for("the channel left the sidebar of Ada", &gone, STEP)
        .await;
    send(&bob_page, CHANNEL, "I read on").await;

    // His menu offers the delete once his page knows that he owns the channel.
    channel_act(&bob_page, "delete").await;
    bob_page
        .browser
        .wait_for("the channel out of the sidebar of Bob", &gone, STEP)
        .await;
    tap(&bob_page, ".ambre-toast button").await;
    open(&bob_page, "budget").await;
    read_latest(&bob_page, CHANNEL, "I read on").await;
}

/// `SYNC-436`: Ada deletes a public channel. The trash of her home names it, on
/// a page that never opened the space.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_deleted_public_channel_keeps_its_name_in_the_trash() {
    let relay = Arc::new(Relay::start().await);
    let ada = user();
    let page = murmure(relay, &ada).await;
    prompt(&page, "body", "murmure-new-space", "Belt").await;
    prompt(&page, ".murmure-space", "murmure-new-channel", "roadmap").await;
    open(&page, "roadmap").await;
    channel_act(&page, "delete").await;
    page.wait_toast("is in the trash").await;
    page.browser.goto(&format!("{}/", page.origin)).await;
    tap(&page, "button.ambre-home-nav:last-of-type").await;
    page.browser
        .wait_for(
            "the name of the channel in the trash",
            "return [...document.querySelectorAll('.ambre-home-name')] \
               .map(e => e.textContent).join() === 'roadmap';",
            STEP,
        )
        .await;
}

/// Types `topic` in the dialog of the topic and the category, picks the
/// category at `choice` in its list, and saves.
async fn place(page: &Page, topic: &str, choice: &str) {
    channel_act(page, "place").await;
    tap(page, ".murmure-placing-topic").await;
    let keys: Vec<String> = topic.chars().map(String::from).collect();
    press(page, &keys.iter().map(String::as_str).collect::<Vec<_>>()).await;
    tap(page, ".murmure-placing .ambre-select-trigger").await;
    tap(
        page,
        &format!(".murmure-placing .ambre-select-option{choice}"),
    )
    .await;
}

/// The head of the group the channel `name` shows in, with its lock or `-`.
fn group_js(name: &str) -> String {
    let entry = entry_js(name);
    format!(
        "const e = {entry}; if (!e) return false; \
         const lock = e.querySelector('[data-kind=\"private\"]') ? 'locked ' : 'open '; \
         return lock + e.closest('.murmure-section').textContent;"
    )
}

/// Waits until `page` shows the channel `name` in the group `category`.
async fn shows_in(page: &Page, name: &str, lock: &str, category: &str) {
    let shown = format!(
        "const told = (() => {{ {} }})(); \
         return told && told.startsWith('{lock} ') && told.includes('{category}');",
        group_js(name)
    );
    page.browser
        .wait_for(&format!("{name} in {category}"), &shown, STEP)
        .await;
}

/// `MURMURE-994`, `MURMURE-995`, `MURMURE-998`: Ada gives a public channel a
/// topic and a new category, and Bob sees both. She then places a private channel
/// in a second category, and Bob sees nothing of it: no name and no category
/// that appears. Once he is invited, it shows there after a reload, with its
/// lock, before he opens it.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_placed_private_channel_shows_nothing_outside_it() {
    let relay = Arc::new(Relay::start().await);
    let (ada, bob) = (user(), user());
    let ada_page = murmure(Arc::clone(&relay), &ada).await;
    let bob_page = murmure(Arc::clone(&relay), &bob).await;
    space_with_channel(&ada_page, "Belt", "general", &bob, &bob_page).await;
    open(&bob_page, "general").await;

    // A second category exists for a while, and then holds no public channel.
    open(&ada_page, "general").await;
    for (topic, category) in [("Reviews", "Quiet"), ("", "Brand")] {
        place(&ada_page, topic, ":last-child").await;
        tap(&ada_page, ".murmure-placing-category").await;
        let mut keys: Vec<String> = category.chars().map(String::from).collect();
        keys.push(ENTER.to_owned());
        press(
            &ada_page,
            &keys.iter().map(String::as_str).collect::<Vec<_>>(),
        )
        .await;
        for page in [&ada_page, &bob_page] {
            shows_in(page, "general", "open", category).await;
        }
    }
    bob_page
        .browser
        .wait_for(
            "the topic in the header of the other member",
            "return document.querySelector('.murmure-channel-topic')?.textContent === 'Reviews';",
            STEP,
        )
        .await;

    create_private(&ada_page, "leadership").await;
    place(&ada_page, "Hiring", ":first-child").await;
    tap(&ada_page, ".murmure-placing button[type=\"submit\"]").await;
    shows_in(&ada_page, "leadership", "locked", "Quiet").await;
    // A message in the channel they share says Bob's page took in all that came
    // before it.
    open(&ada_page, "general").await;
    send(&ada_page, CHANNEL, "In the open").await;
    read_latest(&bob_page, CHANNEL, "In the open").await;
    let told = bob_page
        .browser
        .script(
            "return document.querySelector('.ambre-sidebar').textContent;",
            json!([]),
        )
        .await;
    let told = told.as_str().expect("the sidebar");
    for word in ["leadership", "Quiet", "Hiring"] {
        assert!(!told.contains(word), "{word} in {told}");
    }

    invite_into(&ada_page, &bob_page, "leadership").await;
    shows_in(&bob_page, "leadership", "locked", "Quiet").await;
    open(&bob_page, "general").await;
    reload(&bob_page).await;
    shows_in(&bob_page, "leadership", "locked", "Quiet").await;
}
