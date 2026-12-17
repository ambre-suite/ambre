#!/bin/sh
# Writes styles.docx from styles.md with pandoc 3.1. pandoc defines each
# custom style of the source in the file, based on its body text style, and
# gives its built-in headings a definition of its own. Run from this folder.
set -eu
cd "$(dirname "$0")"
pandoc --from markdown styles.md -o styles.docx
