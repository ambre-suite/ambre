"""The catalogue gate and its migration, against a scratch tree.

Each case writes one breach, or one form to migrate, into a scratch tree and
asserts what the run says or writes.
"""

import tempfile
import unittest
from pathlib import Path

import po_catalogue as po

HEADER = po.HEADER


class Tree:
    """The module pointed at a scratch tree, restored on exit."""

    def __init__(self, root: Path):
        self.root = root
        self.was = (po.ROOT, po.CATALOGUE)

    def __enter__(self):
        po.ROOT = self.root
        po.CATALOGUE = self.root / "crates/ambre-commands/locales/fr.po"
        return self

    def __exit__(self, *_):
        po.ROOT, po.CATALOGUE = self.was


def write(root: Path, rel: str, text: str) -> None:
    path = root / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")


def tree(code: str, catalogue: str = "", test: str = "") -> tempfile.TemporaryDirectory:
    scratch = tempfile.TemporaryDirectory()
    root = Path(scratch.name)
    write(root, "crates/ambre-x/src/lib.rs", code)
    write(root, "crates/ambre-commands/locales/fr.po", HEADER + catalogue)
    if test:
        write(root, "crates/ambre-x/src/lib_tests.rs", test)
    return scratch


class Check(unittest.TestCase):
    def run_check(self, code: str, catalogue: str = "", test: str = "") -> list[str]:
        with tree(code, catalogue, test) as scratch, Tree(Path(scratch)):
            return po.check()

    def test_a_word_read_from_the_catalogue_passes(self):
        defects = self.run_check('fn f() { tr!("Close"); }', '\nmsgid "Close"\nmsgstr "Fermer"\n')
        self.assertEqual(defects, [])

    def test_french_in_the_code_is_refused(self):
        defects = self.run_check('fn f() { tr!("Close", "Fermer"); }', '\nmsgid "Close"\nmsgstr "Fermer"\n')
        self.assertEqual(len(defects), 1)
        self.assertIn("carries its French", defects[0])

    def test_an_entry_no_word_reads_is_refused(self):
        defects = self.run_check('fn f() { tr!("Close"); }', '\nmsgid "Close"\nmsgstr "Fermer"\n\nmsgid "Gone"\nmsgstr "Parti"\n')
        self.assertEqual(defects, ["fr.po: 'Gone' is read by no word"])

    def test_an_entry_held_twice_is_refused(self):
        entry = '\nmsgid "Close"\nmsgstr "Fermer"\n'
        defects = self.run_check('fn f() { tr!("Close"); }', entry + entry)
        self.assertEqual(defects, ["fr.po: 'Close' stands twice"])

    def test_a_fuzzy_entry_is_refused(self):
        defects = self.run_check('fn f() { tr!("Close"); }', '\n#, fuzzy\nmsgid "Close"\nmsgstr "Fermer"\n')
        self.assertEqual(defects, ["fr.po: 'Close' has no reviewed French"])

    def test_a_plural_and_a_context_count_as_readers(self):
        code = 'fn f() { trn!("{count} item", "{count} items", 2); tr!(ctxt = "verb", "Link"); }'
        catalogue = (
            '\nmsgid "{count} item"\nmsgid_plural "{count} items"\n'
            'msgstr[0] "{count} élément"\nmsgstr[1] "{count} éléments"\n'
            '\nmsgctxt "verb"\nmsgid "Link"\nmsgstr "Lier"\n'
        )
        self.assertEqual(self.run_check(code, catalogue), [])

    def test_a_fixture_may_keep_both_languages(self):
        defects = self.run_check("fn f() {}", "", test='const T: TitleWords = TitleWords { en: "x", fr: "y" }; fn g() { tr!("x", "y"); }')
        self.assertEqual(defects, [])

    def test_a_constant_of_labels_is_refused(self):
        code = 'const OPS: &[(Op, &str)] = &[\n    (Op::Ne, "not equals"),\n];\n'
        self.assertEqual(self.labels(code), ["crates/ambre-x/src/ui/ops.rs:1: the constant OPS holds 'not equals': write `words!` and `TitleWords`"])
        self.assertEqual(len(self.labels('pub const NONE: &\'static str = "Untitled";\n')), 1)
        self.assertEqual(len(self.labels('const DAYS: [&str; 2] = ["Monday", "Friday"];\n')), 1)

    def test_a_constant_that_no_user_reads_passes(self):
        for code in (
            'const CLASS: &str = "ambre-row on";\n',
            'const KEYS: [&str; 2] = ["fg", "toile.tool"];\n',
            'const BRAND: &str = "Ambre";\n',
            'const OPS: &[(Op, TitleWords)] = &[(Op::Ne, words!("Close"))];\n',
        ):
            self.assertEqual(self.labels(code), [], code)
        self.assertEqual(self.run_check('const E: &str = "no such row";\n'), [])

    def labels(self, code: str) -> list[str]:
        return list(po.bare_labels("crates/ambre-x/src/ui/ops.rs", code))


class Migrate(unittest.TestCase):
    def test_the_french_moves_into_the_catalogue(self):
        code = (
            'fn f(n: u8, name: &str) {\n'
            '    tr!("Close", "Fermer");\n'
            '    trf!("Volume of {name}", "Volume de {name}");\n'
            '    words!("Sort", "Trier\\u{e9}");\n'
            '}\n'
        )
        with tree(code) as scratch, Tree(Path(scratch)) as t:
            po.migrate()
            text = (t.root / "crates/ambre-x/src/lib.rs").read_text()
            catalogue = po.CATALOGUE.read_text()
            self.assertIn('tr!("Close");', text)
            self.assertIn('trf!("Volume of {name}", name = name);', text)
            self.assertIn('words!("Sort");', text)
            self.assertIn('msgid "Volume of {name}"\nmsgstr "Volume de {name}"', catalogue)
            self.assertIn('msgstr "Trier\u00e9"', catalogue)
            self.assertEqual(po.check(), [])

    def test_two_french_for_one_english_take_a_context(self):
        write_code = 'fn f() { tr!("Open", "Ouvrir"); }'
        with tree(write_code) as scratch, Tree(Path(scratch)) as t:
            write(t.root, "crates/ambre-x/src/threads.rs", 'fn g() { tr!("Open", "Ouverts"); }')
            po.migrate()
            catalogue = po.CATALOGUE.read_text()
            self.assertIn('msgctxt "threads"\nmsgid "Open"\nmsgstr "Ouverts"', catalogue)
            self.assertIn('tr!(ctxt = "threads", "Open")', (t.root / "crates/ambre-x/src/threads.rs").read_text())


if __name__ == "__main__":
    unittest.main()
