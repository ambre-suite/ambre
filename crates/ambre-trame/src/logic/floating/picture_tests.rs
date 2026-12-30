//! The picture of a chart, from the command to the bytes of the PNG.

use ambre_bus::CopyTicket;
use ambre_bus::interop::InteropAnswer;
use ambre_chart::{ChartInks, ChartSetting};
use ambre_convert::{Conversion, Converter};
use ambre_core::id::{Floating, Id};
use ambre_core::{ConverterFamily, Payload, StopCause, Validated};
use ambre_draw::testing::shipped_font_context;

use crate::TrameEvent;
use crate::logic::floating::tests::{add, sales, views, write};
use crate::logic::test_support::rect;
use crate::logic::{TrameOutcome, TrameState};
use crate::message::{ChartPicture, FloatingWrite};
use ambre_bus::PictureTarget;

fn charted() -> (TrameState, Id<Floating>) {
    let mut state = sales(1);
    let chart = add(&mut state, rect(0, 0, 4, 2));
    (state, chart)
}

const COPY: PictureTarget = PictureTarget::Clipboard(CopyTicket::FIRST);

/// What the module is asked to fill.
fn asked(state: &mut TrameState, chart: &Id<Floating>, to: PictureTarget) -> Vec<Conversion> {
    let picture = ChartPicture {
        chart: chart.clone(),
        to,
        language: ambre_commands::Locale::En,
    };
    state
        .picture_start(&picture, &mut shipped_font_context())
        .expect("the chart stands");
    let (tickets, conversions): (Vec<_>, Vec<_>) = state.take_file_requests().into_iter().unzip();
    assert_eq!(tickets.len(), 1);
    conversions
}

/// Ask for the picture, and answer as the converter thread does.
fn answered(state: &mut TrameState, chart: &Id<Floating>, to: PictureTarget) -> TrameOutcome {
    let picture = ChartPicture {
        chart: chart.clone(),
        to,
        language: ambre_commands::Locale::En,
    };
    let fonts = &mut shipped_font_context();
    state.picture_start(&picture, fonts).expect("it starts");
    let module = Converter::load(ConverterFamily::Pdf, &Payload::new(Vec::new()));
    let module = module.expect("the host links the engine");
    let mut requests = state.take_file_requests();
    let (ticket, conversion) = requests.pop().expect("one request");
    state
        .handle_file_converted(ticket, module.convert(&conversion))
        .expect("the answer lands")
}

/// The width and the height a PNG declares.
fn png_size(bytes: &[u8]) -> (u32, u32) {
    assert_eq!(bytes.get(..8), Some(&b"\x89PNG\r\n\x1a\n"[..]));
    let side = |at: usize| {
        let bytes: [u8; 4] = bytes[at..at + 4].try_into().expect("four bytes");
        u32::from_be_bytes(bytes)
    };
    (side(16), side(20))
}

/// `CHART-048`, `CHART-049`: a copy answers the PNG of the chart alone, at
/// twice its size on the sheet, and writes nothing.
#[test]
fn a_copy_answers_the_picture_of_the_chart_and_writes_nothing() {
    let (mut state, chart) = charted();
    let before = state.doc.oplog_vv();
    let outcome = answered(&mut state, &chart, COPY);
    let [TrameEvent::Picture(ticket, Some(png))] = outcome.display.as_slice() else {
        panic!("one picture: {:?}", outcome.display);
    };
    assert_eq!(*ticket, CopyTicket::FIRST);
    assert_eq!(png_size(png.as_bytes()), (800, 540));
    assert!(outcome.update.is_none());
    assert_eq!(state.doc.oplog_vv(), before);
}

/// `CHART-048`: a saved picture is a file named after the chart, or after its
/// sheet while the chart has no title.
#[test]
fn a_saved_picture_takes_the_title_of_the_chart() {
    let (mut state, chart) = charted();
    let name = |state: &mut TrameState| {
        let outcome = answered(state, &chart, PictureTarget::File);
        let [TrameEvent::Interop(InteropAnswer::ExportReady { file, .. })] =
            outcome.display.as_slice()
        else {
            panic!("one file: {:?}", outcome.display);
        };
        assert_eq!(png_size(file.data.as_bytes()), (800, 540));
        file.filename.to_string()
    };
    assert_eq!(name(&mut state), "Sheet1.png");
    let title = ChartSetting::Title(Some(Validated::new("Turnover")));
    let set = FloatingWrite::Set {
        id: chart.clone(),
        settings: vec![title],
    };
    write(&mut state, set);
    assert_eq!(name(&mut state), "Turnover.png");
}

/// `CHART-026`: a picture takes the light colours, whatever the screen shows.
#[test]
fn a_picture_takes_the_light_colours() {
    let (mut state, chart) = charted();
    let page = format!("{:?}", asked(&mut state, &chart, COPY));
    let paper = |inks: &ChartInks| format!("{:?}", ambre_draw::list::rgba_of(inks.surface));
    assert!(page.contains(&paper(&ChartInks::LIGHT)), "{page:.2000}");
    assert!(!page.contains(&paper(&ChartInks::DARK)));
}

/// A chart deleted since the gesture leaves no picture, and says why.
#[test]
fn a_chart_that_is_gone_leaves_no_picture() {
    let (mut state, chart) = charted();
    write(&mut state, FloatingWrite::Remove { id: chart.clone() });
    assert!(views(&mut state).is_empty());
    let picture = ChartPicture {
        chart,
        to: COPY,
        language: ambre_commands::Locale::En,
    };
    let refused = state.picture_start(&picture, &mut shipped_font_context());
    assert_eq!(refused, Err(StopCause::SourceGone));
    assert!(state.take_file_requests().is_empty());
}
