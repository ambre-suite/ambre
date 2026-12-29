use super::THEME_CSS;
use std::collections::BTreeSet;

/// The shell stylesheet the launcher links beside [`THEME_CSS`].
const SHELL_CSS: &str = include_str!("../../ambre-app/styles.css");

/// Every custom property `css` declares (`--name:`).
fn declared(css: &str) -> BTreeSet<&str> {
    css.match_indices("--")
        .filter_map(|(at, _)| {
            let rest = &css[at..];
            let end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))?;
            rest[end..]
                .trim_start()
                .starts_with(':')
                .then(|| &rest[..end])
        })
        .collect()
}

/// Every custom property `css` reads (`var(--name`).
fn read(css: &str) -> BTreeSet<&str> {
    css.match_indices("var(")
        .filter_map(|(at, _)| {
            let rest = css[at + 4..].trim_start();
            let end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))?;
            rest.starts_with("--").then(|| &rest[..end])
        })
        .collect()
}

// `UI-THREAD-031`: the shell reads no token that the generated sheet does
// not emit and the shell does not declare itself.
#[test]
fn the_stylesheet_reads_only_declared_tokens() {
    let known: BTreeSet<&str> = declared(THEME_CSS)
        .union(&declared(SHELL_CSS))
        .copied()
        .collect();
    let unknown: Vec<&str> = read(SHELL_CSS).difference(&known).copied().collect();
    assert!(unknown.is_empty(), "read but declared nowhere: {unknown:?}");
    assert!(known.contains("--text") && known.contains("--error"));
}

/// The CSS named colours, every one a literal the source never declared.
const NAMED_COLOURS: &str = "aliceblue antiquewhite aqua aquamarine azure beige bisque black \
    blanchedalmond blue blueviolet brown burlywood cadetblue chartreuse chocolate coral \
    cornflowerblue cornsilk crimson cyan darkblue darkcyan darkgoldenrod darkgray darkgreen \
    darkgrey darkkhaki darkmagenta darkolivegreen darkorange darkorchid darkred darksalmon \
    darkseagreen darkslateblue darkslategray darkslategrey darkturquoise darkviolet deeppink \
    deepskyblue dimgray dimgrey dodgerblue firebrick floralwhite forestgreen fuchsia \
    gainsboro ghostwhite gold goldenrod gray green greenyellow grey honeydew hotpink \
    indianred indigo ivory khaki lavender lavenderblush lawngreen lemonchiffon lightblue \
    lightcoral lightcyan lightgoldenrodyellow lightgray lightgreen lightgrey lightpink \
    lightsalmon lightseagreen lightskyblue lightslategray lightslategrey lightsteelblue \
    lightyellow lime limegreen linen magenta maroon mediumaquamarine mediumblue \
    mediumorchid mediumpurple mediumseagreen mediumslateblue mediumspringgreen \
    mediumturquoise mediumvioletred midnightblue mintcream mistyrose moccasin navajowhite \
    navy oldlace olive olivedrab orange orangered orchid palegoldenrod palegreen \
    paleturquoise palevioletred papayawhip peachpuff peru pink plum powderblue purple \
    rebeccapurple red rosybrown royalblue saddlebrown salmon sandybrown seagreen seashell \
    sienna silver skyblue slateblue slategray slategrey snow springgreen steelblue tan teal \
    thistle tomato turquoise violet wheat white whitesmoke yellow yellowgreen";

/// The colour functions, each of which spells a colour out in place.
const COLOUR_FUNCTIONS: [&str; 9] = [
    "rgb(", "rgba(", "hsl(", "hsla(", "hwb(", "lab(", "lch(", "oklab(", "oklch(",
];

/// `css` with its comments blanked and its line breaks kept. A comment
/// that names a colour is not read as one, and a line number still holds.
fn uncommented(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(open) = rest.find("/*") {
        out.push_str(&rest[..open]);
        let close = rest[open..]
            .find("*/")
            .map_or(rest.len(), |at| open + at + 2);
        out.extend(
            rest[open..close]
                .chars()
                .map(|c| if c == '\n' { '\n' } else { ' ' }),
        );
        rest = &rest[close..];
    }
    out.push_str(rest);
    out
}

/// Every declaration of `css` as (line, property, value). A selector is
/// the text before a `{`, so a segment ended by `;` or `}` is a
/// declaration.
fn declarations(css: &str) -> Vec<(usize, String, String)> {
    let mut found = Vec::new();
    let mut start = 0;
    for (at, c) in css.char_indices() {
        if !matches!(c, '{' | '}' | ';') {
            continue;
        }
        let segment = &css[start..at];
        if c != '{'
            && let Some((property, value)) = segment.split_once(':')
        {
            let line = css[..start + segment.len() - segment.trim_start().len()]
                .matches('\n')
                .count()
                + 1;
            found.push((line, property.trim().to_owned(), value.trim().to_owned()));
        }
        start = at + 1;
    }
    found
}

/// Whether `value` spells a colour out rather than reading a token.
fn names_a_colour(property: &str, value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    if lower.split('#').skip(1).any(|after| {
        let digits = after.bytes().take_while(u8::is_ascii_hexdigit).count();
        matches!(digits, 3 | 4 | 6 | 8)
    }) {
        return true;
    }
    if COLOUR_FUNCTIONS.iter().any(|f| lower.contains(f)) {
        return true;
    }
    // A named colour is a bare word, so read the words of a property that
    // takes a colour. A font family or an animation name is not one.
    const TAKES_A_COLOUR: [&str; 8] = [
        "color",
        "background",
        "border",
        "outline",
        "shadow",
        "fill",
        "stroke",
        "caret",
    ];
    TAKES_A_COLOUR.iter().any(|p| property.contains(p))
        && lower
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
            .any(|word| NAMED_COLOURS.split_whitespace().any(|name| name == word))
}

/// Whether `property` sets a spacing, a radius or a type size.
fn takes_a_scale(property: &str) -> bool {
    [
        "padding",
        "margin",
        "gap",
        "row-gap",
        "column-gap",
        "font-size",
        "font",
    ]
    .iter()
    .any(|p| property == *p || property.starts_with(&format!("{p}-")))
        && property != "font-family"
        && property != "font-weight"
        && property != "font-style"
        && property != "font-variant-numeric"
        || property == "border-radius"
        || property.starts_with("border-") && property.ends_with("-radius")
}

/// Every length `value` spells out, other than zero and a hairline. A
/// hairline of 1px is a border width, so a `-1px` nudge is one too.
fn lengths(value: &str) -> Vec<&str> {
    value
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | '(' | ')' | '/'))
        .filter(|word| {
            let number = word.trim_start_matches(['-', '+']);
            let digits = number
                .find(|c: char| !(c.is_ascii_digit() || c == '.'))
                .unwrap_or(number.len());
            let unit = &number[digits..];
            digits > 0
                && matches!(unit, "px" | "rem" | "em" | "pt")
                && !matches!(&number[..digits], "0" | "1")
        })
        .collect()
}

// `UI-THREAD-029`: every colour, spacing, radius and type size of the shell
// is a token the source declares. A literal is reported with its line.
#[test]
fn the_shell_stylesheet_spells_out_no_colour_and_no_scale() {
    let mut literals = Vec::new();
    for (line, property, value) in declarations(&uncommented(SHELL_CSS)) {
        if names_a_colour(&property, &value) {
            literals.push(format!("{line}: {property}: {value}"));
        }
        let spelled = lengths(&value);
        if takes_a_scale(&property) && !spelled.is_empty() {
            literals.push(format!("{line}: {property}: {spelled:?}"));
        }
    }
    assert!(
        literals.is_empty(),
        "{} literals the token source never declared:\n{}",
        literals.len(),
        literals.join("\n")
    );
}

/// The check reads what it claims to. A literal of each kind is caught,
/// and a token, a zero, a hairline and a comment are not.
#[test]
fn the_literal_check_catches_each_kind_and_spares_a_token() {
    let caught = |css: &str| {
        declarations(&uncommented(css))
            .into_iter()
            .filter(|(_, p, v)| names_a_colour(p, v) || takes_a_scale(p) && !lengths(v).is_empty())
            .count()
    };
    for literal in [
        ".a { color: #fff; }",
        ".a { box-shadow: 0 1px 2px rgba(0, 0, 0, 0.5) }",
        ".a { border: 1px solid white; }",
        ".a { padding: 4px var(--space-2); }",
        ".a { margin-top: 1.5rem; }",
        ".a { border-top-left-radius: 3px; }",
        ".a { font: 14px Roboto, sans-serif; }",
    ] {
        assert_eq!(caught(literal), 1, "missed {literal}");
    }
    for token in [
        ".a:hover { color: var(--on-accent); }",
        ".a { margin: 0; padding: 0 var(--space-4); }",
        ".a { border: 1px solid var(--border); margin: -1px; }",
        "/* a white #fff */ .a { white-space: nowrap; font-family: Roboto; }",
        ".a { width: 320px; border-radius: 50%; }",
    ] {
        assert_eq!(caught(token), 0, "flagged {token}");
    }
}

/// The body of the first `selector { ... }` block of the generated sheet.
fn block(selector: &str) -> &'static str {
    let open = THEME_CSS
        .find(&format!("{selector} {{"))
        .unwrap_or_else(|| panic!("no `{selector}` block"));
    let body = &THEME_CSS[open..];
    let start = body.find('{').unwrap_or(0) + 1;
    let end = body.find('}').unwrap_or(body.len());
    &body[start..end]
}

/// The value `body` declares for `name`, trimmed.
fn value<'a>(body: &'a str, name: &str) -> Option<&'a str> {
    body.lines()
        .filter_map(|line| line.trim().strip_prefix(name)?.strip_prefix(':'))
        .map(|rest| rest.trim().trim_end_matches(';').trim())
        .next()
}

/// A palette colour as the sheet spells it.
fn hex(color: ambre_draw::Color) -> String {
    let [r, g, b, _] = color.to_rgba8().to_u8_array();
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// `UI-THREAD-033`: the unmarked block carries the light colours, so a page
/// that never sets the theme attribute renders light, not unstyled.
///
/// The generator writes both blocks; nothing else notices the day the two
/// are swapped.
#[test]
fn the_unmarked_block_carries_the_light_set() {
    let light = super::CHROME_LIGHT;
    let unmarked = block(":root");
    let expected = [
        ("--bg", light.bg),
        ("--surface", light.surface),
        ("--border", light.border),
        ("--text", light.text),
        ("--text-dim", light.text_dim),
        ("--accent", light.accent),
        ("--error", light.error),
    ];
    for (name, colour) in expected {
        assert_eq!(value(unmarked, name), Some(hex(colour).as_str()), "{name}");
    }
    let dark = block(":root[data-theme=\"dark\"]");
    assert_ne!(value(unmarked, "--bg"), value(dark, "--bg"));
}

/// `UI-THREAD-034`: a theme switch changes colours and effects, never a
/// spacing, a radius or a type size.
///
/// The dark block declares no scale, and nothing the unmarked block does
/// not declare too, so every scale is the same under either theme.
#[test]
fn a_theme_switch_changes_no_scale() {
    let unmarked = declared(block(":root"));
    let dark = declared(block(":root[data-theme=\"dark\"]"));
    let scales: Vec<_> = dark
        .iter()
        .filter(|name| {
            ["--space", "--radius", "--font"]
                .iter()
                .any(|p| name.starts_with(p))
        })
        .collect();
    assert!(scales.is_empty(), "the dark block redeclares {scales:?}");
    assert!(
        dark.is_subset(&unmarked),
        "the dark block declares a token of its own"
    );
    assert!(
        unmarked.iter().any(|name| name.starts_with("--space")),
        "the unmarked block carries the scales"
    );
}

/// Every rule of `css` as (selector list, body), comments blanked. A rule
/// nested in an at-rule keeps its own selector.
fn rules(css: &str) -> Vec<(String, String)> {
    let css = uncommented(css);
    let mut found = Vec::new();
    let mut rest = css.as_str();
    while let Some(open) = rest.find('{') {
        let head = &rest[..open];
        let selector = head.rsplit(['}', '{', ';']).next().unwrap_or(head).trim();
        let Some(close) = rest[open + 1..].find(['{', '}']) else {
            break;
        };
        let body = &rest[open + 1..open + 1 + close];
        if !rest[open + 1 + close..].starts_with('{') {
            found.push((selector.to_owned(), body.to_owned()));
        }
        rest = &rest[open + 1..];
    }
    found
}

/// The value `body` gives `property`, if it sets it.
fn value_of<'a>(body: &'a str, property: &str) -> Option<&'a str> {
    body.split(';').find_map(|declaration| {
        let (name, value) = declaration.split_once(':')?;
        (name.trim() == property).then(|| value.trim())
    })
}

/// `CHROME-201`: every family the chrome names is the chrome family, or a
/// monospace one, and the body carries the chrome family. A toast or a
/// dialog mounted outside the shell then never falls back to the serif
/// face of the browser.
#[test]
fn every_family_the_chrome_names_is_the_chrome_family_or_a_monospace_one() {
    let body = rules(SHELL_CSS)
        .into_iter()
        .find(|(selector, _)| selector == "body")
        .map(|(_, body)| body)
        .expect("a body rule");
    assert_eq!(value_of(&body, "font-family"), Some("var(--font-sans)"));
    for (line, property, value) in declarations(&uncommented(SHELL_CSS)) {
        if property != "font-family" && property != "font" {
            continue;
        }
        assert!(
            ["var(--font-sans)", "inherit", "monospace"]
                .iter()
                .any(|allowed| value.contains(allowed)),
            "line {line}: `{property}: {value}` names a family the page may not load"
        );
    }
}

/// `CHROME-200`: a fixed surface that sets its top sits under the header,
/// or is centred on the viewport. A call ring is an alert that covers the
/// header on purpose, for the seconds it rings.
#[test]
fn no_fixed_surface_covers_the_header() {
    const ALERTS: [&str; 1] = [".murmure-ring"];
    for (selector, body) in rules(SHELL_CSS) {
        if value_of(&body, "position") != Some("fixed") || ALERTS.contains(&selector.as_str()) {
            continue;
        }
        if let Some(top) = value_of(&body, "top") {
            assert!(
                top.contains("var(--header-h)") || top.ends_with('%') || top == "0",
                "`{selector}` is fixed at `top: {top}`, over the header"
            );
        }
    }
    // The command bar hosts a floating menu: a rule that positions what
    // carries a name must leave that menu fixed.
    for (selector, body) in rules(SHELL_CSS) {
        if selector.contains(".ambre-commandbar")
            && selector.contains("[aria-label]")
            && value_of(&body, "position").is_some()
        {
            // `:not()` may list other exclusions after the menu.
            assert!(
                selector.contains(":not(.ambre-ctx-menu *)")
                    || selector.contains(":not(.ambre-ctx-menu *,"),
                "`{selector}` positions the floating menu of the bar"
            );
        }
    }
}

/// The rules of the control primitives, each with the box it sizes.
const CONTROL_BOXES: [&str; 6] = [
    ".ambre-icon-button",
    ".ambre-select-trigger",
    ".ambre-select-option",
    ".ambre-stepper",
    ".ambre-kit-command",
    ".ambre-segments > button",
];

/// `UI-THREAD-068`: every control primitive takes its height from the
/// control scale, and every glyph inside one takes the icon scale. A
/// height spelled out in pixels, or a missing one, fails with its rule.
#[test]
fn every_control_reads_the_control_scale_and_every_glyph_the_icon_scale() {
    let all = rules(SHELL_CSS);
    for wanted in CONTROL_BOXES {
        let body = all
            .iter()
            .find(|(selector, _)| selector == wanted)
            .map(|(_, body)| body.as_str())
            .unwrap_or_else(|| panic!("a `{wanted}` rule"));
        let height = value_of(body, "height").or_else(|| value_of(body, "min-height"));
        assert!(
            height.is_some_and(|h| h.starts_with("var(--control")),
            "`{wanted}` sets its height from the control scale, not `{height:?}`"
        );
    }
    for (selector, body) in &all {
        let sizes_a_glyph = selector.ends_with("svg")
            && CONTROL_BOXES
                .iter()
                .chain(&[".ambre-ctx-section-body"])
                .any(|c| selector.contains(c));
        if !sizes_a_glyph {
            continue;
        }
        for property in ["width", "height"] {
            if let Some(v) = value_of(body, property) {
                assert!(
                    v.starts_with("var(--icon"),
                    "`{selector}` sizes a glyph at `{property}: {v}`"
                );
            }
        }
    }
    let tokens: BTreeSet<&str> = declared(THEME_CSS);
    for name in [
        "--control-sm",
        "--control",
        "--control-lg",
        "--icon",
        "--focus-width",
    ] {
        assert!(tokens.contains(name), "the source emits {name}");
    }
}

/// The ruler of a Prose page draws its keys and its stops from the tokens.
/// A key has the face of the surface and a pale accent edge. Under the
/// pointer and in a drag it takes the soft accent and an accent edge. A stop
/// is a bare glyph in the accent, with a soft halo under the pointer. No
/// glyph of a font draws either.
#[test]
fn the_ruler_markers_read_the_tokens_with_a_hover_and_a_drag_state() {
    let all = rules(SHELL_CSS);
    let body_of = |wanted: &str| {
        all.iter()
            .find(|(selector, _)| selector == wanted)
            .map(|(_, body)| body.clone())
            .unwrap_or_else(|| panic!("a `{wanted}` rule"))
    };
    let band = body_of(".ambre-prose-ruler");
    assert_eq!(value_of(&band, "--key-face"), Some("var(--surface)"));
    assert_eq!(
        value_of(&band, "--key-edge"),
        Some("color-mix(in srgb, var(--accent) 40%, var(--surface))"),
        "the pale accent edge"
    );
    let key = body_of(".ambre-prose-ruler .key path");
    assert_eq!(value_of(&key, "fill"), Some("var(--key-face)"));
    assert_eq!(value_of(&key, "stroke"), Some("var(--key-edge)"));
    let lit = all
        .iter()
        .find(|(selector, _)| selector.contains(".ambre-prose-ruler-handle:hover .key path"))
        .map(|(_, body)| body.clone())
        .expect("a lit key rule");
    assert!(
        all.iter().any(|(selector, _)| selector
            .contains(".ambre-prose-ruler-handle[data-dragging=\"true\"] .key path")),
        "a key in a drag is lit"
    );
    assert_eq!(value_of(&lit, "fill"), Some("var(--key-hover)"));
    assert_eq!(value_of(&lit, "stroke"), Some("var(--accent)"));
    let mark = body_of(".ambre-prose-ruler .tabmark path");
    assert_eq!(value_of(&mark, "stroke"), Some("var(--accent)"));
    assert_eq!(value_of(&mark, "fill"), Some("none"));
    let halo = body_of(".ambre-prose-ruler-stop::after");
    assert_eq!(value_of(&halo, "background"), Some("var(--accent-soft)"));
    assert_eq!(value_of(&halo, "opacity"), Some("0"));
}

/// Over a key or a stop of the ruler the pointer stays the arrow. The key
/// lights in the hover colour, then in the accent in a drag. Only the hit area a rule draws takes the pointer. A margin edge
/// shows the two-headed arrow of its band and lights in the accent.
#[test]
fn the_ruler_keeps_the_arrow_and_lights_what_it_moves() {
    let all = rules(SHELL_CSS);
    let body_of = |wanted: &str| {
        all.iter()
            .find(|(selector, _)| selector.split(',').any(|one| one.trim() == wanted))
            .map(|(_, body)| body.clone())
            .unwrap_or_else(|| panic!("a `{wanted}` rule"))
    };
    let band = body_of(".ambre-prose-ruler");
    assert_eq!(
        value_of(&band, "--key-hover"),
        Some("color-mix(in srgb, var(--accent) 35%, var(--surface))"),
        "a hover colour of the theme, light and dark"
    );
    for marker in [".ambre-prose-ruler-handle", ".ambre-prose-ruler-stop"] {
        let rule = body_of(marker);
        assert_eq!(value_of(&rule, "cursor"), Some("default"), "{marker}");
        assert_eq!(value_of(&rule, "pointer-events"), Some("none"), "{marker}");
        let area = body_of(&format!("{marker}::before"));
        assert_eq!(value_of(&area, "pointer-events"), Some("auto"), "{marker}");
    }
    assert!(
        all.iter()
            .filter(|(selector, _)| selector.contains("ruler"))
            .all(|(_, body)| value_of(body, "cursor") != Some("grab")),
        "no hand over the ruler"
    );
    let hover = body_of(".ambre-prose-ruler-handle:hover .key path");
    assert_eq!(value_of(&hover, "fill"), Some("var(--key-hover)"));
    let pressed = body_of(".ambre-prose-ruler-handle[data-dragging=\"true\"] .key path");
    assert_eq!(value_of(&pressed, "fill"), Some("var(--accent)"));
    for (edge, cursor) in [
        ("left", "ew-resize"),
        ("right", "ew-resize"),
        ("top", "ns-resize"),
        ("bottom", "ns-resize"),
    ] {
        let rule = body_of(&format!(".ambre-ruler-edge[data-edge=\"{edge}\"]"));
        assert_eq!(value_of(&rule, "cursor"), Some(cursor), "{edge}");
    }
    let lit = body_of(".ambre-ruler-edge:hover::after");
    assert_eq!(value_of(&lit, "opacity"), Some("1"));
    assert_eq!(
        value_of(&body_of(".ambre-ruler-edge::after"), "background"),
        Some("var(--accent)")
    );
    // A key sits over an edge, so it wins the press.
    let z = |rule: &str| value_of(rule, "z-index").and_then(|v| v.parse::<i32>().ok());
    assert!(z(&body_of(".ambre-prose-ruler-handle")) > z(&body_of(".ambre-ruler-edge")));
}

/// On a desktop, the canvas starts below the ruler band. The content cell
/// keeps the band's height above it while a ruler shows, so no line of the
/// page lies under the band. A phone shows no band.
#[test]
fn the_page_starts_below_the_ruler_band() {
    let all = rules(SHELL_CSS);
    let room = all
        .iter()
        .find(|(selector, _)| selector == "body:has(.ambre-prose-ruler) .ambre-content")
        .map(|(_, body)| body.clone())
        .expect("a rule that gives the canvas the band's room");
    let band = all
        .iter()
        .find(|(selector, _)| selector == ".ambre-prose-ruler")
        .map(|(_, body)| body.clone())
        .expect("the band rule");
    assert_eq!(value_of(&room, "padding-top"), Some("var(--ruler-h)"));
    // And right of the vertical band.
    assert_eq!(value_of(&room, "padding-left"), Some("var(--ruler-w)"));
    assert_eq!(value_of(&room, "--ruler-w"), Some("24px"));
    assert_eq!(value_of(&room, "--ruler-h"), value_of(&band, "--ruler-h"));
    assert_eq!(value_of(&band, "--ruler-h"), Some("42px"));
    // The room is given only from a lower bound of the width, so a phone,
    // which shows no band, keeps its whole height.
    let css = uncommented(SHELL_CSS);
    let at = css
        .find("body:has(.ambre-prose-ruler) .ambre-content")
        .expect("the room rule");
    let media = css[..at].rfind("@media").expect("inside a media rule");
    assert!(css[media..at].starts_with("@media (min-width:"));
}

/// `CHROME-202`: the format bar carries the frame of a floating bar. Each
/// control carries the look of a chrome button, not the raw button of the
/// browser.
#[test]
fn the_format_bar_has_the_frame_of_a_floating_bar() {
    let all = rules(SHELL_CSS);
    let body_of = |wanted: &str| {
        all.iter()
            .find(|(selector, _)| selector == wanted)
            .map(|(_, body)| body.clone())
            .unwrap_or_else(|| panic!("a `{wanted}` rule"))
    };
    let bar = body_of(".ambre-format-bar");
    for property in ["background", "border", "border-radius", "box-shadow"] {
        assert!(
            value_of(&bar, property).is_some(),
            "the bar sets {property}"
        );
    }
    let control = body_of(".ambre-format-control");
    assert_eq!(value_of(&control, "appearance"), Some("none"));
    assert!(
        value_of(
            &body_of(".ambre-format-control[aria-pressed=\"true\"]"),
            "background"
        )
        .is_some()
    );
}

/// The style sheet of the shared chrome mockup, the source of truth of
/// the chrome's colours and body size.
fn mockup_style() -> String {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../research/mockups/shared-chrome.html"
    );
    let page = std::fs::read_to_string(path).expect("the shared chrome mockup");
    let start = page.find("<style>").expect("a style element") + "<style>".len();
    let end = page.find("</style>").expect("a closed style element");
    page[start..end].to_owned()
}

/// The body of the rule `selector` in `css`.
fn rule_body(css: &str, selector: &str) -> String {
    rules(css)
        .into_iter()
        .find(|(found, _)| found == selector)
        .map(|(_, body)| body)
        .unwrap_or_else(|| panic!("a `{selector}` rule"))
}

/// `UI-THREAD-070`: each chrome colour the mockup names, and the canvas
/// selection, holds the value of the mockup in both themes. The light
/// strong border is the one kept difference: a shade darker, so the
/// border of a control reads on the sunken ground.
#[test]
fn the_chrome_colours_are_the_mockup_values_but_the_light_strong_border() {
    // (mockup property, generated property)
    const NAMES: [(&str, &str); 13] = [
        ("--bg", "--bg"),
        ("--surface", "--surface"),
        ("--sunken", "--surface-2"),
        ("--line", "--border"),
        ("--line-strong", "--border-strong"),
        ("--ink", "--text"),
        ("--muted", "--text-dim"),
        ("--faint", "--text-faint"),
        ("--accent", "--accent"),
        ("--accent-ink", "--on-accent"),
        ("--accent-soft", "--accent-soft"),
        ("--accent-text", "--accent-text"),
        ("--ok", "--success"),
    ];
    const KEPT: (super::Theme, &str) = (super::Theme::Light, "--line-strong");
    let mockup = mockup_style();
    for (theme, selector) in [
        (super::Theme::Light, ":root"),
        (super::Theme::Dark, ":root[data-theme=\"dark\"]"),
    ] {
        let drawn = rule_body(&mockup, selector);
        let generated = rule_body(THEME_CSS, selector);
        for (name, token) in NAMES {
            let want = value_of(&drawn, name).expect("a mockup colour");
            let have = value_of(&generated, token).expect("a generated colour");
            if (theme, name) == KEPT {
                assert_ne!(have, want, "{theme:?} {token}: the kept difference is gone");
            } else {
                assert_eq!(have, want, "{theme:?} {token} against the mockup {name}");
            }
        }
        let accent = value_of(&drawn, "--accent").expect("a mockup accent");
        assert_eq!(
            hex(theme.palette().selection),
            accent,
            "{theme:?}: the canvas selection"
        );
    }
}

/// `UI-THREAD-100`: a rule that lays the soft ground of the accent inks no
/// text in the accent itself, which reads at 4.0:1 there in light.
#[test]
fn no_text_takes_the_bare_accent_on_its_soft_ground() {
    let mut inked = 0;
    for (selector, body) in rules(SHELL_CSS) {
        let ground = value_of(&body, "background").unwrap_or_default();
        if ground.contains("var(--accent-soft)") {
            let ink = value_of(&body, "color");
            assert_ne!(ink, Some("var(--accent)"), "`{selector}`");
            inked += usize::from(ink == Some("var(--accent-text)"));
        }
    }
    assert!(inked > 10, "{inked} rules ink a text on the soft ground");
}

/// `UI-THREAD-099`: the hint of an empty field takes a grey of the chrome in
/// each field. The browser paints its own otherwise, in one grey for both
/// themes.
#[test]
fn the_hint_of_an_empty_field_takes_a_grey_of_the_chrome() {
    let hint = rule_body(SHELL_CSS, "::placeholder");
    assert_eq!(value_of(&hint, "color"), Some("var(--text-faint)"));
    assert_eq!(
        value_of(&hint, "opacity"),
        Some("1"),
        "Firefox fades a hint on its own"
    );
    for (selector, body) in rules(SHELL_CSS) {
        if selector.contains("::placeholder") {
            let ink = value_of(&body, "color");
            assert!(
                matches!(ink, Some("var(--text-faint)" | "var(--text-dim)")),
                "`{selector}` takes {ink:?}"
            );
        }
    }
}

/// `CHROME-282`: the tag of each home region in the palette reads the
/// colour the mockup gives the role of that region, in both themes.
#[test]
fn each_palette_tag_takes_the_mockup_colour_of_its_region() {
    // (data-home, mockup role, property the rule reads)
    const TAGS: [(&str, &str, &str); 6] = [
        ("status-bar", "--role-view", "--home-status-bar"),
        ("context-panel", "--role-doc", "--home-context-panel"),
        ("creation-bar", "--role-modes", "--home-creation-bar"),
        ("context-menu", "--role-ctx", "--home-context-menu"),
        ("ambre-menu", "--role-file", "--home-ambre-menu"),
        ("avatar-menu", "--role-me", "--home-avatar-menu"),
    ];
    let mockup = mockup_style();
    for (home, role, token) in TAGS {
        let selector = format!(".ambre-palette-home[data-home=\"{home}\"]");
        let token_read = format!("var({token})");
        assert_eq!(
            value_of(&rule_body(SHELL_CSS, &selector), "color"),
            Some(token_read.as_str()),
            "`{selector}`"
        );
        for selector in [":root", ":root[data-theme=\"dark\"]"] {
            let want = value_of(&rule_body(&mockup, selector), role).map(str::to_owned);
            let have = value_of(&rule_body(THEME_CSS, selector), token).map(str::to_owned);
            assert!(want.is_some(), "the mockup `{selector}` names {role}");
            assert_eq!(have, want, "`{selector}` {token} against the mockup {role}");
        }
    }
}

/// `CHROME-373`: an entry of a header menu or of the context menu lights
/// under the pointer or the keys, never on a bare focus. A menu that a
/// press of the pointer opens moves the focus to its first entry, and the
/// mockup lights none.
#[test]
fn a_menu_entry_lights_under_the_keys_and_never_on_a_bare_focus() {
    let css = uncommented(SHELL_CSS);
    for entry in [".ambre-menu-item", ".ambre-ctx-item", ".ambre-ctx-disabled"] {
        let bare = format!("{entry}:focus");
        let lit: Vec<&str> = css
            .match_indices(&bare)
            .map(|(at, _)| &css[at + bare.len()..])
            .filter(|after| !after.starts_with("-visible"))
            .collect();
        assert!(lit.is_empty(), "`{bare}` lights an entry on a bare focus");
        assert!(
            css.contains(&format!("{entry}:focus-visible")),
            "`{entry}` lights under the keys"
        );
    }
}

/// `CHROME-376`: the command palette takes the width of the mockup. It
/// lies as far from the top as the mockup's scrim pads it. Its scrim
/// blurs nothing, and its token holds the mockup's colour in both themes.
#[test]
fn the_palette_takes_the_width_place_and_scrim_of_the_mockup() {
    let mockup = mockup_style();
    let width = value_of(&rule_body(&mockup, ".palette"), "width").map(str::to_owned);
    let top = value_of(&rule_body(&mockup, ".scrim"), "padding-top").map(str::to_owned);
    let scrim = value_of(&rule_body(&mockup, ".scrim"), "background").map(str::to_owned);
    let modal = rule_body(SHELL_CSS, ".ambre-dialog.ambre-palette-modal");
    assert_eq!(value_of(&modal, "top").map(str::to_owned), top);
    let width = width.expect("the mockup sizes the palette");
    assert!(
        value_of(&modal, "width").is_some_and(|w| w.starts_with(&format!("min({width},"))),
        "the palette is {width} wide"
    );
    let backdrop = rule_body(SHELL_CSS, ".ambre-dialog.ambre-palette-modal::backdrop");
    assert_eq!(value_of(&backdrop, "background"), Some("var(--scrim-soft)"));
    assert_eq!(value_of(&backdrop, "backdrop-filter"), Some("none"));
    for selector in [":root", ":root[data-theme=\"dark\"]"] {
        let have = value_of(&rule_body(THEME_CSS, selector), "--scrim-soft").map(str::to_owned);
        assert_eq!(
            have, scrim,
            "`{selector}` --scrim-soft against the mockup scrim"
        );
    }
}

/// `UI-THREAD-071`: the body and the shell set the body size, and the
/// mockup sets its body text at that size.
#[test]
fn the_chrome_text_takes_the_body_size_of_the_mockup() {
    let drawn = rule_body(&mockup_style(), "body");
    let size = super::FONT_BODY.get();
    assert_eq!(
        value_of(&drawn, "font-size"),
        Some(format!("{size}px").as_str())
    );
    for selector in ["body", ".ambre-shell"] {
        assert_eq!(
            value_of(&rule_body(SHELL_CSS, selector), "font-size"),
            Some("var(--font-body)"),
            "`{selector}`"
        );
    }
}

/// `UI-THREAD-072`: the Ambre and avatar menus, the context menu and the
/// palette lie on the surface, as each popover of the mockup does.
#[test]
fn every_popover_lies_on_the_surface() {
    let mockup = mockup_style();
    for selector in [".pop", ".palette"] {
        assert_eq!(
            value_of(&rule_body(&mockup, selector), "background"),
            Some("var(--surface)"),
            "the mockup `{selector}`"
        );
    }
    for selector in [
        ".ambre-header-menu-list",
        ".ambre-ctx-menu",
        ".ambre-palette",
    ] {
        assert_eq!(
            value_of(&rule_body(SHELL_CSS, selector), "background"),
            Some("var(--surface)"),
            "`{selector}`"
        );
    }
}
