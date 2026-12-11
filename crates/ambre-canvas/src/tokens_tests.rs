use super::{Color, TokenError, TokenFile, Tokens, generate, stale};

fn source() -> String {
    std::fs::read_to_string(TokenFile::Source.path()).unwrap()
}

/// The deserialization of the source alone, before any generation.
fn parsed(source: &str) -> Result<Tokens, ron::error::SpannedError> {
    ron::from_str(source)
}

// `UI-THREAD-030`: a rerun writes the same bytes, so the check compares
// the source with the files and never with the time of the run.
#[test]
fn a_rerun_writes_the_same_bytes() {
    let first = generate(&source()).unwrap();
    let second = generate(&source()).unwrap();
    assert_eq!(first.rust, second.rust);
    assert_eq!(first.css, second.css);
}

// `UI-THREAD-030`: the committed files are what the source generates, and
// a token changed without a rewrite makes both of them stale.
#[test]
fn a_token_changed_without_a_rewrite_makes_both_files_stale() {
    assert!(stale(&generate(&source()).unwrap()).is_empty());
    let changed = source().replace("\"#ec8a3c\"", "\"#ec8a3d\"");
    assert_ne!(changed, source());
    assert_eq!(
        stale(&generate(&changed).unwrap()),
        [TokenFile::Rust, TokenFile::Css]
    );
}

#[test]
fn a_malformed_colour_is_refused() {
    let broken = source().replace("\"#ec8a3c\"", "\"#ec8a3\"");
    assert!(generate(&broken).is_err());
}

// A colour has a parse rule, so the text is refused where it enters:
// the deserialization of the source, before any file is generated.
#[test]
fn a_malformed_colour_fails_the_deserialization() {
    assert!(parsed(&source()).is_ok());
    for (from, to) in [
        ("\"#ec8a3c\"", "\"#ec8a3\""),
        ("\"#ec8a3c\"", "\"#ec8azz\""),
        ("\"#ec8a3c\"", "\"ec8a3c00\""),
        ("\"#0a0a1473\"", "\"#0a0a147\""),
        ("\"#000000bf\"", "\"#000000bfff\""),
    ] {
        let broken = source().replace(from, to);
        assert_ne!(broken, source());
        let refused = parsed(&broken).err().map(|e| e.to_string());
        assert!(
            refused
                .as_ref()
                .is_some_and(|e| e.contains("token colour must be")),
            "{to}: {refused:?}"
        );
    }
}

// The Rust module carries the canvas and the chrome colours, so a
// colour with an alpha below full is refused there, and nowhere else.
#[test]
fn a_translucent_canvas_or_chrome_colour_fails_the_deserialization() {
    for from in ["\"#ec8a3c\"", "\"#141414\""] {
        let broken = source().replace(from, "\"#14141480\"");
        assert_ne!(broken, source());
        let refused = parsed(&broken).err().map(|e| e.to_string());
        assert!(
            refused
                .as_ref()
                .is_some_and(|e| e.contains("must be opaque, #rrggbb or #rrggbbff")),
            "{from}: {refused:?}"
        );
    }
    let opaque_photo = source().replace("\"#000000bf\"", "\"#000000ff\"");
    assert!(parsed(&opaque_photo).is_ok());
    let full_alpha = source().replace("\"#ec8a3c\"", "\"#ec8a3cff\"");
    assert_ne!(full_alpha, source());
    assert!(parsed(&full_alpha).is_ok());
}

// A scale name has a rule too, snake_case, held by its type. The
// duplicate check stays on the whole scale.
#[test]
fn a_scale_name_that_is_not_snake_case_fails_the_deserialization() {
    for bad in ["\"Space_1\"", "\"space-1\"", "\"\""] {
        let broken = source().replace("\"space_1\"", bad);
        assert_ne!(broken, source());
        let refused = parsed(&broken).err().map(|e| e.to_string());
        assert!(
            refused.as_ref().is_some_and(|e| e.contains("snake_case")),
            "{bad}: {refused:?}"
        );
    }
    // The Rust module names a constant after it, which a digit or a
    // `_` cannot start.
    for bad in ["\"1space\"", "\"_space\""] {
        let broken = source().replace("\"space_1\"", bad);
        let refused = parsed(&broken).err().map(|e| e.to_string());
        assert!(
            refused
                .as_ref()
                .is_some_and(|e| e.contains("start with a lowercase letter")),
            "{bad}: {refused:?}"
        );
    }
    let twice = source().replace("\"space_2\"", "\"space_1\"");
    assert!(parsed(&twice).is_ok());
    assert!(
        generate(&twice)
            .err()
            .is_some_and(|e| e.contains("declared twice: space_1"))
    );
}

// A token length is a `Px<TokenCss>`, whole by its type: a fractional
// or a negative value fails the deserialization of the source.
#[test]
fn a_length_that_is_not_a_whole_pixel_fails_the_deserialization() {
    let step = "(\"space_1\",         2)";
    let shadow = "blur: 48,";
    for (from, to) in [
        (step, "(\"space_1\",         2.5)"),
        (step, "(\"space_1\",         -2)"),
        (shadow, "blur: 48.5,"),
        (shadow, "blur: -1,"),
    ] {
        let broken = source().replacen(from, to, 1);
        assert_ne!(broken, source());
        assert!(parsed(&broken).is_err(), "{to}");
    }
}

// The Rust module writes a scale length as a `Px<View>` through
// `on_view`, which refuses a length past `u16::MAX`. The stylesheet
// alone carries a shadow, so a long shadow passes.
#[test]
fn a_scale_length_past_the_view_bound_fails_the_generation() {
    let step = "(\"space_1\",         2)";
    let largest = source().replacen(step, "(\"space_1\",         65535)", 1);
    let generated = generate(&largest).unwrap();
    assert!(generated.css.contains("--space-1: 65535px;"));
    assert!(
        generated
            .rust
            .contains("SPACE_1: ambre_core::Px<ambre_core::View> = ambre_core::Px::new(65535.0);")
    );
    let past = source().replacen(step, "(\"space_1\",         65536)", 1);
    assert!(parsed(&past).is_ok());
    assert!(
        generate(&past)
            .err()
            .is_some_and(|e| e.contains("token length past 65535: 65536"))
    );
    let long_shadow = source().replacen("blur: 48,", "blur: 65536,", 1);
    assert!(generate(&long_shadow).is_ok_and(|g| g.css.contains("65536px")));
}

// The generated module holds the colours of the source: a constant
// equals the conversion of the parsed token.
#[test]
fn a_generated_constant_is_the_colour_of_its_token() {
    let tokens = parsed(&source()).unwrap();
    assert_eq!(
        Color::from(tokens.canvas.light.caret),
        crate::theme::LIGHT.caret
    );
    assert_eq!(
        Color::from(tokens.chrome.dark.accent),
        crate::theme::CHROME_DARK.accent
    );
}

// An I/O failure names the file by its role, never by a bare string.
#[test]
fn an_io_error_names_its_file() {
    let error = TokenError::Write {
        file: TokenFile::Css,
        error: std::io::Error::other("disk full"),
    };
    assert_eq!(error.to_string(), "write src/theme.css: disk full");
    assert!(TokenFile::Rust.path().ends_with("src/theme_gen.rs"));
}
