//! The picture of a chart of the board, from the command to the bytes.

use ambre_bus::CopyTicket;
use ambre_chart::{ChartInks, ChartSetting};
use ambre_convert::Converter;
use ambre_core::id::{Element, Id};
use ambre_core::{ConverterFamily, Payload, Rgba, Validated};
use ambre_draw::testing::shipped_font_context;

use super::*;
use crate::message::{ChartContent, ChartWrite, ElementKind, InitContent, LookEdit, ToileCommand};

const COPY: PictureTarget = PictureTarget::Clipboard(CopyTicket::FIRST);

/// A board of one chart, turned.
fn charted() -> (ToileState, Id<Element>) {
    let mut state = ToileState::new();
    let number =
        |value| ambre_chart::FileCell::Number(ambre_core::Bounded::new(value).expect("a figure"));
    let out = state.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Chart,
        at: kurbo::Point::new(-50.0, 900.0),
        size: kurbo::Size::new(960.0, 640.0),
        content: InitContent::Chart(Box::new(ChartContent {
            cells: vec![
                vec![number(0.0), number(1.0)],
                vec![number(1.0), number(4.0)],
            ],
            ..ChartContent::default()
        })),
        fill: None,
        correlate: None,
    });
    let made = out.display.into_iter().find_map(|event| match event {
        ToileEvent::ElementCreated { id, .. } => Some(id),
        _ => None,
    });
    let id = made.expect("the chart is made");
    state.handle_command(ToileCommand::RotateElement {
        id: id.clone(),
        radians: ambre_core::Radians::new(0.5),
    });
    (state, id)
}

fn picture(chart: &Id<Element>, to: PictureTarget) -> ChartPicture {
    ChartPicture {
        chart: chart.clone(),
        to,
        language: ambre_commands::Locale::En,
    }
}

/// Ask for the picture, and answer as the converter thread does.
fn answered(state: &mut ToileState, chart: &Id<Element>, to: PictureTarget) -> ToileOutcome {
    let fonts = &mut shipped_font_context();
    let started = state.picture_start(&picture(chart, to), fonts);
    started.expect("it starts");
    let module = Converter::load(ConverterFamily::Pdf, &Payload::new(Vec::new()));
    let module = module.expect("the host links the engine");
    let (ticket, conversion) = state.take_file_requests().pop().expect("one request");
    let answer = state.handle_file_converted(ticket, module.convert(&conversion));
    answer.expect("the answer lands")
}

/// `CHART-048`, `CHART-049`: a copy answers the PNG of the chart alone, at
/// twice its size on the board, and writes nothing.
#[test]
fn a_copy_answers_the_picture_of_the_chart_and_writes_nothing() {
    let (mut state, chart) = charted();
    let before = state.doc.oplog_vv();
    let outcome = answered(&mut state, &chart, COPY);
    let [ToileEvent::Picture(ticket, Some(png))] = outcome.display.as_slice() else {
        panic!("one picture: {:?}", outcome.display);
    };
    assert_eq!(*ticket, CopyTicket::FIRST);
    let side = |at: usize| {
        let bytes: [u8; 4] = png.as_bytes()[at..at + 4].try_into().expect("four bytes");
        u32::from_be_bytes(bytes)
    };
    assert_eq!((side(16), side(20)), (1920, 1280));
    assert!(outcome.update.is_none());
    assert_eq!(state.doc.oplog_vv(), before);
}

/// `CHART-048`: a saved picture is a file named after the chart.
#[test]
fn a_saved_picture_takes_the_title_of_the_chart() {
    let (mut state, chart) = charted();
    let name = |state: &mut ToileState| {
        let outcome = answered(state, &chart, PictureTarget::File);
        let [ToileEvent::Interop(InteropAnswer::ExportReady { file, .. })] =
            outcome.display.as_slice()
        else {
            panic!("one file: {:?}", outcome.display);
        };
        file.filename.to_string()
    };
    assert_eq!(name(&mut state), "chart.png");
    let title = ChartSetting::Title(Some(Validated::new("Votes".to_owned())));
    state.handle_command(ToileCommand::EditChart {
        id: chart.clone(),
        write: ChartWrite::Set(vec![title]),
    });
    assert_eq!(name(&mut state), "Votes.png");
}

/// `CHART-026`: a picture takes the light colours, and the ground the user
/// picked.
#[test]
fn a_picture_takes_the_light_colours_or_the_picked_ground() {
    let (mut state, chart) = charted();
    let page = |state: &mut ToileState| {
        let fonts = &mut shipped_font_context();
        let started = state.picture_start(&picture(&chart, COPY), fonts);
        started.expect("it starts");
        format!("{:?}", state.take_file_requests())
    };
    let colour = |of| format!("{:?}", ambre_draw::list::rgba_of(of));
    let light = page(&mut state);
    assert!(light.contains(&colour(ChartInks::LIGHT.muted)));
    assert!(!light.contains(&colour(ChartInks::DARK.muted)));
    let night = Rgba::from_bits(0x1011_12ff);
    state.handle_command(ToileCommand::RestyleElements {
        ids: vec![chart.clone()],
        edits: vec![LookEdit::Fill(Some(night))],
    });
    let picked = page(&mut state);
    assert!(picked.contains(&colour(ChartInks::DARK.muted)));
}

/// `UI-THREAD-095`: a chart deleted since the gesture leaves no picture, and
/// the copy that waits for it ends.
#[test]
fn a_chart_that_is_gone_leaves_no_picture() {
    let (mut state, chart) = charted();
    state.handle_command(ToileCommand::DeleteElements {
        ids: vec![chart.clone()],
    });
    let refused = state.picture_start(&picture(&chart, COPY), &mut shipped_font_context());
    assert_eq!(refused, Err(StopCause::SourceGone));
    assert!(state.take_file_requests().is_empty());
    let told = picture_stopped(COPY, StopCause::SourceGone).display;
    assert!(
        matches!(
            told.as_slice(),
            [
                ToileEvent::Interop(InteropAnswer::Failed { .. }),
                ToileEvent::Picture(_, None)
            ]
        ),
        "{told:?}"
    );
}
