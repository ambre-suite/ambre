#!/usr/bin/env python3
"""Write the picture fixtures of `ambre-xlsx`.

- `pictures.xlsx` is a workbook XlsxWriter 3.3.5 builds: two sheets that show
  a red PNG and a blue one, drawn here. The red one shows twice, once moved
  and sized with its cells. A chart stands over them.
- `pictures.ods` is LibreOffice's OpenDocument export of `pictures.xlsx`.
- `pictures_resaved.xlsx` and `pictures_resaved.ods` are LibreOffice's saves
  of the files the codec writes for `pictures.xlsx`.
  `pictures_turned.xlsx` and `pictures_turned.ods` are its saves of the same
  pictures on their side.

LibreOffice stamps the date of the run into its files, so a new run changes
the bytes and nothing the readers read.

Needs XlsxWriter 3.3.5, cargo and `soffice` (LibreOffice 24.2 wrote the
committed files). Run from the repository root:
`python3 crates/ambre-xlsx/tests/fixtures/generated/pictures.py`.
"""

import datetime
import io
import os
import struct
import subprocess
import tempfile
import zlib
from pathlib import Path

import xlsxwriter
from charts import save_as, without_previews

HERE = Path(__file__).resolve().parent
WORKBOOK = HERE / "pictures.xlsx"


def png(width, height, colour):
    def chunk(kind, data):
        crc = zlib.crc32(kind + data)
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", crc)

    rows = (b"\0" + bytes(colour) * width) * height
    header = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header)
            + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))


def main():
    red, blue = png(40, 30, (200, 30, 30)), png(20, 50, (30, 60, 200))
    book = xlsxwriter.Workbook(WORKBOOK)
    book.set_properties({"created": datetime.datetime(2026, 1, 1)})
    first, second = book.add_worksheet("Data"), book.add_worksheet("More")
    first.write_row(0, 0, ["Month", "Sales"])
    first.write_row(1, 0, ["Jan", 12])
    second.write(0, 0, "here")

    def show(sheet, cell, data, words, position):
        sheet.insert_image(cell, f"{words}.png", {
            "image_data": io.BytesIO(data), "description": words, "object_position": position})

    show(first, "D2", red, "A red box", 1)
    chart = book.add_chart({"type": "column"})
    chart.add_series({"categories": "=Data!$A$2:$A$2", "values": "=Data!$B$2:$B$2"})
    first.insert_chart("F2", chart, {"object_position": 2})
    show(first, "B8", blue, "A blue box & more", 2)
    show(second, "C3", red, "Red again", 2)
    book.close()
    save_as("ods", HERE, WORKBOOK)
    with tempfile.TemporaryDirectory() as work:
        subprocess.run(["cargo", "test", "-q", "-p", "ambre-xlsx", "--test", "pictures",
                        "the_pictures_write_where_asked"],
                       check=True, env={**os.environ, "AMBRE_PICTURE_SAMPLES": work})
        for kind in ("xlsx", "ods"):
            for name in ("resaved", "turned"):
                save_as(kind, HERE, Path(work) / f"pictures_{name}.{kind}")
    for name in ("pictures.ods", "pictures_resaved.ods", "pictures_turned.ods"):
        without_previews(HERE / name)


if __name__ == "__main__":
    main()
