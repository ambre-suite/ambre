use super::*;

#[test]
fn latin_and_symbols_never_trigger() {
    for c in "Hello, world! 123 -- Cyrillic: Привет, Greek: Ελληνικά".chars() {
        assert_eq!(LazyFont::for_char(c), None, "char {c:?} should be covered");
    }
}

#[test]
fn scripts_classify() {
    assert_eq!(LazyFont::for_char('中'), Some(LazyFont::Cjk));
    assert_eq!(LazyFont::for_char('あ'), Some(LazyFont::Cjk)); // Hiragana
    assert_eq!(LazyFont::for_char('한'), Some(LazyFont::Cjk)); // Hangul
    assert_eq!(LazyFont::for_char('س'), Some(LazyFont::Arabic));
    assert_eq!(LazyFont::for_char('अ'), Some(LazyFont::Devanagari));
    assert_eq!(LazyFont::for_char('\u{1F44D}'), Some(LazyFont::Emoji)); // thumbs up
    assert_eq!(LazyFont::for_char('\u{2764}'), Some(LazyFont::Emoji)); // heavy heart
    assert_eq!(LazyFont::for_char('\u{1F1EB}'), Some(LazyFont::Emoji)); // regional F
    // Text arrows stay with the base fonts (monochrome), not the emoji face.
    assert_eq!(LazyFont::for_char('\u{2190}'), None); // leftwards arrow
}

#[test]
fn observe_latches_each_script_once() {
    let mut loader = LazyFontLoader::new();
    loader.observe("plain ascii");
    assert_eq!(loader.requested_count().get(), 0);

    // A Han codepoint triggers exactly one request...
    loader.observe("mixed 中文 text");
    assert_eq!(loader.requested_count().get(), 1);
    // ...and re-observing the same script does not fetch again.
    loader.observe("more 漢字");
    assert_eq!(loader.requested_count().get(), 1);

    // A different script adds one more request.
    loader.observe("عربى");
    assert_eq!(loader.requested_count().get(), 2);
}

/// The page serif is fetched once, on demand, from its three files, and
/// never at boot.
#[test]
#[cfg(not(target_arch = "wasm32"))]
fn the_page_serif_is_required_once_and_fetched_outside_the_boot() {
    let mut loader = LazyFontLoader::new();
    loader.observe("Dear members, the autumn workshop");
    assert_eq!(loader.requested_count().get(), 0, "no text asks for it");
    let before = fetches_armed_on_this_thread();
    loader.require(LazyFont::PageSerif);
    loader.require(LazyFont::PageSerif);
    assert_eq!(
        loader.requested_count().get(),
        1,
        "latched on the first ask"
    );
    assert_eq!(fetches_armed_on_this_thread().get(), before.get() + 1);
    let files: Vec<&str> = LazyFont::PageSerif
        .asset_urls()
        .iter()
        .map(|url| url.as_str())
        .collect();
    assert_eq!(
        files,
        [
            "/fonts/NotoSerif-Regular.ttf",
            "/fonts/NotoSerif-Bold.ttf",
            "/fonts/NotoSerif-Italic.ttf"
        ]
    );
    for url in BASE_FONTS {
        assert!(!url.as_str().contains("NotoSerif"), "a boot face");
    }
}

/// A drained face comes back to the caller, which owes it to the threads
/// that keep a `FontContext` of their own (`CANVAS-073`).
///
/// The Logic thread paginates Prose on a sealed context and cannot fetch.
/// A face this thread keeps to itself leaves that context short, and the
/// pages measure on tofu.
#[test]
fn a_drained_face_comes_back_for_the_other_threads() {
    let mut loader = LazyFontLoader::new();
    // Any blob will do: `register_fonts` ignores what it cannot parse,
    // and what this holds is the hand-over, not the parsing.
    let face = b"not a real face".to_vec();
    loader.deliver(face.clone());

    let mut font_cx = parley::FontContext::new();
    let drained = loader.drain_into(&mut font_cx);

    assert_eq!(drained, vec![face], "the bytes registered here travel on");
    assert!(
        loader.drain_into(&mut font_cx).is_empty(),
        "a face is handed over once"
    );
}

/// The UI thread's context holds the faces it was built from and nothing
/// of the machine (`CANVAS-069`).
///
/// The families below ship with common desktop distributions and none is
/// one of Ambre's own faces. A default context finds them where they exist.
#[test]
fn a_built_context_discovers_no_face_of_the_machine() {
    let mut font_cx = super::font_context_from_bytes(Vec::new());
    for family in ["DejaVu Sans", "Liberation Sans", "FreeSans", "Arial"] {
        assert!(
            font_cx.collection.family_id(family).is_none(),
            "the UI context found `{family}` on the machine"
        );
    }
}

/// Every face, base or lazy, is fetched from a path on the page's own
/// origin (`CANVAS-051`).
///
/// A scheme, a host or a protocol-relative prefix would tell a third party
/// which scripts a user reads.
#[test]
fn every_face_is_fetched_from_the_page_origin() {
    let base = BASE_FONTS.iter().copied();
    let lazy = LazyFont::ALL
        .iter()
        .flat_map(|font| font.asset_urls().iter().copied());
    for url in base.chain(lazy) {
        let path = url.as_str();
        assert!(path.starts_with("/fonts/"), "`{url}` leaves the origin");
        assert!(!path.contains("//"), "`{url}` names a host");
    }
}

#[test]
fn drain_is_empty_without_fetches() {
    // Native builds never populate the inbox, so a drain is always a no-op.
    let mut loader = LazyFontLoader::new();
    loader.observe("中文");
    let mut font_cx = parley::FontContext::new();
    assert!(loader.drain_into(&mut font_cx).is_empty());
}
