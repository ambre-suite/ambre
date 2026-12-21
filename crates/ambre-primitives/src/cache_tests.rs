use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::{Cache, Digest, Opened};

/// A scratch directory removed on drop.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("ambre-cache-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch directory");
        Self(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// One unit as the driver and cargo leave it: a source file, an output, and
/// the record the driver writes in the line directory.
struct Unit {
    source: PathBuf,
    output: PathBuf,
}

const STEM: &str = "fixture-0123";

fn driver(scratch: &Scratch, text: &str) -> Digest {
    let path = scratch.0.join(format!("driver-{text}"));
    std::fs::write(&path, text).expect("a driver");
    Digest::of_file(&path).expect("a digest")
}

fn unit(scratch: &Scratch) -> Unit {
    let source = scratch.0.join("lib.rs");
    let output = scratch.0.join("libfixture-0123.rmeta");
    std::fs::write(&source, "pub struct A;\n").expect("a source");
    std::fs::write(&output, "rmeta").expect("an output");
    Unit { source, output }
}

/// Has the driver write the record of `unit` in the line directory, and the
/// cache take it, as a line that compiles the unit does.
fn compile(cache: &mut Cache, unit: &Unit) {
    let line = cache.line();
    std::fs::write(
        line.join(format!("{STEM}.tsv")),
        format!(
            "unit\tfixture\tfixture\tbuild\nfile\t{}\n",
            unit.source.display()
        ),
    )
    .expect("a record");
    let taken = cache.take(
        &line,
        &[STEM.to_owned()],
        std::slice::from_ref(&unit.output),
    );
    assert_eq!(taken.as_deref(), Some(STEM));
}

/// Whether a new run, which reads every file again, finds the seal holds.
fn holds(dir: &Path, driver: Digest, unit: &Unit) -> bool {
    let (mut cache, opened) = Cache::open(dir, driver);
    assert_eq!(opened, Opened::Kept);
    cache
        .holds(&[STEM.to_owned()], std::slice::from_ref(&unit.output))
        .is_some()
}

#[test]
fn a_seal_holds_while_nothing_it_names_changes() {
    let scratch = Scratch::new("holds");
    let gate = scratch.0.join("gate");
    let driver = driver(&scratch, "one");
    let unit = unit(&scratch);
    let (mut cache, opened) = Cache::open(&gate, driver);
    assert_eq!(opened, Opened::Reset, "an empty cache names no driver");
    compile(&mut cache, &unit);
    assert!(holds(&gate, driver, &unit));
    assert!(holds(&gate, driver, &unit), "a check changes nothing");
}

#[test]
fn an_edited_source_or_a_rewritten_output_breaks_the_seal() {
    let scratch = Scratch::new("edit");
    let gate = scratch.0.join("gate");
    let driver = driver(&scratch, "one");
    let unit = unit(&scratch);
    let (mut cache, _) = Cache::open(&gate, driver);
    compile(&mut cache, &unit);
    std::fs::write(&unit.source, "pub struct B;\n").expect("an edit");
    assert!(!holds(&gate, driver, &unit), "an edited source holds");

    let (mut cache, _) = Cache::open(&gate, driver);
    compile(&mut cache, &unit);
    // Clippy compiles the unit again into the same file.
    std::fs::write(&unit.output, "rmeta of clippy").expect("an output");
    assert!(!holds(&gate, driver, &unit), "a rewritten output holds");
}

#[test]
fn a_tampered_or_missing_record_or_seal_breaks_the_seal() {
    let scratch = Scratch::new("tamper");
    let gate = scratch.0.join("gate");
    let driver = driver(&scratch, "one");
    let unit = unit(&scratch);
    let units = gate.join("units");
    let record = units.join(format!("{STEM}.tsv"));
    let seal = units.join(format!("{STEM}.seal"));
    type Tamper = fn(&Path, &Path);
    let tampers: [(&str, Tamper); 5] = [
        ("an edited record", |record, _| {
            std::fs::write(record, "unit\tfixture\tfixture\tbuild\n").expect("an edit");
        }),
        ("an edited seal", |_, seal| {
            let text = std::fs::read_to_string(seal).expect("a seal");
            std::fs::write(seal, text.replace("source\t", "source\t0")).expect("an edit");
        }),
        ("a truncated seal", |_, seal| {
            let text = std::fs::read_to_string(seal).expect("a seal");
            let kept: String = text
                .lines()
                .take(2)
                .map(|line| format!("{line}\n"))
                .collect();
            std::fs::write(seal, kept).expect("an edit");
        }),
        ("a missing record", |record, _| {
            std::fs::remove_file(record).expect("a removal");
        }),
        ("a missing seal", |_, seal| {
            std::fs::remove_file(seal).expect("a removal");
        }),
    ];
    for (what, tamper) in tampers {
        let (mut cache, _) = Cache::open(&gate, driver);
        compile(&mut cache, &unit);
        assert!(holds(&gate, driver, &unit), "{what}: the seal held before");
        tamper(&record, &seal);
        assert!(!holds(&gate, driver, &unit), "{what} holds");
    }
}

#[test]
fn another_driver_drops_the_whole_cache() {
    let scratch = Scratch::new("driver");
    let gate = scratch.0.join("gate");
    let unit = unit(&scratch);
    let (mut cache, _) = Cache::open(&gate, driver(&scratch, "one"));
    compile(&mut cache, &unit);
    let (mut cache, opened) = Cache::open(&gate, driver(&scratch, "two"));
    assert_eq!(opened, Opened::Reset);
    assert!(
        cache
            .holds(&[STEM.to_owned()], std::slice::from_ref(&unit.output))
            .is_none(),
        "a record of another driver holds"
    );
}

#[test]
fn a_stale_unit_loses_its_outputs_before_the_lines_run_and_a_held_one_keeps_them() {
    let scratch = Scratch::new("stale");
    let gate = scratch.0.join("gate");
    let driver = driver(&scratch, "one");
    let unit = unit(&scratch);
    let (mut cache, _) = Cache::open(&gate, driver);
    compile(&mut cache, &unit);
    let (mut cache, _) = Cache::open(&gate, driver);
    assert_eq!(cache.drop_stale(), 0);
    assert!(
        unit.output.is_file(),
        "a unit whose seal holds lost its output"
    );
    std::fs::write(&unit.source, "pub struct B;\n").expect("an edit");
    let (mut cache, _) = Cache::open(&gate, driver);
    assert_eq!(cache.drop_stale(), 1);
    assert!(
        !unit.output.exists(),
        "a stale unit kept its output, so cargo calls it fresh"
    );
    assert!(!gate.join("units").join(format!("{STEM}.seal")).exists());
}

#[test]
fn the_judge_reads_the_records_of_the_units_named_and_no_other() {
    let scratch = Scratch::new("publish");
    let gate = scratch.0.join("gate");
    let driver = driver(&scratch, "one");
    let unit = unit(&scratch);
    let (mut cache, _) = Cache::open(&gate, driver);
    compile(&mut cache, &unit);
    let records = cache
        .publish(&BTreeSet::from([STEM.to_owned()]))
        .expect("the records");
    assert!(records.join(format!("{STEM}.tsv")).is_file());
    let records = cache.publish(&BTreeSet::new()).expect("the records");
    assert_eq!(
        std::fs::read_dir(&records).expect("a directory").count(),
        0,
        "a record no line named reaches the judge"
    );
    assert!(
        !gate.join("units").join(format!("{STEM}.tsv")).exists(),
        "a unit no line named stays in the cache"
    );
}
