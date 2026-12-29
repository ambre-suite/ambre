use super::Theme;
use ambre_draw::Color;

/// The relative luminance of an opaque colour (WCAG 2.2).
fn luminance(colour: Color) -> f64 {
    let [r, g, b, _] = colour.to_rgba8().to_u8_array();
    let linear = |c: u8| {
        let c = f64::from(c) / 255.0;
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
}

/// The contrast ratio of two opaque colours (WCAG 2.2).
fn contrast(a: Color, b: Color) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// `UI-THREAD-069`: the grounds the canvas draws are the warm surfaces of
/// the chrome, in both themes. A grid lies on the surface. Its headers,
/// and the ground around a page or under a board, lie on the sunken one.
/// A grid line is the chrome's border. Every text drawn on one of those
/// grounds passes the AA ratio for body text.
#[test]
fn the_canvas_grounds_are_the_warm_chrome_surfaces_and_their_text_passes_aa() {
    for theme in [Theme::Light, Theme::Dark] {
        let canvas = theme.palette();
        let chrome = theme.chrome_palette();
        assert_eq!(canvas.content_bg, chrome.surface, "{theme:?}: grid ground");
        assert_eq!(canvas.header_bg, chrome.surface_2, "{theme:?}: header");
        assert_eq!(canvas.ground, chrome.surface_2, "{theme:?}: ground");
        assert_eq!(
            canvas.header_hover, chrome.surface_hover,
            "{theme:?}: hover"
        );
        assert_eq!(
            canvas.header_active, chrome.accent_soft,
            "{theme:?}: active"
        );
        assert_eq!(canvas.grid_line, chrome.border, "{theme:?}: grid line");
        let pairs = [
            ("cell text", canvas.cell_text, canvas.content_bg),
            ("header text", canvas.header_text, canvas.header_bg),
            ("hovered header", canvas.header_text, canvas.header_hover),
            ("active header", canvas.header_text, canvas.header_active),
        ];
        for (what, ink, ground) in pairs {
            let ratio = contrast(ink, ground);
            assert!(ratio >= 4.5, "{theme:?}: {what} at {ratio:.2}:1");
        }
    }
}

/// `UI-THREAD-098`: each ink of a text of the chrome passes the AA ratio for
/// body text on the three grounds, in both themes. The muted ink and the
/// faint one stay two steps a user tells apart.
#[test]
fn each_ink_of_the_chrome_passes_aa_and_the_two_greys_stay_apart() {
    for theme in [Theme::Light, Theme::Dark] {
        let c = theme.chrome_palette();
        let inks = [
            ("text", c.text),
            ("muted", c.text_dim),
            ("faint", c.text_faint),
        ];
        let grounds = [
            ("page", c.bg),
            ("surface", c.surface),
            ("sunken", c.surface_2),
        ];
        for (what, ink) in inks {
            for (on, ground) in grounds {
                let ratio = contrast(ink, ground);
                assert!(
                    ratio >= 4.5,
                    "{theme:?}: {what} text on the {on} at {ratio:.2}:1"
                );
            }
        }
        let apart = contrast(c.text_dim, c.text_faint);
        assert!(
            apart >= 1.3,
            "{theme:?}: the two greys at {apart:.2}:1 of each other"
        );
    }
}

/// `UI-THREAD-100`: a text in the accent passes the AA ratio for body text on
/// each ground it stands on. So does the tag of each home region on a row of
/// the palette, lit or not.
#[test]
fn the_ink_of_the_accent_and_the_region_tags_pass_aa_on_their_grounds() {
    for theme in [Theme::Light, Theme::Dark] {
        let c = theme.chrome_palette();
        let on_accent_ground = [
            ("soft", c.accent_soft),
            ("hovered", c.surface_hover),
            ("sunken", c.surface_2),
            ("surface", c.surface),
        ]
        .map(|(on, ground)| ("accent text", c.accent_text, on, ground));
        let tags = [
            ("status bar", c.home_status_bar),
            ("context panel", c.home_context_panel),
            ("creation bar", c.home_creation_bar),
            ("context menu", c.home_context_menu),
            ("Ambre menu", c.home_ambre_menu),
            ("avatar menu", c.home_avatar_menu),
        ];
        let on_rows = tags.into_iter().flat_map(|(what, ink)| {
            [("a row", c.surface), ("the lit row", c.surface_2)]
                .map(|(on, ground)| (what, ink, on, ground))
        });
        for (what, ink, on, ground) in on_accent_ground.into_iter().chain(on_rows) {
            let ratio = contrast(ink, ground);
            assert!(ratio >= 4.5, "{theme:?}: {what} on {on} at {ratio:.2}:1");
        }
    }
}

/// `CHROME-556`: each ink of a text of the faces before the home passes
/// the AA ratio for body text on its ground, in both themes. The card and the phone screen are the surface; the account
/// row and the list of the words are the sunken surface. The faint ink
/// draws no text there.
#[test]
fn the_faces_before_the_home_pass_aa_in_both_themes() {
    for theme in [Theme::Light, Theme::Dark] {
        let c = theme.chrome_palette();
        let pairs = [
            ("text on the card", c.text, c.surface),
            ("muted text on the card", c.text_dim, c.surface),
            ("text on the sunken row", c.text, c.surface_2),
            ("muted text on the sunken row", c.text_dim, c.surface_2),
            ("an alert on the card", c.error, c.surface),
            ("the primary action", c.on_accent, c.accent),
            ("the page around the card", c.text_dim, c.bg),
        ];
        for (what, ink, ground) in pairs {
            let ratio = contrast(ink, ground);
            assert!(ratio >= 4.5, "{theme:?}: {what} at {ratio:.2}:1");
        }
    }
}
