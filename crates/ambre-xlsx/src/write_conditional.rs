//! The conditional formats of a sheet as Excel's XML states them.

use std::fmt::Write as _;

use ambre_core::Rgb;

use crate::conditional::{Condition, ConditionalFormat, Highlight, RankEnd, RankUnit};
use crate::report::{Outcome, Report, XlsxConstruct};
use crate::xml;

/// The `conditionalFormatting` elements of a sheet, after its merges, as the
/// schema orders them. Each rule stops the rules after it when it holds:
/// Trame draws the first rule that matches. Each style joins `dxfs` once. A
/// rule with no range is dropped and counted.
///
/// Returns the `extLst` of the sheet, its last element. It says that a bar
/// starts at zero and has one colour, which the first schema cannot. It is
/// empty without a bar.
pub(crate) fn rules_xml(
    out: &mut String,
    rules: &[ConditionalFormat],
    dxfs: &mut Vec<Highlight>,
    report: &mut Report,
) -> String {
    let mut bars = String::new();
    for rule in rules {
        if rule.ranges.is_empty() {
            report.record(XlsxConstruct::ConditionalFormat, Outcome::Dropped);
            continue;
        }
        let sqref: Vec<String> = rule.ranges.iter().map(ToString::to_string).collect();
        let sqref = sqref.join(" ");
        let _ = write!(
            out,
            "<conditionalFormatting sqref=\"{sqref}\"><cfRule priority=\"{}\"",
            rule.priority
        );
        match &rule.test {
            Condition::Scale { low, middle, high } => scale_xml(out, *low, *middle, *high),
            Condition::Bar(colour) => {
                let id = format!("{{00000000-0000-4000-8000-{:012X}}}", rule.priority);
                bar_xml(out, *colour, &id);
                bar_extension_xml(&mut bars, *colour, &sqref, &id);
            }
            _ => test_xml(out, rule, dxfs),
        }
        out.push_str("</cfRule></conditionalFormatting>");
        report.record(XlsxConstruct::ConditionalFormat, Outcome::Carried);
    }
    if bars.is_empty() {
        return bars;
    }
    format!(
        "<extLst><ext uri=\"{{78C0D931-6437-407d-A8EE-F0AAD7539E65}}\" xmlns:x14=\"{X14_NS}\">\
         <x14:conditionalFormattings>{bars}</x14:conditionalFormattings></ext></extLst>"
    )
}

/// The namespace of the extensions of Excel 2010.
const X14_NS: &str = "http://schemas.microsoft.com/office/spreadsheetml/2009/9/main";

/// The namespace of the references inside them.
const XM_NS: &str = "http://schemas.microsoft.com/office/excel/2006/main";

/// A `color` element, opaque.
fn color_xml(colour: Rgb) -> String {
    format!("<color rgb=\"FF{:06X}\"/>", colour.bits())
}

/// The rest of a scale, its middle on the median.
fn scale_xml(out: &mut String, low: Rgb, middle: Option<Rgb>, high: Rgb) {
    let (median, middle) = match middle {
        Some(colour) => ("<cfvo type=\"percentile\" val=\"50\"/>", color_xml(colour)),
        None => ("", String::new()),
    };
    let _ = write!(
        out,
        " type=\"colorScale\"><colorScale><cfvo type=\"min\"/>{median}<cfvo type=\"max\"/>\
         {}{middle}{}</colorScale>",
        color_xml(low),
        color_xml(high)
    );
}

/// The rest of a bar, and the `id` of its other half.
fn bar_xml(out: &mut String, colour: Rgb, id: &str) {
    let _ = write!(
        out,
        " type=\"dataBar\"><dataBar><cfvo type=\"min\"/><cfvo type=\"max\"/>{}</dataBar>\
         <extLst><ext uri=\"{{B025F937-C7B1-47D3-B67F-A62EFF666E3E}}\" xmlns:x14=\"{X14_NS}\">\
         <x14:id>{id}</x14:id></ext></extLst>",
        color_xml(colour)
    );
}

/// The other half of the bar `id`: from zero, of one colour on both sides. It
/// names the colour below zero, since LibreOffice reads no flag for it.
fn bar_extension_xml(out: &mut String, colour: Rgb, sqref: &str, id: &str) {
    let _ = write!(
        out,
        "<x14:conditionalFormatting xmlns:xm=\"{XM_NS}\"><x14:cfRule type=\"dataBar\" id=\"{id}\">\
         <x14:dataBar minLength=\"0\" maxLength=\"100\" gradient=\"0\">\
         <x14:cfvo type=\"autoMin\"/>\
         <x14:cfvo type=\"autoMax\"/>\
         <x14:negativeFillColor rgb=\"FF{:06X}\"/></x14:dataBar></x14:cfRule>\
         <xm:sqref>{sqref}</xm:sqref></x14:conditionalFormatting>",
        colour.bits()
    );
}

/// The rest of a rule that draws a style.
fn test_xml(out: &mut String, rule: &ConditionalFormat, dxfs: &mut Vec<Highlight>) {
    let dxf = dxfs
        .iter()
        .position(|d| *d == rule.highlight)
        .unwrap_or_else(|| {
            dxfs.push(rule.highlight);
            dxfs.len() - 1
        });
    let _ = write!(out, " dxfId=\"{dxf}\" stopIfTrue=\"1\"");
    let mut formulas: Vec<String> = Vec::new();
    match &rule.test {
        Condition::Compare { op, first, second } => {
            formulas.push(first.clone());
            if op.is_range() {
                formulas.push(second.clone());
            }
            let _ = write!(out, " type=\"cellIs\" operator=\"{}\"", op.word());
        }
        Condition::Contains(text) => {
            let _ = write!(
                out,
                " type=\"containsText\" operator=\"containsText\" text=\"{}\"",
                xml::escape(text)
            );
        }
        Condition::BeginsWith(text) => {
            let _ = write!(
                out,
                " type=\"beginsWith\" operator=\"beginsWith\" text=\"{}\"",
                xml::escape(text)
            );
        }
        Condition::Expression(formula) => {
            formulas.push(formula.clone());
            out.push_str(" type=\"expression\"");
        }
        Condition::Blank => out.push_str(" type=\"containsBlanks\""),
        Condition::NotBlank => out.push_str(" type=\"notContainsBlanks\""),
        Condition::Error => out.push_str(" type=\"containsErrors\""),
        Condition::Ranking { end, unit, rank } => {
            let percent = match unit {
                RankUnit::Cells => "",
                RankUnit::Percent => " percent=\"1\"",
            };
            let bottom = match end {
                RankEnd::Highest => "",
                RankEnd::Lowest => " bottom=\"1\"",
            };
            let _ = write!(
                out,
                " type=\"top10\"{percent}{bottom} rank=\"{}\"",
                rank.get()
            );
        }
        // Each has a writer of its own.
        Condition::Scale { .. } | Condition::Bar(_) => {}
    }
    out.push('>');
    let anchor = rule.ranges.first().map(|range| range.first());
    formulas.extend(anchor.and_then(|at| rule.test.implied_formula(at)));
    for formula in formulas {
        let _ = write!(out, "<formula>{}</formula>", xml::escape(&formula));
    }
}
