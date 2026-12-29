//! The charts of a sheet through a file and back.

use ambre_bus::interop::{InteropAnswer, InteropRequest, Outcome};
use ambre_chart::{
    AxisRole, AxisSetting, ChartKind, ChartLoss, ChartSetting, FileAcross, ForeignKind,
    LegendPlace, SeriesSetting, Smoothing, SolidBar,
};
use ambre_core::{Bounded, Payload, Rgb};
use ambre_xlsx::report::XlsxConstruct;

use super::*;
use crate::message::{TrameConstruct, TrameExport, TrameImport, TrameReport, WorkbookImport};

/// The formats a chart leaves in.
#[derive(Clone, Copy, Debug)]
enum Format {
    Xlsx,
    Ods,
}

fn office() -> ambre_convert::Converter {
    let nothing = Payload::new(Vec::new());
    ambre_convert::Converter::load(ambre_core::ConverterFamily::Office, &nothing)
        .expect("the host links the engine")
}

fn export(
    state: &mut TrameState,
    format: Format,
) -> (Payload<ambre_client_core::FileBytes>, TrameReport) {
    let format = match format {
        Format::Xlsx => TrameExport::Xlsx,
        Format::Ods => TrameExport::Ods,
    };
    let command = TrameCommand::Interop(InteropRequest::Export(format));
    let out = state.convert_in_place(command, &office());
    out.display
        .into_iter()
        .find_map(|event| match event {
            TrameEvent::Interop(InteropAnswer::ExportReady { file, report }) => {
                Some((Payload::new(file.data.as_bytes().to_vec()), report))
            }
            _ => None,
        })
        .expect("an export answers its file")
}

/// A new workbook that holds what `data` holds, and what the import says.
fn import(
    data: Payload<ambre_client_core::FileBytes>,
    format: Format,
) -> (TrameState, TrameReport) {
    let mut state = TrameState::with_peer(PeerId::new(77));
    let data = WorkbookImport { data };
    let command = TrameCommand::Interop(InteropRequest::Import(match format {
        Format::Xlsx => TrameImport::Xlsx(data),
        Format::Ods => TrameImport::Ods(data),
    }));
    let mut out = state.convert_in_place(command, &office());
    while state.has_pending_work() {
        out = state.resume();
    }
    let report = out.display.into_iter().find_map(|event| match event {
        TrameEvent::Interop(InteropAnswer::ImportCompleted { report }) => Some(report),
        _ => None,
    });
    (state, report.expect("an import ends on its report"))
}

fn count(report: &TrameReport, construct: XlsxConstruct, outcome: Outcome) -> u32 {
    report
        .count(TrameConstruct::Excel(construct), outcome)
        .get()
}

fn losses(report: &TrameReport) -> u32 {
    let ranges = XlsxConstruct::ChartPart(ChartLoss::Ranges);
    count(report, ranges, Outcome::Approximated)
        + count(report, ranges, Outcome::Dropped)
        + count(report, XlsxConstruct::Chart, Outcome::Dropped)
}

/// `CHART-029`: every setting, the hidden line, the order and the range of a
/// chart come back from both files.
#[test]
fn a_chart_comes_back_from_a_file_with_its_settings() {
    for format in [Format::Xlsx, Format::Ods] {
        for kind in ChartKind::ALL.iter().copied() {
            let mut state = sales(1);
            state.enter_text(Pos::new(0), Pos::new(3), "East".to_owned());
            for row in 1..5 {
                state.enter_text(Pos::new(row), Pos::new(3), "9".to_owned());
            }
            let id = add(&mut state, rect(0, 0, 4, 3));
            let shown = chart(&mut state);
            let (north, south, east) = (line(&shown, 0), line(&shown, 1), line(&shown, 2));
            for change in [
                FloatingWrite::Set {
                    id: id.clone(),
                    settings: vec![
                        ChartSetting::Kind(kind),
                        ChartSetting::Title(Some(Validated::new("Sales & more"))),
                        ChartSetting::Legend(LegendPlace::Right),
                    ],
                },
                FloatingWrite::Series {
                    id: id.clone(),
                    series: east.clone(),
                    change: SeriesChange::Look(SeriesSetting::Colour(Some(Rgb::from_bits(
                        0x0012_3456,
                    )))),
                },
                FloatingWrite::Series {
                    id: id.clone(),
                    series: south.clone(),
                    change: SeriesChange::Shown(SeriesShown::Hidden),
                },
                FloatingWrite::Order {
                    id: id.clone(),
                    order: vec![east, north, south],
                },
                FloatingWrite::Describe {
                    id: id.clone(),
                    text: "Two regions".to_owned(),
                },
            ] {
                write(&mut state, change);
            }
            let before = views(&mut state).pop().expect("the chart");
            let was = chart(&mut state);

            let (file, _) = export(&mut state, format);
            let (mut back, report) = import(file, format);
            let after = views(&mut back).pop().expect("the chart came back");
            let is = chart(&mut back);
            let context = format!("{kind:?} in {format:?}");
            assert_eq!(count(&report, XlsxConstruct::Chart, Outcome::Carried), 1);
            assert_eq!(losses(&report), 0, "{context}");
            assert_eq!(after.place.cell, before.place.cell, "{context}");
            assert!(
                (after.place.size.width - before.place.size.width)
                    .get()
                    .abs()
                    < 1.0
            );
            assert!(
                (after.place.size.height - before.place.size.height)
                    .get()
                    .abs()
                    < 1.0
            );
            assert_eq!(after.description, before.description);
            assert_eq!(range(&is), range(&was), "{context}");
            assert_eq!(names(&is)[..2], names(&was)[..2], "{context}");
            assert_eq!(values(&is), values(&was), "{context}");
            assert_eq!(is.choices.look.kind, kind);
            assert_eq!(is.choices.look.title, was.choices.look.title);
            assert_eq!(is.choices.look.legend, was.choices.look.legend, "{context}");
            // The slices of a pie take the colours of their places.
            if !kind.is_round() {
                assert_eq!(
                    is.series[0].look.colour, was.series[0].look.colour,
                    "{context}"
                );
            }
            let hidden = is
                .series
                .iter()
                .filter(|one| one.shown == SeriesShown::Hidden);
            assert_eq!(
                hidden.map(|one| one.name.as_str()).collect::<Vec<_>>(),
                ["South"]
            );
        }
    }
}

/// `CHART-029`: a chart that reads rows, on another sheet, whose name Excel
/// quotes.
#[test]
fn a_chart_finds_the_rows_of_another_sheet() {
    for format in [Format::Xlsx, Format::Ods] {
        let mut state = sales(1);
        let data = state.active_sheet.clone();
        let id = add(&mut state, rect(0, 0, 4, 2));
        write(
            &mut state,
            FloatingWrite::Source {
                id: id.clone(),
                source: ChartSource {
                    range: rect(1, 0, 4, 2),
                    series_in: SeriesIn::Rows,
                    heads: ChartHeads {
                        series: LineNames::Names,
                        places: LineNames::Values,
                    },
                },
            },
        );
        state.handle_command(TrameCommand::RenameSheet {
            sheet_id: data.clone(),
            name: crate::message::SheetName::new("L'année 1").expect("a name"),
        });
        let was = chart(&mut state);
        assert_eq!(values(&was)[0], [10.0, 4.0]);
        let (_, record) = state.floating_records(&data).pop().expect("the chart");
        write(&mut state, FloatingWrite::Remove { id });
        state.handle_command(TrameCommand::CreateSheet {
            name: crate::message::SheetName::new("Front").expect("a name"),
        });
        let sheets = state.sheet_order_ids();
        let front = sheets
            .iter()
            .find(|id| **id != data)
            .expect("a new sheet")
            .clone();
        let copy = Id::from_text("copy".to_owned());
        state
            .create_floating(&front, &copy, &record)
            .expect("written");
        state.doc.commit();

        let (file, _) = export(&mut state, format);
        let (mut back, report) = import(file, format);
        assert_eq!(losses(&report), 0, "{format:?}");
        let sheets = back.sheet_order_ids();
        let holds = |id: &&Id<_>| !back.floating_records(id).is_empty();
        let on = sheets.iter().find(holds).expect("the chart landed").clone();
        back.handle_command(TrameCommand::ActivateSheet { sheet_id: on });
        let is = chart(&mut back);
        assert_eq!(values(&is), values(&was), "{format:?}");
        assert_eq!(names(&is), names(&was));
        assert_eq!(range(&is), range(&was));
        assert_eq!(
            is.source.expect("it reads").source.series_in,
            SeriesIn::Rows
        );
    }
}

/// `CHART-031`, `CHART-032`, `CHART-033`: a 3D chart draws flat, the report
/// names it, and the next file holds it as 3D again.
#[test]
fn a_solid_chart_draws_flat_and_leaves_solid() {
    let mut state = sales(1);
    let id = add(&mut state, rect(0, 0, 4, 2));
    let sheet = state.active_sheet.clone();
    let (_, mut record) = state.floating_records(&sheet).pop().expect("the chart");
    write(&mut state, FloatingWrite::Remove { id });
    let solid = ambre_chart::Solid {
        bars: SolidBar::Cylinder,
        tilt: Bounded::new(15),
        turn: Bounded::new(20),
        ..ambre_chart::Solid::default()
    };
    let Body::Chart(held) = &mut record.body else {
        panic!("a chart");
    };
    held.solid = Some(solid);
    let id = Id::from_text("solid".to_owned());
    state
        .create_floating(&sheet, &id, &record)
        .expect("written");
    state.doc.commit();
    let flat = chart(&mut state);

    let mut file = export(&mut state, Format::Xlsx).0;
    for _ in 0..2 {
        let (mut back, report) = import(file, Format::Xlsx);
        assert_eq!(
            count(&report, XlsxConstruct::SolidChart, Outcome::Approximated),
            1
        );
        assert_eq!(values(&chart(&mut back)), values(&flat));
        let on = back.active_sheet.clone();
        let (_, held) = back.floating_records(&on).pop().expect("the chart");
        assert_eq!(held.body.into_chart().expect("a chart").solid, Some(solid));
        file = export(&mut back, Format::Xlsx).0;
    }
}

/// `CHART-029`, `CHART-034`, `TRAME-IO-012`: every chart of a workbook another program wrote
/// lands, but the kind Ambre does not draw, which the report names.
#[test]
fn the_charts_of_another_program_land_on_their_sheets() {
    let bytes = include_bytes!("../../../../ambre-xlsx/tests/fixtures/generated/charts.xlsx");
    let (state, report) = import(Payload::new(bytes.to_vec()), Format::Xlsx);
    let landed: usize = state
        .all_sheet_ids()
        .iter()
        .map(|id| state.floating_records(id).len())
        .sum();
    let carried = count(&report, XlsxConstruct::Chart, Outcome::Carried);
    assert_eq!((landed, carried), (15, 15));
    let radar = XlsxConstruct::ForeignChart(ForeignKind::Radar);
    assert_eq!(count(&report, radar, Outcome::Dropped), 1);
}

/// `CHART-029`: the days and the limits of an axis, and its format.
#[test]
fn an_axis_comes_back_from_a_file() {
    let mut state = sales(1);
    let id = add(&mut state, rect(0, 0, 4, 2));
    let axis = |setting| ChartSetting::Axis(AxisRole::Main, setting);
    let settings = vec![
        axis(AxisSetting::Title(Some(Validated::new("Euros")))),
        axis(AxisSetting::Lowest(Bounded::new(-5.0))),
        axis(AxisSetting::Highest(Bounded::new(50.0))),
        axis(AxisSetting::Step(Bounded::new(5.0))),
        axis(AxisSetting::Format(Some(Validated::new("0.00")))),
        ChartSetting::Kind(ChartKind::Lines),
    ];
    write(
        &mut state,
        FloatingWrite::Set {
            id: id.clone(),
            settings,
        },
    );
    let shown = chart(&mut state);
    let series = line(&shown, 1);
    let smooth = SeriesChange::Look(SeriesSetting::Smoothing(Smoothing::Smooth));
    write(
        &mut state,
        FloatingWrite::Series {
            id,
            series,
            change: smooth,
        },
    );
    let was = chart(&mut state).choices;
    let (file, _) = export(&mut state, Format::Xlsx);
    let (mut back, _) = import(file, Format::Xlsx);
    let is = chart(&mut back);
    assert_eq!(is.choices.look.main, was.look.main);
    assert_eq!(is.choices.formats.main, was.formats.main);
    assert_eq!(is.choices.places, None::<FileAcross>);
    assert_eq!(is.series[1].look.smoothing, Smoothing::Smooth);
}

/// `CHART-029`: a chart whose cells are gone leaves empty, and the report of
/// each way says so.
#[test]
fn a_chart_with_no_cells_is_named_in_the_report() {
    let mut state = TrameState::with_peer(PeerId::new(1));
    add(&mut state, rect(0, 0, 4, 2));
    let (file, report) = export(&mut state, Format::Xlsx);
    let ranges = XlsxConstruct::ChartPart(ChartLoss::Ranges);
    assert_eq!(count(&report, ranges, Outcome::Dropped), 1);
    let (_, report) = import(file, Format::Xlsx);
    assert_eq!(count(&report, XlsxConstruct::Chart, Outcome::Dropped), 1);
    assert_eq!(count(&report, XlsxConstruct::Chart, Outcome::Carried), 0);
}
