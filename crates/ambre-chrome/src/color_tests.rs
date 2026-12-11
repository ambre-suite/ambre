use super::*;

/// `SETTINGS-054`: a word of the shared chrome shows in the interface
/// language of the page. The swatches name their colour in French.
#[test]
fn the_swatches_name_their_colour_in_the_interface_language() {
    ambre_commands::show_locale(ambre_commands::Locale::Fr);
    let names: Vec<&str> = INLINE
        .iter()
        .map(|(n, _, _)| ambre_commands::shown(n))
        .collect();
    ambre_commands::show_locale(ambre_commands::Locale::En);
    assert_eq!(names[..3], ["Noir", "Gris clair", "Rouge"]);
    assert_eq!(ambre_commands::shown(&INLINE[0].0), "Black");
}

#[test]
fn parse_hex_reads_the_native_widget_value() {
    let red = Pick::keeping_alpha(Rgb::from_bits(0xff_0000));
    assert_eq!(parse_hex_color("#ff0000"), Some(red));
    let black = Pick::keeping_alpha(Rgb::from_bits(0x00_0000));
    assert_eq!(parse_hex_color("#000000"), Some(black));
}

#[test]
fn parse_hex_reads_an_eight_digit_spelling_with_its_alpha() {
    let pick = Pick {
        rgb: Rgb::from_bits(0x80_ff00),
        alpha: Some(Alpha::new(0x40)),
    };
    assert_eq!(parse_hex_color("#80ff0040"), Some(pick));
}

#[test]
fn parse_hex_rejects_garbage() {
    assert_eq!(parse_hex_color("ff0000"), None); // no leading '#'
    assert_eq!(parse_hex_color("#zzz"), None);
    assert_eq!(parse_hex_color("#80ff000"), None);
    assert_eq!(parse_hex_color("#80ff00000"), None);
    assert_eq!(parse_hex_color("#+fffff"), None);
    assert_eq!(parse_hex_color("#+fffffff"), None);
}

#[test]
fn a_repaint_keeps_the_alpha_of_the_current_colour() {
    let rgb = Pick::keeping_alpha(Rgb::from_bits(0x00_ff00));
    let translucent = Rgba::from_bits(0xabcd_ef80);
    assert_eq!(
        repaint(Some(translucent), rgb),
        Rgba::from_bits(0x00ff_0080)
    );
    assert_eq!(repaint(None::<Rgba>, rgb), Rgba::from_bits(0x00ff_00ff));
    assert_eq!(
        repaint(Some(Rgb::from_bits(0x12_3456)), rgb),
        Rgb::from_bits(0x00_ff00)
    );
}

/// An eight-digit pick puts its alpha in the colour's alpha when the
/// packing holds one, and an RGB packing drops it.
#[test]
fn a_picked_alpha_reaches_the_colour_that_holds_one() {
    let pick = parse_hex_color("#00ff0040").unwrap();
    let translucent = Rgba::from_bits(0xabcd_ef80);
    assert_eq!(
        repaint(Some(translucent), pick),
        Rgba::from_bits(0x00ff_0040)
    );
    assert_eq!(repaint(None::<Rgba>, pick), Rgba::from_bits(0x00ff_0040));
    assert_eq!(
        repaint(Some(Rgb::from_bits(0x12_3456)), pick),
        Rgb::from_bits(0x00_ff00)
    );
}

#[test]
fn an_rgb_reads_as_opaque_and_drops_a_picked_alpha() {
    let rgb = Rgb::from_bits(0x12_3456);
    assert_eq!(rgb.as_rgba(), Rgba::from_bits(0x1234_56ff));
    assert_eq!(Rgb::from_rgba(Rgba::from_bits(0x1234_5680)), rgb);
}
