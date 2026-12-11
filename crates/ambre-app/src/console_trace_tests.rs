use tracing::Level;

use super::printed::{self, Printed};
use super::{Build, ConsoleLine, ConsoleTrace, TimingMark, level_style};

/// Runs `body` under the subscriber of `build`, and returns what it printed.
fn printed_under(build: Build, body: impl FnOnce()) -> Vec<Printed> {
    printed::take();
    tracing::subscriber::with_default(ConsoleTrace::new(build), body);
    printed::take()
}

fn lines(printed: &[Printed]) -> Vec<&ConsoleLine> {
    printed
        .iter()
        .filter_map(|p| match p {
            Printed::Line(line) => Some(line),
            Printed::Mark(_) => None,
        })
        .collect()
}

#[test]
fn our_targets_print_at_the_build_level_and_a_dependency_at_warn() {
    let printed = printed_under(Build::Debug, || {
        tracing::debug!(target: "ambre_logic::dispatch", "ours at debug");
        tracing::trace!(target: "ambre_logic::dispatch", "ours at trace");
        tracing::info!(target: "loro_internal::encoding", "dependency at info");
        tracing::warn!(target: "loro_internal::encoding", "dependency at warn");
        tracing::error!(target: "wgpu_core", "dependency at error");
    });
    let texts: Vec<_> = lines(&printed).iter().map(|l| l.text.clone()).collect();
    assert_eq!(texts.len(), 3, "{texts:?}");
    assert!(texts[0].ends_with(" ours at debug"));
    assert!(texts[1].ends_with(" dependency at warn"));
    assert!(texts[2].ends_with(" dependency at error"));
}

#[test]
fn a_dropped_event_formats_nothing() {
    use std::cell::Cell;
    use std::fmt;

    /// A field that counts each time a subscriber formats it.
    struct Counted<'a>(&'a Cell<u32>);
    impl fmt::Debug for Counted<'_> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            self.0.set(self.0.get() + 1);
            f.write_str("counted")
        }
    }

    let formatted = Cell::new(0);
    let printed = printed_under(Build::Release, || {
        tracing::info!(target: "loro_internal::encoding", field = ?Counted(&formatted));
        tracing::debug!(target: "ambre_logic", field = ?Counted(&formatted), "dropped");
    });
    assert!(printed.is_empty(), "{printed:?}");
    assert_eq!(formatted.get(), 0);
}

#[test]
fn a_release_build_drops_our_debug_events() {
    let printed = printed_under(Build::Release, || {
        tracing::debug!(target: "ambre_app", "dropped");
        tracing::info!(target: "ambre_app", "kept");
    });
    let texts: Vec<_> = lines(&printed).iter().map(|l| l.text.clone()).collect();
    assert_eq!(texts.len(), 1, "{texts:?}");
    assert!(texts[0].ends_with(" kept"));
}

#[test]
fn the_level_hint_is_the_build_level() {
    use tracing::Subscriber as _;
    use tracing::level_filters::LevelFilter;
    let hint = |build| ConsoleTrace::new(build).max_level_hint();
    assert_eq!(hint(Build::Debug), Some(LevelFilter::DEBUG));
    assert_eq!(hint(Build::Release), Some(LevelFilter::INFO));
}

#[test]
fn an_event_prints_one_styled_line_of_level_origin_message_and_fields() {
    let line = line!() + 2;
    let printed = printed_under(Build::Debug, || {
        tracing::warn!(target: "ambre_sync", seq = 7, doc = "d1", "late delta");
    });
    assert_eq!(
        lines(&printed),
        vec![&ConsoleLine {
            text: format!(
                "%cWARN%c {}:{line}%c late delta seq = 7;\ndoc = \"d1\";",
                file!()
            ),
            level_style: "color: orange; background: #444",
        }]
    );
}

#[test]
fn each_level_word_takes_the_colour_the_layer_drew() {
    let printed = printed_under(Build::Debug, || {
        tracing::debug!(target: "ambre_x", "d");
        tracing::info!(target: "ambre_x", "i");
        tracing::warn!(target: "ambre_x", "w");
        tracing::error!(target: "ambre_x", "e");
    });
    let styles: Vec<_> = lines(&printed).iter().map(|l| l.level_style).collect();
    assert_eq!(
        styles,
        [
            "color: lawngreen; background: #444",
            "color: whitesmoke; background: #444",
            "color: orange; background: #444",
            "color: red; background: #444",
        ]
    );
    // No build prints our TRACE events; the colour stays the layer's.
    assert_eq!(
        level_style(Level::TRACE),
        "color: dodgerblue; background: #444"
    );
}

#[test]
fn an_event_without_a_message_prints_its_fields_alone() {
    let printed = printed_under(Build::Debug, || {
        tracing::info!(target: "ambre_x", n = 3);
    });
    let texts: Vec<_> = lines(&printed).iter().map(|l| l.text.clone()).collect();
    assert_eq!(texts.len(), 1);
    assert!(texts[0].ends_with("%c n = 3;"), "{texts:?}");
}

#[test]
fn a_debug_build_marks_each_event_with_a_measure_of_its_text() {
    let printed = printed_under(Build::Debug, || {
        tracing::info!(target: "ambre_x", "first");
        tracing::info!(target: "ambre_x", k = 1, "second");
    });
    let module = module_path!();
    let marks: Vec<_> = printed
        .iter()
        .filter_map(|p| match p {
            Printed::Mark(mark) => Some(mark.clone()),
            Printed::Line(_) => None,
        })
        .collect();
    assert_eq!(
        marks,
        [
            TimingMark {
                mark: "c0".into(),
                measure: format!("INFO {module} first"),
            },
            TimingMark {
                mark: "c1".into(),
                measure: format!("INFO {module} second k = 1;"),
            },
        ]
    );
    // The mark follows the line of its own event.
    assert!(matches!(printed[0], Printed::Line(_)));
    assert!(matches!(printed[1], Printed::Mark(_)));
}

#[test]
fn a_release_build_leaves_no_timing_mark() {
    let printed = printed_under(Build::Release, || {
        tracing::info!(target: "ambre_x", "no mark");
    });
    assert!(printed.iter().all(|p| matches!(p, Printed::Line(_))));
    assert_eq!(printed.len(), 1);
}

#[test]
fn a_span_opened_on_the_client_prints_a_line_that_refuses_it() {
    let line = line!() + 2;
    let printed = printed_under(Build::Debug, || {
        let span = tracing::info_span!(target: "ambre_logic", "keystroke_pass", n = 1);
        let _entered = span.enter();
        tracing::info!(target: "ambre_logic", "inside");
    });
    assert_eq!(
        printed.first(),
        Some(&Printed::Line(ConsoleLine {
            text: format!("%cSPAN%c {}:{line}%c keystroke_pass: refused", file!()),
            level_style: "color: orange; background: #444",
        }))
    );
    // The event inside the refused span still prints.
    assert_eq!(lines(&printed).len(), 2);
}

#[test]
fn a_span_the_filter_drops_prints_nothing() {
    let printed = printed_under(Build::Release, || {
        let _span = tracing::debug_span!(target: "ambre_logic", "quiet").entered();
        let _dep = tracing::info_span!(target: "loro_internal", "import").entered();
    });
    assert!(printed.is_empty(), "{printed:?}");
}
