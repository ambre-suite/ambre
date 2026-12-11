// ambre-app/src/doc_list.rs
// ============================================================================
// The order, the groups and the search of the launcher's document list
// (`ambre-spec-launcher.md` section 1.8).
//
// Pure functions over the rows the Sync thread already decrypted. Nothing here
// opens a document, decrypts a byte or sends a request, so a search tells the
// relay nothing and costs no document read (`CHROME-122`). The view in
// `landing.rs` renders what `arrange` returns, and the host tests below hold
// the rules without a browser.
// ============================================================================

use std::cmp::Ordering;

use std::collections::{HashMap, HashSet};

use ambre_bus::{DocType, MemberInfo, Role};
use ambre_core::id::{Document, Id, User};
use ambre_core::{DisplayName, Instant, Relayed, Sec, TimeSpan, UnixMs, Validated};

/// One row in the document list, already reduced to display-ready fields.
/// `name` is the plaintext title decrypted by the Sync thread (`None` = never
/// named -> "Untitled" placeholder, `ambre-spec-launcher.md`, CHROME-036).
#[derive(Clone, PartialEq)]
pub struct DocItem {
    pub document_id: Id<Document>,
    pub doc_type: DocType,
    pub name: Option<ambre_core::Validated<ambre_core::Name>>,
    /// The relay's clock at the last modification (routing metadata,
    /// plaintext). `None` when no relay listed the document.
    pub updated_at: Option<Instant<Relayed>>,
    /// Total member count; `> 1` => shared.
    pub member_count: ambre_core::Count<ambre_core::Members>,
    /// The role of the user in the document, as the relay lists it.
    pub role: Role,
    /// The owner of the document, none when no relay named one.
    pub owner: Option<Id<User>>,
    /// When the relay deletes the document under the retention of the
    /// instance, on the clock of `updated_at` (`SRV-379`). `None` with no
    /// retention.
    pub expires_at: Option<Instant<Relayed>>,
}

/// The view of the list the navigation shows (`CHROME-511`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ListView {
    /// Every document the user can open.
    #[default]
    Every,
    /// The documents another member owns (`CHROME-512`).
    SharedWithMe,
}

impl ListView {
    /// Whether `doc` shows in this view. The listing carries the role, so a
    /// view asks the relay nothing. The list holds the kinds the home creates:
    /// a space and the documents of a channel show under Murmure.
    pub fn keeps(self, doc: &DocItem) -> bool {
        DocType::creatable().contains(&doc.doc_type)
            && match self {
                Self::Every => true,
                Self::SharedWithMe => doc.role != Role::Owner,
            }
    }
}

/// One day, the width of the first band.
const DAY: TimeSpan<Sec> = TimeSpan::new(86_400);

/// The band a document's last write falls in, measured from the reader's
/// clock (`CHROME-119`). The declaration order is the display order: the most
/// recent band first, and the documents no relay listed last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Recency {
    /// Written less than one day ago.
    PastDay,
    /// Written less than seven days ago.
    PastWeek,
    /// Written less than thirty days ago.
    PastMonth,
    /// Written thirty days ago or more.
    Older,
    /// No relay listed the document: it is known to this session alone.
    Unlisted,
}

impl Recency {
    /// The band of a last write `updated_at`, read at `now`.
    ///
    /// The bands measure elapsed time, never calendar days, so they need no
    /// time zone and agree with the relative time on the card. A reader whose
    /// clock runs behind the relay's sees a write in the first band.
    pub fn of(updated_at: Option<Instant<Relayed>>, now: Instant<UnixMs>) -> Self {
        let Some(updated_at) = updated_at else {
            return Self::Unlisted;
        };
        let age = updated_at.age_at(now).to_floor::<Sec>();
        if age < DAY {
            Self::PastDay
        } else if age < DAY.times(7) {
            Self::PastWeek
        } else if age < DAY.times(30) {
            Self::PastMonth
        } else {
            Self::Older
        }
    }

    /// The heading the list shows above the band.
    pub fn heading(self) -> &'static str {
        match self {
            Self::PastDay => ambre_chrome::commands::tr!("Past day", "Dernier jour"),
            Self::PastWeek => ambre_chrome::commands::tr!("Past week", "Derni\u{e8}re semaine"),
            Self::PastMonth => ambre_chrome::commands::tr!("Past month", "Dernier mois"),
            Self::Older => ambre_chrome::commands::tr!("Older", "Plus ancien"),
            Self::Unlisted => ambre_chrome::commands::tr!("On this device", "Sur cet appareil"),
        }
    }
}

/// One row of the arranged list: a document, and the band it opens when it is
/// the first of its band.
#[derive(Clone, PartialEq)]
pub struct Row {
    /// The band whose heading the list shows above this row, if any.
    pub opens: Option<Recency>,
    pub doc: DocItem,
}

/// The list order of two documents: the most recent write first, then the
/// name, then the identifier. A UUID orders as its bytes; the identifier keeps
/// no `Ord` of its own.
fn list_order(a: &DocItem, b: &DocItem) -> Ordering {
    b.updated_at
        .cmp(&a.updated_at)
        .then_with(|| name_order(a, b))
        .then_with(|| a.document_id.as_bytes().cmp(b.document_id.as_bytes()))
}

/// The order of two names: a named document first, then the names folded to
/// lower case.
fn name_order(a: &DocItem, b: &DocItem) -> Ordering {
    let named = |n: &&ambre_core::Validated<ambre_core::Name>| !n.as_str().trim().is_empty();
    match (a.name.as_ref().filter(named), b.name.as_ref().filter(named)) {
        (Some(a), Some(b)) => a
            .as_str()
            .trim()
            .to_lowercase()
            .cmp(&b.as_str().trim().to_lowercase()),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

/// The documents of `docs` that answer `query` in `view`, in list order,
/// each band opened on its first row.
///
/// The order is the relay's last write, the most recent first. A tie is broken
/// by the folded name, a named document before an unnamed one, then by the
/// identifier (`CHROME-118`). So two listings of one set read the same,
/// whatever order the relay or the local store handed them in.
///
/// A query keeps the documents whose name contains it in any case, with the
/// rule of the command palette (`CHROME-120`). A blank query keeps every
/// document, and an unnamed one answers no other (`CHROME-121`). A band opens
/// on a row alone, so a band no document falls in has no heading
/// (`CHROME-126`).
pub fn arrange(docs: &[DocItem], query: &str, view: ListView, now: Instant<UnixMs>) -> Vec<Row> {
    let blank = query.trim().is_empty();
    // A query lists from every document, whichever view shows (`CHROME-523`).
    let view = if blank { view } else { ListView::Every };
    let mut kept: Vec<&DocItem> = docs
        .iter()
        .filter(|d| view.keeps(d))
        .filter(|d| {
            blank
                || d.name
                    .as_ref()
                    .is_some_and(|n| ambre_chrome::command_matches(n.as_str(), query))
        })
        .collect();
    // An insertion sort, not the slice sort. The relay already lists by its
    // last write, so the rows arrive nearly in order and the pass is close to
    // linear. The slice sort would add its machinery to the first download.
    for next in 1..kept.len() {
        let mut at = next;
        while at > 0 {
            let (Some(before), Some(here)) = (kept.get(at - 1), kept.get(at)) else {
                break;
            };
            if list_order(before, here) != Ordering::Greater {
                break;
            }
            kept.swap(at - 1, at);
            at -= 1;
        }
    }
    // The order is by recency, so each band is one run of the sorted rows.
    let mut current = None;
    kept.into_iter()
        .map(|doc| {
            let band = Recency::of(doc.updated_at, now);
            let opens = (current != Some(band)).then_some(band);
            current = Some(band);
            Row {
                opens,
                doc: doc.clone(),
            }
        })
        .collect()
}

/// A name split around the first part a query matches, which the row marks
/// (`CHROME-522`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Marked<'a> {
    pub before: &'a str,
    pub hit: &'a str,
    pub after: &'a str,
}

/// `name` split around the first part that matches `query` in any case, by
/// the rule of the search (`CHROME-120`). `None` for a blank query, or a name
/// that does not contain it.
pub fn marked<'a>(name: &'a str, query: &str) -> Option<Marked<'a>> {
    let wanted: Vec<char> = query.trim().chars().flat_map(char::to_lowercase).collect();
    if wanted.is_empty() {
        return None;
    }
    name.char_indices().find_map(|(start, _)| {
        let tail = name.get(start..)?;
        let mut want = wanted.iter().peekable();
        for (offset, c) in tail.char_indices() {
            if c.to_lowercase().any(|l| want.next() != Some(&l)) {
                return None;
            }
            if want.peek().is_none() {
                let end = start + offset + c.len_utf8();
                return Some(Marked {
                    before: name.get(..start)?,
                    hit: name.get(start..end)?,
                    after: name.get(end..)?,
                });
            }
        }
        None
    })
}

/// An entry of the menu of a row (`CHROME-516`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowAction {
    Open,
    OpenInNewTab,
    Rename,
    Delete,
    /// The departure of a member who does not own the document (`CHROME-540`).
    Leave,
}

/// The entries the menu of a row offers the user of `role`, in order. The
/// relay refuses a rename to a viewer and a delete to any member but the
/// owner, so the menu offers neither (`CHROME-518`). Every other member
/// leaves in its place (`CHROME-540`).
pub fn row_actions(role: Role) -> Vec<RowAction> {
    let renames = matches!(role, Role::Owner | Role::Editor);
    let deletes = role == Role::Owner;
    [
        Some(RowAction::Open),
        Some(RowAction::OpenInNewTab),
        renames.then_some(RowAction::Rename),
        Some(if deletes {
            RowAction::Delete
        } else {
            RowAction::Leave
        }),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// The display names of the owners of the list, asked once per distinct
/// owner in a session (`CHROME-538`, `CHROME-539`).
///
/// The relay holds display names in the clear. The page asks for the members
/// of one document of each owner, and keeps the name of the owner it lists.
/// The relay learns nothing new: the user already shares that document with
/// its owner.
#[derive(Debug, Default)]
pub struct Owners {
    asked: HashSet<Id<User>>,
    names: HashMap<Id<User>, Validated<DisplayName>>,
}

impl Owners {
    /// One document per owner not asked yet, among the documents of `docs` the
    /// user does not own. Each owner it names counts as asked.
    pub fn ask_next(&mut self, docs: &[DocItem]) -> Vec<Id<Document>> {
        docs.iter()
            .filter(|d| d.role != Role::Owner)
            .filter_map(|d| Some((d.owner?, d.document_id)))
            .filter(|(owner, _)| self.asked.insert(*owner))
            .map(|(_, document_id)| document_id)
            .collect()
    }

    /// Keep the name of each owner this page asked for that `members` lists.
    pub fn learn(&mut self, members: &[MemberInfo]) {
        for member in members {
            if member.role == Role::Owner && self.asked.contains(&member.user_id) {
                self.names
                    .insert(member.user_id, member.display_name.clone());
            }
        }
    }

    /// The display name of `owner`, once the relay answered it.
    pub fn name_of(&self, owner: Option<Id<User>>) -> Option<&Validated<DisplayName>> {
        self.names.get(&owner?)
    }
}

#[cfg(test)]
mod tests {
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
            role: Role::Owner,
            owner: None,
            expires_at: None,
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
        for row in arrange(docs, query, ListView::Every, now) {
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
        let rows = arrange(std::slice::from_ref(&shared), "", ListView::Every, now());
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
        let headings: std::collections::BTreeSet<&str> =
            bands.iter().map(|b| b.heading()).collect();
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

    /// A document another member owns, by `owner`, with the role `role`.
    fn shared(name: &str, role: Role, owner: Id<User>) -> DocItem {
        DocItem {
            role,
            owner: Some(owner),
            ..doc(Some(name), hours(1))
        }
    }

    /// The names of the rows `view` lists for `query`, in order.
    fn listed(docs: &[DocItem], query: &str, view: ListView) -> Vec<String> {
        arrange(docs, query, view, now())
            .into_iter()
            .filter_map(|row| row.doc.name.map(Validated::into_string))
            .collect()
    }

    /// The view of the documents shared with the user lists exactly those
    /// whose listing names a role other than owner (`CHROME-512`). The list
    /// holds the kinds the home creates: a channel document shows in no view.
    #[test]
    fn the_shared_view_lists_the_documents_another_member_owns() {
        let bruno = Id::<User>::mint();
        let mut channel = shared("General", Role::Editor, bruno);
        channel.doc_type = DocType::Murmure;
        let input = vec![
            doc(Some("Mine"), hours(2)),
            shared("Letter", Role::Editor, bruno),
            shared("Checklist", Role::Viewer, bruno),
            channel,
        ];
        assert_eq!(
            listed(&input, "", ListView::SharedWithMe),
            ["Checklist", "Letter"]
        );
        assert_eq!(
            listed(&input, "", ListView::Every),
            ["Checklist", "Letter", "Mine"]
        );
    }

    /// A query lists from every document, whichever view shows
    /// (`CHROME-523`).
    #[test]
    fn a_query_lists_from_every_document_whichever_view_shows() {
        let input = vec![
            doc(Some("Budget mine"), hours(2)),
            shared("Budget shared", Role::Viewer, Id::<User>::mint()),
        ];
        for view in [ListView::Every, ListView::SharedWithMe] {
            assert_eq!(
                listed(&input, "budget", view),
                ["Budget shared", "Budget mine"],
                "{view:?}"
            );
        }
    }

    /// A query marks the part of a name it matches, in any case, and a blank
    /// query or a miss marks nothing (`CHROME-522`).
    #[test]
    fn a_query_marks_the_part_of_the_name_it_matches() {
        assert_eq!(
            marked("Q4 Budget review", " bUDget "),
            Some(Marked {
                before: "Q4 ",
                hit: "Budget",
                after: " review"
            })
        );
        assert_eq!(
            marked("\u{c9}t\u{e9} plan", "\u{e9}t\u{e9}"),
            Some(Marked {
                before: "",
                hit: "\u{c9}t\u{e9}",
                after: " plan"
            })
        );
        assert_eq!(marked("Payroll", "budget"), None);
        assert_eq!(marked("Payroll", "  "), None);
        // Every name a query keeps carries its mark.
        let input = vec![
            doc(Some("Budget 2026"), hours(1)),
            doc(Some("old BUDGET"), hours(5)),
        ];
        for row in arrange(&input, "budget", ListView::Every, now()) {
            let name = row.doc.name.expect("a named row");
            assert!(
                marked(name.as_str(), "budget").is_some(),
                "{}",
                name.as_str()
            );
        }
    }

    /// The menu of a row offers Delete to the owner alone, and Rename to the
    /// owner and an editor alone (`CHROME-518`). Every member who does not
    /// own the document is offered Leave, last (`CHROME-540`).
    #[test]
    fn the_row_menu_offers_what_the_role_allows() {
        use RowAction::{Delete, Leave, Open, OpenInNewTab, Rename};
        assert_eq!(
            row_actions(Role::Owner),
            [Open, OpenInNewTab, Rename, Delete]
        );
        assert_eq!(
            row_actions(Role::Editor),
            [Open, OpenInNewTab, Rename, Leave]
        );
        for role in [Role::Viewer, Role::Admin, Role::Member] {
            assert_eq!(row_actions(role), [Open, OpenInNewTab, Leave], "{role:?}");
        }
    }

    /// The members of a document, its owner `owner` named `name`.
    fn members_of(owner: Id<User>, name: &str) -> Vec<MemberInfo> {
        let member = |user_id, role, name: &str| MemberInfo {
            user_id,
            display_name: Validated::<DisplayName>::parse(name.to_owned()).unwrap(),
            email: ambre_core::Email::from("member@example.org"),
            role,
            standing: ambre_bus::MemberStanding::Verified,
        };
        vec![
            member(Id::<User>::mint(), Role::Editor, "Ada"),
            member(owner, Role::Owner, name),
        ]
    }

    /// Naming the owners asks once per distinct owner in a session, and a
    /// document the user owns asks nothing (`CHROME-539`). The answer names
    /// the owner of a shared row (`CHROME-538`).
    #[test]
    fn each_owner_is_asked_once_and_named_from_the_members() {
        let (bruno, chloe) = (Id::<User>::mint(), Id::<User>::mint());
        let input = vec![
            doc(Some("Mine"), hours(1)),
            shared("Letter", Role::Editor, bruno),
            shared("Retro", Role::Viewer, bruno),
            shared("Plan", Role::Viewer, chloe),
        ];
        let mut owners = Owners::default();
        let asked = owners.ask_next(&input);
        assert_eq!(asked, [input[1].document_id, input[3].document_id]);
        assert!(
            owners.ask_next(&input).is_empty(),
            "a second listing asks nothing"
        );
        assert_eq!(owners.name_of(Some(bruno)), None);

        owners.learn(&members_of(bruno, "Bruno Roux"));
        assert_eq!(
            owners.name_of(Some(bruno)).map(Validated::as_str),
            Some("Bruno Roux")
        );
        // A member list no lookup asked for names no owner.
        let stranger = Id::<User>::mint();
        owners.learn(&members_of(stranger, "Eve"));
        assert_eq!(owners.name_of(Some(stranger)), None);
        assert_eq!(owners.name_of(None), None);
    }
}
