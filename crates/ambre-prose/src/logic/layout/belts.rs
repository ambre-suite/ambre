//! What holds the two rules no single call site can (`PROSE-107`,
//! `PROSE-113`).
//!
//! Both are bans, and a ban is only as good as the reach of what enforces
//! it. A test over one function proves nothing about the next one added
//! beside it. So these read the module's own source instead, and they fail
//! on the line that would break the rule wherever it lands.

/// Every source file of this module, with its name.
const SOURCES: [(&str, &str); 15] = [
    ("geometry.rs", include_str!("geometry.rs")),
    ("fonts.rs", include_str!("fonts.rs")),
    ("measure.rs", include_str!("measure.rs")),
    ("edit_window.rs", include_str!("edit_window.rs")),
    ("paragraph_build.rs", include_str!("paragraph_build.rs")),
    ("marked.rs", include_str!("marked.rs")),
    ("effective.rs", include_str!("effective.rs")),
    ("pass.rs", include_str!("pass.rs")),
    ("note_plan.rs", include_str!("note_plan.rs")),
    ("band_heights.rs", include_str!("band_heights.rs")),
    ("table.rs", include_str!("table.rs")),
    ("place.rs", include_str!("place.rs")),
    ("column.rs", include_str!("column.rs")),
    ("reflow.rs", include_str!("reflow.rs")),
    ("window.rs", include_str!("window.rs")),
];

/// The lines of a source, tests and comments dropped.
///
/// A ban is about what runs, and the tests below name the very tokens they
/// forbid. Everything from the `mod tests` marker on is therefore cut.
fn running_lines(source: &str) -> Vec<(usize, &str)> {
    let body = match source.find("\nmod tests {") {
        Some(at) => source.split_at(at).0,
        None => source,
    };
    body.lines()
        .enumerate()
        .map(|(index, line)| (index + 1, line.trim()))
        .filter(|(_, line)| !line.starts_with("//") && !line.is_empty())
        .collect()
}

/// Measuring reads the shipped faces and never the loaded collection
/// (`PROSE-107`).
///
/// `fonts.rs` is the one file allowed to touch a collection at all. It
/// reads one to report a gap, never to choose a face. Anywhere else, a
/// collection lookup is a measurement bent by the device.
#[test]
fn only_the_font_module_asks_a_context_what_it_holds() {
    for (name, source) in SOURCES {
        if name == "fonts.rs" {
            continue;
        }
        for (line, text) in running_lines(source) {
            assert!(
                !text.contains(".collection"),
                "{name}:{line} reaches into a font collection: {text}"
            );
        }
    }
}

/// Nothing that tells one peer from another reaches a measurement
/// (`PROSE-113`).
///
/// A layout is a pure function of the document, the page box and the
/// shipped faces. A peer id, a clock or a device setting in here would
/// make two peers disagree without either being wrong.
#[test]
fn nothing_identifying_a_peer_reaches_a_measurement() {
    const BANNED: [&str; 7] = [
        "PeerID",
        "peer_id",
        "SystemTime",
        "Instant",
        "now_ms",
        "now:",
        "random",
    ];
    for (name, source) in SOURCES {
        for (line, text) in running_lines(source) {
            for banned in BANNED {
                assert!(
                    !text.contains(banned),
                    "{name}:{line} names `{banned}` in a measurement: {text}"
                );
            }
        }
    }
}
