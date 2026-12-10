use super::*;
use ambre_core::{Count, Members, Ms, Validated};

const NOW_MS: u64 = 1_800_000_000_000;

fn now() -> Instant<UnixMs> {
    Instant::new(NOW_MS)
}

/// A document last written `age` before `now`, or never listed.
fn doc(name: Option<&str>, age: Option<TimeSpan<Ms>>) -> DocItem {
    DocItem {
        document_id: Id::<Document>::mint(),
        doc_type: DocType::Prose,
        name: name.map(|n| Validated::parse(n).unwrap()),
        updated_at: age.map(|a| Instant::new(NOW_MS - a.get())),
        member_count: Count::<Members>::ONE,
    }
}

fn hours(n: u64) -> Option<TimeSpan<Ms>> {
    Some(TimeSpan::new(n * 3_600_000))
}

/// One band and its documents, rebuilt from the rows that open bands.
struct Group {
    recency: Recency,
    docs: Vec<DocItem>,
}

fn arranged(docs: &[DocItem], query: &str, now: Instant<UnixMs>) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for row in arrange(docs, query, now) {
        match (row.opens, groups.last_mut()) {
            (Some(recency), _) => groups.push(Group {
                recency,
                docs: vec![row.doc],
            }),
            (None, Some(group)) => group.docs.push(row.doc),
            (None, None) => panic!("a first row opens no band"),
        }
    }
    groups
}

fn names(groups: &[Group]) -> Vec<Vec<Option<String>>> {
    groups
        .iter()
        .map(|g| {
            g.docs
                .iter()
                .map(|d| d.name.as_ref().map(|n| n.as_str().to_owned()))
                .collect()
        })
        .collect()
}

fn flat(groups: &[Group]) -> Vec<Id<Document>> {
    groups
        .iter()
        .flat_map(|g| g.docs.iter().map(|d| d.document_id))
        .collect()
}

/// The most recent write comes first. A tie reads the folded name, a named
/// document before an unnamed one, then the identifier, so the input order
/// never shows (`CHROME-118`).
#[test]
fn the_most_recent_write_comes_first_and_a_tie_is_broken_by_name() {
    let old = doc(Some("Archive"), hours(5));
    let recent = doc(Some("Zebra"), hours(1));
    let tie_b = doc(Some("beta"), hours(3));
    let tie_a = doc(Some("Alpha"), hours(3));
    let tie_unnamed = doc(None, hours(3));
    let tie_blank = doc(Some("  "), hours(3));
    let input = vec![
        old.clone(),
        tie_unnamed.clone(),
        tie_b.clone(),
        recent.clone(),
        tie_blank.clone(),
        tie_a.clone(),
    ];
    let ordered = flat(&arranged(&input, "", now()));
    let mut unnamed = [tie_unnamed.document_id, tie_blank.document_id];
    unnamed.sort_by_key(Id::to_simple);
    assert_eq!(
        ordered,
        vec![
            recent.document_id,
            tie_a.document_id,
            tie_b.document_id,
            unnamed[0],
            unnamed[1],
            old.document_id,
        ]
    );

    let mut reversed = input;
    reversed.reverse();
    assert_eq!(
        flat(&arranged(&reversed, "", now())),
        ordered,
        "the input order never shows"
    );
}

/// Each document lands in the band of its age, the bands read in their
/// display order, and an unlisted document comes last (`CHROME-119`).
#[test]
fn each_document_lands_in_the_band_of_its_age() {
    let input = vec![
        doc(Some("unlisted"), None),
        doc(Some("older"), hours(30 * 24)),
        doc(Some("month"), hours(7 * 24)),
        doc(Some("week"), hours(24)),
        doc(Some("day"), hours(23)),
        doc(Some("now"), Some(TimeSpan::new(0))),
    ];
    let groups = arranged(&input, "", now());
    let bands: Vec<Recency> = groups.iter().map(|g| g.recency).collect();
    assert_eq!(
        bands,
        vec![
            Recency::PastDay,
            Recency::PastWeek,
            Recency::PastMonth,
            Recency::Older,
            Recency::Unlisted,
        ]
    );
    assert_eq!(
        names(&groups),
        vec![
            vec![Some("now".to_owned()), Some("day".to_owned())],
            vec![Some("week".to_owned())],
            vec![Some("month".to_owned())],
            vec![Some("older".to_owned())],
            vec![Some("unlisted".to_owned())],
        ]
    );
}

/// The arrangement hands each row whole: its kind and its member count
/// reach the card as the listing gave them.
#[test]
fn a_row_keeps_every_field_the_listing_gave() {
    let mut shared = doc(Some("Plan"), hours(1));
    shared.doc_type = DocType::Trame;
    shared.member_count = Count::<Members>::new(3);
    let rows = arrange(std::slice::from_ref(&shared), "", now());
    let [row] = rows.as_slice() else {
        panic!("one row");
    };
    assert_eq!(row.doc.document_id, shared.document_id);
    assert_eq!(row.doc.doc_type, DocType::Trame);
    assert!(row.doc.member_count == Count::<Members>::new(3));
}

/// Each band shows a heading of its own, so two bands never read alike.
#[test]
fn each_band_has_a_heading_of_its_own() {
    let bands = [
        Recency::PastDay,
        Recency::PastWeek,
        Recency::PastMonth,
        Recency::Older,
        Recency::Unlisted,
    ];
    let headings: std::collections::BTreeSet<&str> = bands.iter().map(|b| b.heading()).collect();
    assert_eq!(headings.len(), bands.len());
}

/// `SETTINGS-054`: a word of the shell shows in the interface language of
/// the page: the headings of the document list read French.
#[test]
fn the_band_headings_read_the_interface_language() {
    ambre_chrome::commands::show_locale(ambre_chrome::commands::Locale::Fr);
    let french = [Recency::PastDay.heading(), Recency::Unlisted.heading()];
    ambre_chrome::commands::show_locale(ambre_chrome::commands::Locale::En);
    assert_eq!(french, ["Dernier jour", "Sur cet appareil"]);
    assert_eq!(Recency::PastDay.heading(), "Past day");
}

/// A write the reader's clock places in the future reads as the first band.
#[test]
fn a_write_ahead_of_the_reader_clock_is_in_the_first_band() {
    let ahead = Some(Instant::<Relayed>::new(NOW_MS + 60_000));
    assert_eq!(Recency::of(ahead, now()), Recency::PastDay);
}

/// A band no document falls in is not shown (`CHROME-126`).
#[test]
fn an_empty_band_is_not_shown() {
    let input = vec![doc(Some("a"), hours(1)), doc(Some("b"), hours(40 * 24))];
    let bands: Vec<Recency> = arranged(&input, "", now())
        .iter()
        .map(|g| g.recency)
        .collect();
    assert_eq!(bands, vec![Recency::PastDay, Recency::Older]);
    assert!(arranged(&[], "", now()).is_empty());
}

/// A query keeps exactly the names that contain it in any case, in the
/// order and the bands of the whole list (`CHROME-120`).
#[test]
fn a_query_keeps_the_names_that_contain_it_in_list_order() {
    let input = vec![
        doc(Some("Budget 2026"), hours(1)),
        doc(Some("Payroll"), hours(2)),
        doc(Some("old BUDGET"), hours(40 * 24)),
        doc(Some("Budgie"), hours(3)),
    ];
    assert_eq!(
        names(&arranged(&input, "  bUdGeT ", now())),
        vec![
            vec![Some("Budget 2026".to_owned())],
            vec![Some("old BUDGET".to_owned())],
        ]
    );
    assert!(arranged(&input, "invoice", now()).is_empty());
    assert_eq!(
        flat(&arranged(&input, "   ", now())),
        flat(&arranged(&input, "", now())),
        "a blank query keeps every document"
    );
}

/// An unnamed document answers the blank query alone: the placeholder it
/// shows is no name (`CHROME-121`).
#[test]
fn an_unnamed_document_answers_only_the_blank_query() {
    let input = vec![doc(None, hours(1)), doc(Some(""), hours(2))];
    assert_eq!(flat(&arranged(&input, "", now())).len(), 2);
    for query in ["u", "untitled", "Untitled", " "] {
        let kept = flat(&arranged(&input, query, now())).len();
        let expected = if query.trim().is_empty() { 2 } else { 0 };
        assert_eq!(kept, expected, "query {query:?}");
    }
}
