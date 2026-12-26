#!/usr/bin/env python3
"""Write the chart fixtures of `ambre-xlsx` and `ambre-chart-codec`.

- `charts.xlsx` is a workbook XlsxWriter 3.3.5 builds: one sheet of invented
  numbers and seventeen charts of it. The first fourteen are charts of each
  kind, alone and stacked. The last three hold the settings, a second axis, and the
  things Ambre reports as lost.
- `charts.ods` is LibreOffice's OpenDocument export of `charts.xlsx`, where
  each chart is a document of its own, `Object 1` to `Object 17`.
- `charts_resaved.xlsx` and `charts_resaved.ods` are LibreOffice's saves of
  the files the codec writes for `charts.xlsx`. A chart LibreOffice does not
  link to its cells comes back from there with no range.

The script takes the preview pictures out of an OpenDocument file. No reader
opens them, and they pass the cap of a fixture.

LibreOffice stamps the date of the run into its files, so a new run changes
the bytes and nothing the readers read.

Needs XlsxWriter 3.3.5, cargo and `soffice` (LibreOffice 24.2 wrote the
committed files). Run from the repository root:
`python3 crates/ambre-xlsx/tests/fixtures/generated/charts.py`.
"""

import datetime
import os
import re
import subprocess
import tempfile
import zipfile
from pathlib import Path

import xlsxwriter

HERE = Path(__file__).resolve().parent
WORKBOOK = HERE / "charts.xlsx"
MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun"]
KINDS = [
    ("column", None), ("column", "stacked"), ("column", "percent_stacked"),
    ("bar", None), ("line", None), ("line", "stacked"), ("area", None),
    ("area", "stacked"), ("pie", None), ("doughnut", None), ("scatter", None),
    ("scatter", "smooth"), ("radar", None), ("stock", None),
]


def chart(book, kind, subtype=None, series=None):
    made = book.add_chart({"type": kind, **({"subtype": subtype} if subtype else {})})
    across = 1 if kind == "scatter" else 0
    for col in range(1, 2 if kind in ("pie", "doughnut") else 4):
        made.add_series({
            "name": ["Data", 0, col],
            "categories": ["Data", 1, across, 6, across],
            "values": ["Data", 1, col, 6, col],
            **(series or {}),
        })
    made.set_title({"name": f"{kind} {subtype or ''}"})
    return made


def without_previews(path):
    preview = re.compile(r"(ObjectReplacements|Thumbnails)/")
    with zipfile.ZipFile(path) as old:
        parts = [(entry, old.read(entry)) for entry in old.infolist()]
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as new:
        for entry, data in parts:
            if preview.match(entry.filename):
                continue
            if entry.filename == "META-INF/manifest.xml":
                data = re.sub(rb"<manifest:file-entry [^>]*(ObjectReplacements|Thumbnails)/[^>]*>",
                              b"", data)
            new.writestr(entry, data)


def save_as(kind, folder, path):
    subprocess.run(["soffice", "--headless", "--convert-to", kind, "--outdir", folder, path],
                   check=True, stdout=subprocess.DEVNULL)


def main():
    book = xlsxwriter.Workbook(WORKBOOK)
    book.set_properties({"created": datetime.datetime(2026, 1, 1)})
    sheet = book.add_worksheet("Data")
    sheet.write_row(0, 0, ["Month", "North", "South & co", "East"])
    for i, month in enumerate(MONTHS):
        sheet.write_row(i + 1, 0, [month, 120 + 13 * i, 90 + (i * 37) % 50, 60 - 15 * i])
    charts = [chart(book, kind, subtype) for kind, subtype in KINDS]

    settings = chart(book, "column", series={
        "data_labels": {"value": True}, "gap": 60, "trendline": {"type": "linear"}})
    settings.set_y_axis({"min": -20, "max": 250, "major_unit": 50, "num_format": "0.0",
                         "name": "Sales", "major_gridlines": {"visible": False}})
    settings.set_x_axis({"name": "Month"})
    settings.set_legend({"position": "top"})

    combined = chart(book, "column")
    line = book.add_chart({"type": "line"})
    line.add_series({"name": "Second", "categories": ["Data", 1, 0, 6, 0],
                     "values": ["Data", 1, 2, 6, 2], "y2_axis": True,
                     "line": {"color": "#C00000"}})
    line.set_y2_axis({"name": "Right"})
    combined.combine(line)

    lost = chart(book, "line")
    lost.show_blanks_as("span")
    lost.set_legend({"none": True})
    lost.set_y_axis({"log_base": 10, "reverse": True})
    lost.set_table()

    for i, one in enumerate([*charts, settings, combined, lost]):
        sheet.insert_chart(10 + (i // 4) * 16, (i % 4) * 8, one)
    book.close()
    save_as("ods", HERE, WORKBOOK)
    with tempfile.TemporaryDirectory() as work:
        subprocess.run(["cargo", "test", "-q", "-p", "ambre-xlsx", "--test", "fixtures",
                        "the_charts_write_where_asked"],
                       check=True, env={**os.environ, "AMBRE_CHART_SAMPLES": work})
        for kind in ("xlsx", "ods"):
            save_as(kind, HERE, Path(work) / f"charts_resaved.{kind}")
    for name in ("charts.ods", "charts_resaved.ods"):
        without_previews(HERE / name)


if __name__ == "__main__":
    main()
