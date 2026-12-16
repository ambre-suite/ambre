use super::{Answer, Pick, WebFrames, embed_account};
use ambre_core::Validated;
use ambre_core::id::{Element, Id, User};
use ambre_draw::{Affine, Rect, Size};
use ambre_toile::message::WebAddress;
use ambre_toile::ui::embed::VisibleWebEmbed;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::wasm_bindgen_test;

/// The account every consent test signs in as, unless it names another.
fn alice() -> Id<User> {
    Id::<User>::from_uuid(ambre_core::Uuid::from_bytes([0xA1; 16]))
}

/// The key the device store holds the choice of `user` for `site` under.
fn stored_key(user: Id<User>, site: &str) -> String {
    format!("ambre.embed-site.{user}.{site}")
}

/// What the device store holds under `key`.
fn stored(key: &str) -> Option<String> {
    web_sys::window()
        .and_then(|w| w.local_storage().ok().flatten())
        .and_then(|s| s.get_item(key).ok().flatten())
}

/// `TOILE-088`: the frame behind a web embed runs in an opaque origin,
/// with no permission and no referrer. Without `allow-same-origin` the page
/// reaches neither the board, nor its storage, nor the keys it holds.
#[wasm_bindgen_test]
fn a_web_embed_runs_sandboxed_in_an_opaque_origin() {
    let document = web_sys::window()
        .and_then(|w| w.document())
        .expect("a page");
    let layer: web_sys::HtmlElement = document
        .create_element("div")
        .expect("a div")
        .dyn_into()
        .expect("an element");
    let embed = VisibleWebEmbed {
        element: Id::<Element>::from_text("page".to_owned()),
        // `.invalid` never resolves, so the test reaches no network.
        url: Validated::<WebAddress>::parse("https://example.invalid").expect("a safe address"),
        screen_rect: Rect::new(0.0, 0.0, 200.0, 100.0),
        layout_size: Size::new(200.0, 100.0),
        to_screen: Affine::IDENTITY,
        focused: ambre_toile::message::InputFocus::Board,
    };
    let mut frames = WebFrames::default();
    // The site holds a choice on this pass alone: the store stays clean.
    if let Some(site) = ambre_toile::ui::embed::site_of(&embed.url) {
        frames
            .choices
            .insert(site, ambre_toile::ui::embed::SiteChoice::Always);
    }
    frames.sync(&layer, std::slice::from_ref(&embed));
    assert_eq!(layer.child_element_count(), 1, "one frame per embed");
    let frame = layer.first_element_child().expect("the frame");
    let sandbox = frame.get_attribute("sandbox").expect("a sandbox");
    let tokens: Vec<&str> = sandbox.split_whitespace().collect();
    assert!(tokens.contains(&"allow-scripts"), "{sandbox}");
    assert!(
        !tokens.contains(&"allow-same-origin"),
        "the page shares the board's origin"
    );
    assert!(
        !tokens.contains(&"allow-top-navigation"),
        "the page can navigate the board"
    );
    assert_eq!(frame.get_attribute("allow").as_deref(), Some(""));
    assert_eq!(
        frame.get_attribute("referrerpolicy").as_deref(),
        Some("no-referrer")
    );
    frames.sync(&layer, &[]);
    assert_eq!(layer.child_element_count(), 0);
}

/// A layer and one web embed on it, of the address `url`.
fn layer_and_embed(url: &str, element: &str) -> (web_sys::HtmlElement, VisibleWebEmbed) {
    let document = web_sys::window()
        .and_then(|w| w.document())
        .expect("a page");
    let layer: web_sys::HtmlElement = document
        .create_element("div")
        .expect("a div")
        .dyn_into()
        .expect("an element");
    let embed = VisibleWebEmbed {
        element: Id::<Element>::from_text(element.to_owned()),
        url: Validated::<WebAddress>::parse(url).expect("a safe address"),
        screen_rect: Rect::new(0.0, 0.0, 200.0, 100.0),
        layout_size: Size::new(200.0, 100.0),
        to_screen: Affine::IDENTITY,
        focused: ambre_toile::message::InputFocus::Board,
    };
    (layer, embed)
}

/// Whether `layer` holds a frame pointed at a page.
fn loads_a_page(layer: &web_sys::HtmlElement) -> bool {
    layer.query_selector("iframe[src]").ok().flatten().is_some()
}

/// Queue the answer `pick` for `embed`, as its prompt button does.
fn press(frames: &WebFrames, embed: &VisibleWebEmbed, pick: Pick) {
    let site = ambre_toile::ui::embed::site_of(&embed.url).expect("a site");
    frames.answers.borrow_mut().push(Answer {
        element: embed.element.clone(),
        site,
        pick,
    });
}

/// `ZK-048`: an embed whose site holds no choice
/// mounts no frame and points nothing at the page. It shows a prompt with
/// three answers. Once the user picks "Always", the frame mounts and
/// loads, and the choice is in the store of this browser alone.
#[wasm_bindgen_test]
fn no_page_loads_before_its_site_is_chosen() {
    embed_account(Some(alice()));
    let (layer, embed) = layer_and_embed("https://consent-always.invalid/a", "always");
    let mut frames = WebFrames::default();
    frames.sync(&layer, std::slice::from_ref(&embed));
    assert!(!loads_a_page(&layer), "a page loaded before any answer");
    let buttons = layer
        .query_selector_all(".ambre-web-embed-ask button")
        .expect("a query");
    assert_eq!(buttons.length(), 3, "load once, always, never");
    // A second pass, as the next frame makes, still loads nothing.
    frames.sync(&layer, std::slice::from_ref(&embed));
    assert!(!loads_a_page(&layer));

    press(&frames, &embed, Pick::Always);
    frames.sync(&layer, std::slice::from_ref(&embed));
    assert!(loads_a_page(&layer), "the chosen site loads its page");
    assert!(
        layer
            .query_selector(".ambre-web-embed-ask")
            .ok()
            .flatten()
            .is_none(),
        "the prompt left with the answer"
    );
    assert_eq!(
        stored(&stored_key(alice(), "consent-always.invalid")).as_deref(),
        Some("always")
    );

    // A fresh session reads the choice back and loads at once.
    let mut later = WebFrames::default();
    let (other_layer, other) = layer_and_embed("https://consent-always.invalid/b", "other");
    later.sync(&other_layer, std::slice::from_ref(&other));
    assert!(loads_a_page(&other_layer), "the choice holds for the site");

    // Leave the store as the test found it.
    press(&later, &other, Pick::AskAgain);
    later.sync(&other_layer, std::slice::from_ref(&other));
    assert!(!loads_a_page(&other_layer), "asking again unloads the page");
}

/// "Load once" loads this embed alone, and keeps nothing in
/// the store. Another embed of the same site still asks.
#[wasm_bindgen_test]
fn a_page_loaded_once_leaves_the_site_asking() {
    embed_account(Some(alice()));
    let (layer, embed) = layer_and_embed("https://consent-once.invalid", "once");
    let (_, twin) = layer_and_embed("https://consent-once.invalid/twin", "twin");
    let both = [embed.clone(), twin];
    let mut frames = WebFrames::default();
    frames.sync(&layer, &both);
    press(&frames, &embed, Pick::LoadOnce);
    frames.sync(&layer, &both);
    let loaded = layer.query_selector_all("iframe[src]").expect("a query");
    assert_eq!(loaded.length(), 1, "the answered embed alone loads");
    assert_eq!(
        layer
            .query_selector_all(".ambre-web-embed-ask")
            .expect("a query")
            .length(),
        1,
        "the other embed still asks"
    );
    assert_eq!(
        stored(&stored_key(alice(), "consent-once.invalid")),
        None,
        "a load once is not remembered"
    );
}

/// A refused site loads nothing and says so, with one way
/// back. Asking again brings the three answers back.
#[wasm_bindgen_test]
fn a_refused_site_loads_nothing_until_asked_again() {
    embed_account(Some(alice()));
    let (layer, embed) = layer_and_embed("https://consent-never.invalid", "never");
    let mut frames = WebFrames::default();
    frames.sync(&layer, std::slice::from_ref(&embed));
    press(&frames, &embed, Pick::Never);
    frames.sync(&layer, std::slice::from_ref(&embed));
    assert!(!loads_a_page(&layer));
    let buttons = layer
        .query_selector_all(".ambre-web-embed-ask button")
        .expect("a query");
    assert_eq!(buttons.length(), 1, "ask again, and nothing else");
    press(&frames, &embed, Pick::AskAgain);
    frames.sync(&layer, std::slice::from_ref(&embed));
    assert!(!loads_a_page(&layer));
    let buttons = layer
        .query_selector_all(".ambre-web-embed-ask button")
        .expect("a query");
    assert_eq!(buttons.length(), 3);
}

/// Audit `W418`: a choice is kept under the account that made
/// it. Another account on the same browser is asked again, and a page with
/// no account keeps and reads nothing. A choice an earlier build kept with
/// no account is dropped unread.
#[wasm_bindgen_test]
fn a_choice_holds_for_the_account_that_made_it_alone() {
    let storage = web_sys::window()
        .and_then(|w| w.local_storage().ok().flatten())
        .expect("a store");
    storage
        .set_item("ambre.embed-site.consent-account.invalid", "always")
        .expect("an old entry");
    embed_account(Some(alice()));
    let (layer, embed) = layer_and_embed("https://consent-account.invalid", "account");
    let mut frames = WebFrames::default();
    frames.sync(&layer, std::slice::from_ref(&embed));
    assert!(!loads_a_page(&layer), "an entry with no account is read");
    assert_eq!(
        stored("ambre.embed-site.consent-account.invalid"),
        None,
        "the entry with no account is dropped"
    );
    press(&frames, &embed, Pick::Always);
    frames.sync(&layer, std::slice::from_ref(&embed));
    assert!(loads_a_page(&layer));

    let bob = Id::<User>::from_uuid(ambre_core::Uuid::from_bytes([0xB0; 16]));
    embed_account(Some(bob));
    let (other_layer, other) = layer_and_embed("https://consent-account.invalid/b", "bob");
    let mut later = WebFrames::default();
    later.sync(&other_layer, std::slice::from_ref(&other));
    assert!(
        !loads_a_page(&other_layer),
        "the choice of Alice loads for Bob"
    );

    embed_account(None);
    let mut nobody = WebFrames::default();
    nobody.sync(&other_layer, std::slice::from_ref(&other));
    assert!(
        !loads_a_page(&other_layer),
        "a page with no account reads a choice"
    );

    // Leave the store as the test found it.
    storage
        .remove_item(&stored_key(alice(), "consent-account.invalid"))
        .expect("a clean store");
    embed_account(Some(alice()));
}
