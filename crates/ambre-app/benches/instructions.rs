//! The home search, whose budget is held by a count of instructions, not by a
//! time.
//!
//! A time measured on a shared CI runner moves by tens of percent between two
//! runs, so a threshold on it fails on noise. An instruction count under
//! `callgrind` is stable, so `scripts/instructions.py` fails the build when the
//! operation outgrows its ceiling (`ambre-spec-testing.md section 2`).
//!
//! The crate builds a `cdylib` alone, which a bench cannot link, so the bench
//! compiles the pure module of the list beside itself. That module reads the
//! rows the Sync thread listed and nothing of the page, so the native build
//! counts the code the browser runs (`CHROME-579`).
//!
//! Run with no operation named, as `cargo bench` does, every operation runs
//! once: a smoke test.

#![expect(
    clippy::expect_used,
    reason = "a bench aborts on a fixture it cannot build"
)]

#[path = "../src/doc_list.rs"]
#[expect(
    dead_code,
    reason = "the bench runs the search, not the menu of a row nor the owners"
)]
mod doc_list;

use std::hint::black_box;

use ambre_bus::{DocType, Role};
use ambre_core::id::{Document, Id};
use ambre_core::{Count, Instant, Members, Name, Relayed, UnixMs, Validated};
use doc_list::{DocItem, ListView, arrange, marked};

/// Documents the "Launcher search" row of the budget register names.
const LISTED: usize = 2000;

/// The reader's clock, fixed so the bands of a count never move.
const NOW_MS: u64 = 1_800_000_000_000;

/// The span between two listed writes: 2 000 of them cover 41 days, so each
/// band of the list holds rows.
const STEP_MS: u64 = 30 * 60 * 1000;

/// The words the names are built from. Most of them hold an `e`, the key the
/// operation types, so most rows stay and each is marked.
const WORDS: [&str; 8] = [
    "Budget", "Roadmap", "Payroll", "Meeting", "Release", "Board", "Plan", "Review",
];

/// The key one keystroke types into an empty field.
const KEY: &str = "e";

/// The list of a member after a year: `LISTED` documents of the three kinds
/// the home creates. The relay lists them by their last write, the most
/// recent first.
fn listed() -> Vec<DocItem> {
    let kinds = DocType::creatable();
    (0..LISTED)
        .map(|i| {
            let first = WORDS.get(i % WORDS.len()).copied().unwrap_or_default();
            let second = WORDS
                .get(i / WORDS.len() % WORDS.len())
                .copied()
                .unwrap_or_default();
            let name = format!("{first} {second} {i:04}");
            let age = u64::try_from(i).expect("a small index") * STEP_MS;
            DocItem {
                document_id: Id::<Document>::mint(),
                doc_type: kinds
                    .get(i % kinds.len())
                    .copied()
                    .unwrap_or(DocType::Prose),
                name: Some(Validated::<Name>::parse(name).expect("a valid name")),
                updated_at: Some(Instant::<Relayed>::new(NOW_MS - age)),
                member_count: Count::<Members>::ONE,
                role: Role::Owner,
                owner: None,
                expires_at: None,
            }
        })
        .collect()
}

/// One keystroke: the list arranged for the query, then the match of each
/// name it keeps, which the row marks (`CHROME-522`). Counted alone by
/// `callgrind`.
#[inline(never)]
fn ambre_budget_home_search(docs: &[DocItem], query: &str, now: Instant<UnixMs>) -> usize {
    let rows = arrange(docs, query, ListView::Every, now);
    rows.iter()
        .filter_map(|row| row.doc.name.as_ref())
        .filter(|name| marked(name.as_str(), query).is_some())
        .count()
}

/// The first key of a query, typed over the list the row names.
fn home_search() {
    let docs = listed();
    let kept = ambre_budget_home_search(black_box(&docs), black_box(KEY), Instant::new(NOW_MS));
    assert!(kept > LISTED / 2, "the key keeps most of the list");
}

/// Each operation, by the name `scripts/instructions.py` passes.
const OPERATIONS: &[(&str, fn())] = &[("home_search", home_search)];

fn main() {
    // `cargo bench` passes flags such as `--bench`; only a bare word names an
    // operation.
    let named: Vec<String> = std::env::args()
        .skip(1)
        .filter(|a| !a.starts_with('-'))
        .collect();
    for (name, run) in OPERATIONS {
        if named.is_empty() || named.iter().any(|n| n == name) {
            run();
        }
    }
}
